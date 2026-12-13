//! A-03: the `cli` model kind (docs/specs/G4-phong-ai-model/tests.md). The fake
//! CLI is `ahw-test-plugin cli <mode>`; no real network or CLI agent is used.

use std::time::{Duration, Instant};

use ahw_core::ai::models::{ModelDef, ModelKind};
use ahw_core::ai::provider::{Cli, Message, Provider, ProviderError, Request, ToolSpec};
use serde_json::json;

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn def(mode: &str) -> ModelDef {
    ModelDef {
        id: "cli".into(),
        name: "CLI".into(),
        kind: ModelKind::Cli,
        model_id: String::new(),
        // Quoted, so a program path with spaces stays one argument.
        endpoint: format!("\"{PLUGIN}\" cli {mode}"),
        key_env: String::new(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 0,
        max_parallel: 1,
    }
}

fn request(prompt: &str) -> Request {
    Request {
        system: "Bạn là trợ lý.".into(),
        messages: vec![Message::User(prompt.into())],
        tools: vec![ToolSpec {
            name: "secret_tool_name".into(),
            description: "d".into(),
            input_schema: json!({ "type": "object" }),
        }],
        timeout: Duration::from_secs(30),
    }
}

#[test]
fn a03_01_prompt_goes_on_stdin_and_usage_is_read() {
    let ws = tempfile::tempdir().unwrap();
    let p = Cli::from_def(&def("usage"), ws.path()).unwrap();
    let prompt = "dòng 1; echo pwned & \"x\" 'y'\ndòng 2";
    let r = p.complete(&request(prompt)).unwrap();
    assert!(r.text.contains(prompt), "{:?}", r.text);
    assert!(r.text.contains("Bạn là trợ lý."), "{:?}", r.text);
    assert!(
        !r.text.contains("secret_tool_name"),
        "tools are ignored: {:?}",
        r.text
    );
    assert!(r.tool_calls.is_empty());
    assert_eq!((r.tokens_in, r.tokens_out), (11, 7));
}

#[test]
fn a03_02_plain_stdout_is_the_reply_and_costs_nothing() {
    let ws = tempfile::tempdir().unwrap();
    let p = Cli::from_def(&def("plain"), ws.path()).unwrap();
    let r = p.complete(&request("xin chào")).unwrap();
    assert!(r.text.contains("xin chào"), "{:?}", r.text);
    assert_eq!((r.tokens_in, r.tokens_out), (0, 0));
}

#[test]
fn a03_03_a_failing_cli_is_a_block_error_with_its_stderr() {
    let ws = tempfile::tempdir().unwrap();
    let p = Cli::from_def(&def("fail"), ws.path()).unwrap();
    let err = p.complete(&request("x")).unwrap_err().to_string();
    assert!(err.contains("planned cli failure"), "{err}");
}

#[test]
fn a03_04_an_empty_command_is_refused() {
    let ws = tempfile::tempdir().unwrap();
    let mut d = def("plain");
    d.endpoint = "  ".into();
    assert!(Cli::from_def(&d, ws.path()).is_err());
}

#[test]
fn a03_05_running_past_the_timeout_is_a_timeout() {
    let ws = tempfile::tempdir().unwrap();
    let p = Cli::from_def(&def("hang"), ws.path()).unwrap();
    let mut req = request("x");
    req.timeout = Duration::from_millis(500);
    assert!(matches!(p.complete(&req), Err(ProviderError::Timeout)));
}

#[cfg(windows)]
fn alive(pid: &str) -> bool {
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(pid)
}

/// Cancel while the CLI runs: the call ends and no child process is left.
#[cfg(windows)]
#[test]
fn a03_06_cancel_kills_the_cli_and_its_children() {
    let ws = tempfile::tempdir().unwrap();
    let path = ws.path().to_owned();
    let runner = std::thread::spawn(move || {
        let p = Cli::from_def(&def("tree"), &path).unwrap();
        p.complete(&request("x"))
    });
    let pid_file = ws.path().join("child.pid");
    let started = Instant::now();
    while !pid_file.exists() {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "CLI never started its helper"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(200));
    let pid = std::fs::read_to_string(&pid_file).unwrap();
    assert!(alive(&pid), "helper should be running before the cancel");
    let at = Instant::now();
    ahw_core::plugin::kill_under(ws.path());
    assert!(runner.join().unwrap().is_err());
    assert!(at.elapsed() < Duration::from_secs(2), "{:?}", at.elapsed());
    std::thread::sleep(Duration::from_millis(300));
    assert!(!alive(&pid), "helper {pid} outlived the cancel");
}
