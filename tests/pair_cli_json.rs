//! `autoshade pair measure|composite --json` as a process: its whole stdout
//! is one JSON document. A develop's diagnostics (the hot-pixel line, the AI
//! denoise line) go to stderr, so a caller can parse the report it asked
//! for. Catches: a library `println!` on a path the pair commands read
//! through, which lands before the report and breaks every parser.

use std::path::Path;
use std::process::Command;

fn run(dir: &Path, args: &[&str]) -> serde_json::Value {
    let out = Command::new(env!("CARGO_BIN_EXE_autoshade"))
        .arg("pair")
        .args(args)
        .env("AUTOSHADE_OUT_DIR", dir.join("out"))
        .env("AUTOSHADE_DATA_DIR", dir.join("data"))
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("OPENAI_API_KEY")
        .env_remove("VENICE_API_KEY")
        .output()
        .expect("the binary runs");
    let stdout = String::from_utf8(out.stdout).expect("stdout is UTF-8");
    assert!(out.status.success(), "exit {:?}\nstdout: {stdout}\nstderr: {}", out.status, String::from_utf8_lossy(&out.stderr));
    serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("stdout is not one JSON document ({e}):\n{stdout}"))
}

/// The synthetic pair, the whole frame (no segmenter, so no sidecar): the
/// measure's and the composite's stdout each parse whole, and carry their
/// reports.
#[test]
fn pair_cli_json_stdout_parses_whole() {
    let dir = std::env::temp_dir().join(format!("as-pair-json-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fx = autoshade::pair::fixtures::generate(&autoshade::pair::fixtures::Spec::default());
    let (a, b) = fx.write_pngs(&dir).unwrap();
    let (sa, sb) = (a.to_str().unwrap(), b.to_str().unwrap());
    let m = run(&dir, &["measure", sa, sb, "--json"]);
    assert!(m["align"]["detail"].is_object(), "{m}");
    let c = run(&dir, &["composite", sa, sb, "--json", "--no-grain"]);
    assert!(c["report"]["replace"].is_object(), "{c}");
    let _ = std::fs::remove_dir_all(&dir);
}
