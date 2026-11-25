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

impl ClaudeProvider {
    /// The argv tail of a vision call (after `--model <m>`, before the tier):
    /// the stream-json pair, the file holding the request's standing system
    /// text (in place of the CLI's own), and its schema.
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

    /// The child of one vision call at an explicit tier — no spawn. The
    /// schema is the request's own, compact JSON.
    pub(super) fn vision_command(
        &self,
        req: &VisionRequest,
        effort: Option<&str>,
        system_file: Option<&std::path::Path>,
    ) -> std::process::Command {
        let schema = req.schema.as_ref().map(|(_, s)| s.to_string());
        let file = system_file.map(|p| p.to_string_lossy().into_owned());
        self.command_with(effort, &Self::vision_io(file.as_deref(), schema.as_deref()))
    }

    /// The request's system text written to a file of its own for the CLI
    /// (`--system-prompt-file`), or `None` when the request has none. Not on
    /// argv: a `claude.cmd` shim runs through cmd.exe, whose command line
    /// stops at 8191 characters, and the system text with the schema passes
    /// that. The text is the standing role and rules, no photograph's data;
    /// the caller removes the file after the call.
    pub(super) fn system_file(req: &VisionRequest) -> Result<Option<std::path::PathBuf>, AdvisorError> {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let Some(text) = req.system.as_deref() else { return Ok(None) };
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("autoshade-system-{}-{n}.txt", std::process::id()));
        std::fs::write(&path, text).map_err(|e| AdvisorError::ClaudeError(format!("the system text could not be written for the CLI: {e}")))?;
        Ok(Some(path))
    }

    /// ONE vision call of the analysis role on the subscription: the answer's
    /// text (the JSON of a structured call, the prose of a plain one).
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
        let system = Self::system_file(req)?;
        let budget = crate::config::env_or_dotenv("AUTOSHADE_HTTP_TIMEOUT_SECS")
            .and_then(|s| s.parse().ok())
            .filter(|s: &u64| *s > 0)
            .unwrap_or_else(|| budget_secs.max(super::STREAM_STALL_FLOOR_SECS));
        let answer = self.negotiate_effort(effort, |e| {
            let output =
                self.run_child(self.vision_command(req, e, system.as_deref()), line.clone().into_bytes(), "claude analysis", budget)?;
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
