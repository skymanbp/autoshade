//! The subscription path's vision call, against STAND-IN `claude` scripts
//! only (the `claude.rs` tests' idiom) — never the real CLI.

use super::*;
use crate::advisor::VisionFrame;

/// A tiny JPEG signature and a tiny PNG one, base64 — enough for the media
/// type to be read from the bytes.
fn jpeg_b64() -> String {
    base64::engine::general_purpose::STANDARD.encode(b"\xFF\xD8\xFF\xE0jpeg-1")
}
fn png_b64() -> String {
    base64::engine::general_purpose::STANDARD.encode(b"\x89PNG\r\n\x1a\npng-2")
}

fn provider(bin: &str, effort: Option<&str>) -> ClaudeProvider {
    let mut cfg = crate::pipeline::advise_test_cfg("http://127.0.0.1:1");
    cfg.analysis_provider = "oauth".into();
    cfg.analysis_model = "test-model".into();
    cfg.analysis_effort = effort.map(str::to_string);
    cfg.claude_bin = bin.to_string();
    ClaudeProvider::new(&cfg)
}

fn two_frames(schema: bool) -> VisionRequest {
    VisionRequest {
        system: None,
        instruction: "IMAGE 1 then IMAGE 2".into(),
        frames: vec![
            VisionFrame { b64: jpeg_b64(), detail: "high" },
            VisionFrame { b64: png_b64(), detail: "low" },
        ],
        schema: schema.then(|| ("probe", json!({ "type": "object", "properties": { "a": { "type": "number" } } }))),
    }
}

/// A stand-in that records its argv and its stdin, prints `out` (stream-json
/// lines) and exits with `code`.
fn stand_in(dir: &std::path::Path, out: &str, code: i32) -> String {
    let out_file = dir.join("out.jsonl");
    std::fs::write(&out_file, out).unwrap();
    crate::write_stand_in(
        dir,
        "claude",
        &format!(
            "@echo off\r\necho %* > \"{argv}\"\r\nfindstr \"^\" > \"{stdin}\"\r\ntype \"{out}\"\r\nexit /b {code}\r\n",
            argv = dir.join("argv.txt").display(),
            stdin = dir.join("stdin.txt").display(),
            out = out_file.display(),
        ),
        &format!(
            "printf '%s ' \"$@\" > \"{argv}\"\ncat > \"{stdin}\"\ncat \"{out}\"\nexit {code}\n",
            argv = dir.join("argv.txt").display(),
            stdin = dir.join("stdin.txt").display(),
            out = out_file.display(),
        ),
    )
}

/// The media type is read from the bytes, and bytes that are no image the
/// CLI takes refuse the call instead of riding under a wrong label.
///
/// MUTATION: answer `"image/jpeg"` unconditionally — the PNG arm goes red.
#[test]
fn each_frame_is_labelled_by_its_actual_bytes() {
    assert_eq!(media_type_of(&jpeg_b64()).unwrap(), "image/jpeg");
    assert_eq!(media_type_of(&png_b64()).unwrap(), "image/png");
    let text = base64::engine::general_purpose::STANDARD.encode(b"TARGETJPEG");
    assert!(media_type_of(&text).is_err(), "text is not a picture");
}

/// The stdin line: ONE user turn, every frame as a base64 image block in the
/// request's order (what the instruction calls IMAGE 1 first), the
/// instruction last; no detail tier.
///
/// MUTATION: push the text block first, or reverse the frames — the order
/// assertions go red.
#[test]
fn the_stdin_line_carries_the_frames_in_order_then_the_instruction() {
    let line = stream_json_line(&two_frames(false)).unwrap();
    assert!(line.ends_with('\n') && line.trim_end().lines().count() == 1, "one line: {line}");
    let v: Value = serde_json::from_str(line.trim()).unwrap();
    assert_eq!(v["type"], "user");
    assert_eq!(v["message"]["role"], "user");
    let content = v["message"]["content"].as_array().unwrap();
    assert_eq!(content.len(), 3);
    assert_eq!(content[0]["type"], "image");
    assert_eq!(content[0]["source"]["type"], "base64");
    assert_eq!(content[0]["source"]["media_type"], "image/jpeg");
    assert_eq!(content[0]["source"]["data"], jpeg_b64());
    assert_eq!(content[1]["source"]["media_type"], "image/png");
    assert_eq!(content[1]["source"]["data"], png_b64());
    assert_eq!(content[2], json!({ "type": "text", "text": "IMAGE 1 then IMAGE 2" }));
    assert!(!line.contains("detail"), "the detail tier has no meaning here: {line}");
}

/// The child: the verifier's pinned isolation sequence, then the stream-json
/// pair, `--verbose`, the schema as compact JSON, and the tier last — with
/// the API key stripped and the neutral cwd, exactly as the verifier's.
///
/// MUTATION: drop `--input-format stream-json` or the `--json-schema` pair —
/// the exact-sequence assertion goes red.
#[test]
fn the_vision_child_is_the_isolated_verifier_child_with_stream_json_io() {
    let p = provider("claude-test", Some("high"));
    let req = two_frames(true);
    let cmd = p.vision_command(&req, Some("high"), None);
    let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
    let schema = req.schema.as_ref().unwrap().1.to_string();
    let expected = [
        "-p", "--setting-sources", "", "--strict-mcp-config", "--disable-slash-commands", "--tools", "",
        "--model", "test-model", "--input-format", "stream-json", "--output-format", "stream-json",
        "--verbose", "--json-schema", schema.as_str(), "--effort", "high",
    ];
    assert_eq!(args, expected);
    assert!(!schema.contains('\n'), "the schema rides argv compact");
    assert!(cmd
        .get_envs()
        .any(|(k, v)| k == std::ffi::OsStr::new("ANTHROPIC_API_KEY") && v.is_none()));
    assert_eq!(cmd.get_current_dir(), Some(std::env::temp_dir().as_path()));
    // No schema ⇒ no schema flag.
    let plain: Vec<String> = p
        .vision_command(&two_frames(false), None, None)
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert!(!plain.iter().any(|a| a == "--json-schema" || a == "--effort"), "{plain:?}");
}

/// A run end to end against a stand-in: the images reach its STDIN (not
/// argv), the schema reaches argv, and the answer is the JSON text of the
/// final result event's `structured_output`.
///
/// MUTATION: answer `result` even when `structured_output` is present — the
/// returned text is the prose and this goes red.
#[test]
fn a_structured_run_answers_the_result_events_structured_output() {
    let dir = crate::test_dir("claude-vision-structured");
    let out = concat!(
        "{\"type\":\"system\",\"subtype\":\"init\"}\n",
        "{\"type\":\"assistant\",\"message\":{\"content\":[]}}\n",
        "{\"type\":\"result\",\"is_error\":false,\"num_turns\":2,\"result\":\"prose\",\"structured_output\":{\"a\":7}}\n",
    );
    let p = provider(&stand_in(&dir, out, 0), None);
    let text = p.vision(&two_frames(true), 30, None).expect("the stand-in answers");
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), json!({ "a": 7 }));
    let stdin = std::fs::read_to_string(dir.join("stdin.txt")).unwrap();
    assert!(stdin.contains(&jpeg_b64()) && stdin.contains(&png_b64()), "the frames go on stdin");
    assert!(stdin.find(&jpeg_b64()) < stdin.find(&png_b64()), "IMAGE 1 first");
    let argv = std::fs::read_to_string(dir.join("argv.txt")).unwrap();
    assert!(argv.contains("--json-schema") && argv.contains("properties"), "{argv}");
    assert!(!argv.contains(&jpeg_b64()), "no picture on argv: {argv}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Without a schema the answer is the result event's `result` text; an
/// `is_error` event on a failed exit is the CLI's own reason.
///
/// MUTATION: read the FIRST result-shaped line, or report a failed run as a
/// bare exit code — one of the two arms goes red.
#[test]
fn a_plain_run_answers_result_and_a_failed_run_reports_the_clis_reason() {
    let dir = crate::test_dir("claude-vision-plain");
    let p = provider(&stand_in(&dir, "{\"type\":\"result\",\"is_error\":false,\"result\":\"a style prompt\"}\n", 0), None);
    assert_eq!(p.vision(&two_frames(false), 30, None).unwrap(), "a style prompt");
    let _ = std::fs::remove_dir_all(&dir);

    let dir = crate::test_dir("claude-vision-error");
    let p = provider(
        &stand_in(&dir, "{\"type\":\"result\",\"is_error\":true,\"result\":\"Not logged in\"}\n", 1),
        None,
    );
    let e = p.vision(&two_frames(false), 30, None).expect_err("a failed run is an error");
    assert!(matches!(&e, AdvisorError::ClaudeError(m) if m.contains("Not logged in")), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The schema rides argv, and Windows caps a whole command line at 32767
/// characters (`CreateProcessW`). The largest schema the analysis role sends
/// — the proposer's thinking envelope, which wraps the recipe schema — must
/// leave room for the rest of the argv.
///
/// MUTATION: grow the recipe schema past the ceiling (or send it
/// pretty-printed) — this goes red before the subscription path breaks on
/// the proposer's first call.
#[test]
fn the_largest_schema_fits_a_windows_command_line() {
    let biggest = [crate::advisor::catalogue::edit_recipe_schema(), crate::advisor::catalogue::think_envelope_schema()]
        .iter()
        .map(|s| s.to_string().len())
        .max()
        .unwrap();
    eprintln!("largest analysis schema on argv: {biggest} bytes");
    assert!(biggest < 30_000, "the schema ({biggest} bytes) leaves no room on a Windows command line");
}
