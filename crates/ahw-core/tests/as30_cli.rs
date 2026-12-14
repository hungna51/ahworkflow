//! AS-30: `ahw assistant ask "..." --model m` runs one turn with a fake model, without a
//! window, prints the answer and writes the chat log. A tool that asks first is refused,
//! since nobody is there to confirm. The model is `ahw-test-plugin cli`; no network, and the
//! key store is `AHW_SECRETS=memory`.

use std::process::{Command, Output};

use ahw_core::ai::models::{ModelDef, ModelKind, Models};
use ahw_core::command::add_model;

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn home() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let def = ModelDef {
        id: "m".into(),
        name: "M".into(),
        kind: ModelKind::Cli,
        model_id: String::new(),
        endpoint: format!("\"{PLUGIN}\" cli usage"),
        key_env: String::new(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 100_000,
        max_parallel: 1,
    };
    add_model(&Models::open(dir.path().join("models.json")), def).unwrap();
    dir
}

fn ahw(home: &tempfile::TempDir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ahw"))
        .env("AHW_DATA_DIR", home.path())
        .env("AHW_SECRETS", "memory")
        .args(args)
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn as30_ask_runs_a_turn_prints_the_answer_and_keeps_the_chat() {
    let h = home();
    let o = ahw(&h, &["assistant", "ask", "xin chào trợ lý", "--model", "m"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // The fake CLI echoes what it was sent, so the question is in the answer.
    assert!(out(&o).contains("xin chào trợ lý"), "{}", out(&o));
    let sessions = h.path().join("assistant/sessions");
    let dirs: Vec<_> = std::fs::read_dir(&sessions).unwrap().flatten().collect();
    assert_eq!(dirs.len(), 1);
    let log = std::fs::read_to_string(dirs[0].path().join("events.jsonl")).unwrap();
    assert!(
        log.contains("\"kind\":\"user\"") && log.contains("\"kind\":\"assistant\""),
        "{log}"
    );
    // The turn is in the cost line.
    let c = ahw(&h, &["assistant", "cost"]);
    assert!(c.status.success());
    assert!(
        out(&c).contains("11") && out(&c).contains('7'),
        "tokens 11 in, 7 out: {}",
        out(&c)
    );
}

#[test]
fn as30_unknown_model_and_missing_model_are_errors_not_panics() {
    let h = home();
    let o = ahw(&h, &["assistant", "ask", "hi", "--model", "nope"]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("nope"));
    assert!(
        !h.path().join("assistant/sessions").exists(),
        "no chat for a model that is missing"
    );
    let o = ahw(&h, &["assistant", "ask", "hi"]);
    assert!(!o.status.success(), "no --model and none in settings");
}
