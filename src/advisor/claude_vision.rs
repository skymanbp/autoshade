//! The analysis role's VISION calls on the subscription path (`oauth`): the
//! local `claude` CLI with the pictures on stdin.
//!
//! Same child as the verifier (`claude.rs`: the isolation flags, the stripped
//! `ANTHROPIC_API_KEY`, the neutral cwd, the bounded drain, the kill on
//! timeout, the `--effort` negotiation); only the input and output formats
//! differ. Invocation (verified live on `claude` 2.1.323 with a JPEG and a
//! two-field schema: exit 0, `structured_output` filled):
//!   `claude -p … --model <m> --input-format stream-json
//!    --output-format stream-json --verbose [--json-schema '<schema>']`
//! with ONE stdin line
//!   `{"type":"user","message":{"role":"user","content":[<image>…, <text>]}}`
//! and the answer in the final `{"type":"result",…}` event: `is_error`,
//! `result` (the text) and, when a schema was given, `structured_output`.
//!
//! The schema's route is ONE rule ([`schema_route`]): through a `.cmd` /
//! `.bat` shim (`cmd.exe`, 8191 characters a line) it never rides the
//! command line and goes into the system-prompt file instead, under
//! [`SCHEMA_RULE`], without `--json-schema`; a direct launch keeps it on the
//! command line while the line's upper bound stays under Windows' 32,767.

use base64::Engine;
use serde_json::{json, Value};

use super::claude::ClaudeProvider;
use super::{AdvisorError, BoundedUntrustedText, VisionRequest};

/// The media type of one frame, read from its BYTES — the instruction names
/// the pictures IMAGE 1, IMAGE 2, …, and a frame labelled with the wrong type
/// is a picture the model may not see at all. Only the formats the CLI's
/// image blocks take are named; anything else refuses the call rather than
/// sending bytes under a type they are not.
pub(super) fn media_type_of(b64: &str) -> Result<&'static str, AdvisorError> {
    // 16 base64 characters are 12 bytes — enough for every signature below.
    let head: String = b64.chars().take(16).collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(head.as_bytes())
        .unwrap_or_default();
    match bytes.as_slice() {
        [0xFF, 0xD8, 0xFF, ..] => Ok("image/jpeg"),
        [0x89, b'P', b'N', b'G', ..] => Ok("image/png"),
        [b'G', b'I', b'F', b'8', ..] => Ok("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Ok("image/webp"),
        _ => Err(AdvisorError::ModelFailure(
            "a picture for the analysis model is not a JPEG, PNG, GIF or WebP image".into(),
        )),
    }
}

/// The ONE stdin line of a vision call: every frame as a base64 image block,
/// in the request's order (IMAGE 1 first), then the instruction as the last
/// text block. The detail tier of a frame has no meaning here and is dropped.
pub(super) fn stream_json_line(req: &VisionRequest) -> Result<String, AdvisorError> {
    let mut content = Vec::with_capacity(req.frames.len() + 1);
    for f in &req.frames {
        content.push(json!({
            "type": "image",
            "source": { "type": "base64", "media_type": media_type_of(&f.b64)?, "data": f.b64 }
        }));
    }
    content.push(json!({ "type": "text", "text": req.instruction }));
    let line = json!({ "type": "user", "message": { "role": "user", "content": content } });
    Ok(format!("{line}\n"))
}

/// The answer of a finished run, read from its stdout lines: the LAST
/// `{"type":"result"}` event. `structured_output` (as JSON text) when the
/// event carries one, else `result`; an `is_error` event is the CLI's own
/// failure and is reported as such. The answer is model text: the caller's
/// parser bounds it, exactly as on the HTTP path.
pub(super) fn read_result(stdout: &[u8]) -> Result<String, AdvisorError> {
    let text = String::from_utf8_lossy(stdout);
    let event = last_result_event(&text).ok_or_else(|| {
        AdvisorError::ClaudeError(format!(
            "the CLI's output had no result event; first bytes: {}",
            BoundedUntrustedText::diagnostic(&text.chars().take(300).collect::<String>(), &[])
        ))
    })?;
    let result_text = event.get("result").and_then(Value::as_str).unwrap_or("");
    if event.get("is_error").and_then(Value::as_bool).unwrap_or(false) {
        return Err(AdvisorError::ClaudeError(
            BoundedUntrustedText::diagnostic(result_text, &[]).into_string(),
        ));
    }
    match event.get("structured_output") {
        Some(v) if !v.is_null() => Ok(v.to_string()),
        _ if !result_text.trim().is_empty() => Ok(result_text.to_string()),
        _ => Err(AdvisorError::ModelFailure("the analysis model returned no answer".into())),
    }
}

/// The last `{"type":"result"}` event among the stdout lines, if any.
fn last_result_event(text: &str) -> Option<Value> {
    text.lines()
        .rev()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .find(|v| v.get("type").and_then(Value::as_str) == Some("result"))
}

/// The CLI's own failure reason, when a failed run's stdout carries an
/// `is_error` result event ("Not logged in", a usage limit) — `None` when it
/// carries none (an argv refusal, a crash), which is then read from stderr.
fn failed_result(stdout: &[u8]) -> Option<String> {
    let event = last_result_event(&String::from_utf8_lossy(stdout))?;
    event.get("is_error").and_then(Value::as_bool).filter(|e| *e)?;
    let text = event.get("result").and_then(Value::as_str).unwrap_or("");
    Some(BoundedUntrustedText::diagnostic(text, &[]).into_string())
}

/// How the configured `claude` binary is started: through `cmd.exe` (a
/// `.cmd` / `.bat` shim, on Windows) or directly (an `.exe`, or any launch
/// off Windows). A bare name is started directly: the standard library
/// resolves an extension-less program to an `.exe` on Windows (its
/// `Command` documentation; not checked against this toolchain's source), so
/// a shim is reached only when its file is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Launch {
    Shim,
    Direct,
}

impl Launch {
    pub(super) fn of(bin: &str) -> Self {
        let ext = std::path::Path::new(bin).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
        if cfg!(windows) && matches!(ext.as_deref(), Some("cmd" | "bat")) {
            Launch::Shim
        } else {
            Launch::Direct
        }
    }
}

/// Where a vision call's reply schema goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SchemaRoute {
    /// `--json-schema` on the command line: the CLI enforces it.
    Argv,
    /// In the system-prompt file, after the system text, under
    /// [`SCHEMA_RULE`]; no `--json-schema`.
    File,
}

/// The longest command line a process is started with on Windows
/// (`CreateProcessW`), characters.
pub(super) const LINE_MAX: usize = 32_767;

/// The words before the schema in the system-prompt file, on
/// [`SchemaRoute::File`].
pub(super) const SCHEMA_RULE: &str = "Reply with one JSON object and nothing else. It must be valid against this JSON Schema:";

/// An upper bound of the whole command line, characters, from the program's
/// length and each argument's: `Σ (2·len + 3)` over the program and the
/// arguments. Quoting never more than doubles an argument (a `"` becomes
/// `\"`; a run of k backslashes before a quote becomes 2k), and adds at most
/// two quotes and one separator; so the bound never under-estimates.
pub(super) fn line_bound(program: usize, args: &[usize]) -> usize {
    std::iter::once(program).chain(args.iter().copied()).map(|n| 2 * n + 3).sum()
}

/// THE rule for the schema of a call through the CLI, one place for every
/// strict reply. A shim runs through `cmd.exe`, whose command line stops at
/// 8191 characters: the schema never rides it, whatever its length. A direct
/// launch keeps the schema on the command line, enforced by the CLI, while
/// [`line_bound`] of the whole line stays under [`LINE_MAX`]; above it, the
/// file. On the file route the caller's strict parser is the only gate: it
/// refuses a reply off the schema as on every route. How reliably the live
/// model's reply parses WITHOUT the CLI's enforcement is NOT measured (it
/// needs real calls the owner has not approved).
pub(super) fn schema_route(launch: Launch, program: usize, args: &[usize]) -> SchemaRoute {
    match launch {
        Launch::Shim => SchemaRoute::File,
        Launch::Direct if line_bound(program, args) < LINE_MAX => SchemaRoute::Argv,
        Launch::Direct => SchemaRoute::File,
    }
}

impl ClaudeProvider {
    /// The argv tail of a vision call (after `--model <m>`, before the tier):
    /// the stream-json pair, the file holding the request's standing system
    /// text (in place of the CLI's own), and its schema when it rides argv.
    fn vision_io<'s>(system_file: Option<&'s str>, schema: Option<&'s str>) -> Vec<&'s str> {
        let mut io = vec![
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
        ];
        if let Some(f) = system_file {
            io.extend(["--system-prompt-file", f]);
        }
        if let Some(s) = schema {
            io.extend(["--json-schema", s]);
        }
        io
    }

    /// The child of one vision call at an explicit tier, the schema on argv
    /// — no spawn. The schema is the request's own, compact JSON.
    pub(super) fn vision_command(
        &self,
        req: &VisionRequest,
        effort: Option<&str>,
        system_file: Option<&std::path::Path>,
    ) -> std::process::Command {
        self.vision_command_on(req, effort, system_file, SchemaRoute::Argv)
    }

    /// [`Self::vision_command`] on `route`: on [`SchemaRoute::File`] no
    /// `--json-schema` (the schema is in the system file).
    pub(super) fn vision_command_on(
        &self,
        req: &VisionRequest,
        effort: Option<&str>,
        system_file: Option<&std::path::Path>,
        route: SchemaRoute,
    ) -> std::process::Command {
        let schema = req.schema.as_ref().filter(|_| route == SchemaRoute::Argv).map(|(_, s)| s.to_string());
        let file = system_file.map(|p| p.to_string_lossy().into_owned());
        self.command_with(effort, &Self::vision_io(file.as_deref(), schema.as_deref()))
    }

    /// The route of `req`'s schema at `effort` ([`schema_route`]), from this
    /// provider's launch and the call's argv with the schema on it and the
    /// longest system-file path [`Self::write_system`] can name.
    pub(super) fn schema_route_for(&self, req: &VisionRequest, effort: Option<&str>) -> SchemaRoute {
        let cmd = self.vision_command(req, effort, None);
        let mut args: Vec<usize> = cmd.get_args().map(|a| a.len()).collect();
        // `--system-prompt-file <temp>/autoshade-system-<pid>-<n>.txt`, the
        // pid and the counter at their longest (20 digits each).
        let longest_file = std::env::temp_dir().as_os_str().len() + 1 + "autoshade-system-".len() + 20 + 1 + 20 + ".txt".len();
        args.extend(["--system-prompt-file".len(), longest_file]);
        let program = cmd.get_program().to_string_lossy();
        schema_route(Launch::of(&program), program.len(), &args)
    }

    /// What the system-prompt file holds for `req` on `route`: its system
    /// text, and on [`SchemaRoute::File`] [`SCHEMA_RULE`] and the schema after
    /// it; `None` when there is nothing to hold. The text is the standing
    /// role and rules and the schema, no photograph's data.
    pub(super) fn system_text(req: &VisionRequest, route: SchemaRoute) -> Option<String> {
        let schema = req.schema.as_ref().filter(|_| route == SchemaRoute::File).map(|(_, s)| format!("{SCHEMA_RULE}\n{s}"));
        match (req.system.as_deref(), schema) {
            (Some(t), Some(s)) => Some(format!("{t}\n\n{s}")),
            (Some(t), None) => Some(t.to_string()),
            (None, s) => s,
        }
    }

    /// `text` written to a file of its own for the CLI
    /// (`--system-prompt-file`): not on argv, which a shim's `cmd.exe` stops
    /// at 8191 characters. The caller removes the file after the call.
    fn write_system(text: &str) -> Result<std::path::PathBuf, AdvisorError> {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("autoshade-system-{}-{n}.txt", std::process::id()));
        std::fs::write(&path, text).map_err(|e| AdvisorError::ClaudeError(format!("the system text could not be written for the CLI: {e}")))?;
        Ok(path)
    }

    /// The request's system text in its file, the schema on argv, or `None`
    /// when the request has none. Test-only: the call itself writes its file
    /// from [`Self::system_text`] on the route it took.
    #[cfg(test)]
    pub(super) fn system_file(req: &VisionRequest) -> Result<Option<std::path::PathBuf>, AdvisorError> {
        Self::system_text(req, SchemaRoute::Argv).map(|t| Self::write_system(&t)).transpose()
    }

    /// ONE vision call of the analysis role on the subscription: the answer's
    /// text (the JSON of a structured call, the prose of a plain one). The
    /// schema's route ([`schema_route`]) is taken once for the call, at the
    /// configured tier (the longest argv the negotiation can send).
    ///
    /// `budget_secs` is the caller's class budget; the CLI gives no liveness
    /// signal this side reads, so it bounds the WHOLE run and is floored at
    /// the HTTP paths' stall floor — a reasoning model looking at three
    /// high-detail frames is silent for minutes. `AUTOSHADE_HTTP_TIMEOUT_SECS`
    /// overrides, as on every other AI path.
    pub(super) fn vision(
        &self,
        req: &VisionRequest,
        budget_secs: u64,
        effort: Option<&str>,
    ) -> Result<String, AdvisorError> {
        let line = stream_json_line(req)?;
        let route = self.schema_route_for(req, effort);
        let system = Self::system_text(req, route).map(|t| Self::write_system(&t)).transpose()?;
        let budget = crate::config::env_or_dotenv("AUTOSHADE_HTTP_TIMEOUT_SECS")
            .and_then(|s| s.parse().ok())
            .filter(|s: &u64| *s > 0)
            .unwrap_or_else(|| budget_secs.max(super::STREAM_STALL_FLOOR_SECS));
        let answer = self.negotiate_effort(effort, |e| {
            let output =
                self.run_child(self.vision_command_on(req, e, system.as_deref(), route), line.clone().into_bytes(), "claude analysis", budget)?;
            if !output.status.success() {
                // The reason of a failed headless run rides the result event
                // on stdout ("Not logged in", a usage limit), not stderr.
                return Err(match failed_result(&output.stdout) {
                    Some(reason) => AdvisorError::ClaudeError(reason),
                    None => self.cli_failed(&output),
                });
            }
            read_result(&output.stdout)
        });
        if let Some(p) = system {
            let _ = std::fs::remove_file(p);
        }
        answer
    }
}

#[cfg(test)]
#[path = "claude_vision_tests.rs"]
mod tests;
