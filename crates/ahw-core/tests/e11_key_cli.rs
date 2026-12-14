//! `ahw key set|delete|status` (G5a T4): the same key commands as the app, and a key is never
//! printed. The store is `AHW_SECRETS=memory`, so each process starts empty and nothing
//! touches the Windows Credential Manager.

use std::io::Write;
use std::process::{Command, Output, Stdio};

use ahw_core::ai::models::{ModelDef, ModelKind, Models};
use ahw_core::command::add_model;

const KEY: &str = "sk-e11-cli-secret";
const VAR: &str = "AHW_E11_CLI_VAR";

fn home() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let def = ModelDef {
        id: "m1".into(),
        name: "M1".into(),
        kind: ModelKind::OpenAi,
        model_id: "x".into(),
        endpoint: String::new(),
        key_env: VAR.into(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 1000,
        max_parallel: 1,
    };
    add_model(&Models::open(dir.path().join("models.json")), def).unwrap();
    dir
}

fn ahw(home: &tempfile::TempDir, args: &[&str], var: Option<&str>, stdin: &str) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ahw"));
    cmd.env("AHW_DATA_DIR", home.path())
        .env("AHW_SECRETS", "memory")
        .env_remove(VAR)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(v) = var {
        cmd.env(VAR, v);
    }
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn status_names_the_source_and_never_the_value() {
    let h = home();
    let o = ahw(&h, &["key", "status", "m1"], None, "");
    assert!(
        o.status.success() && text(&o).trim() == "missing",
        "{}",
        text(&o)
    );

    let o = ahw(&h, &["key", "status", "m1"], Some(KEY), "");
    assert_eq!(text(&o).trim(), format!("env {VAR}"));
}

#[test]
fn set_reads_the_key_from_stdin_and_never_prints_it() {
    let h = home();
    let o = ahw(&h, &["key", "set", "m1"], None, &format!("{KEY}\n"));
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(text(&o).trim(), "saved: m1");
    assert!(!text(&o).contains(KEY));

    let o = ahw(&h, &["key", "set", "m1"], None, "\n");
    assert!(!o.status.success(), "an empty key is refused");
    assert!(text(&o).contains("trống"), "{}", text(&o));
}

#[test]
fn delete_and_unknown_models() {
    let h = home();
    let o = ahw(&h, &["key", "delete", "m1"], None, "");
    assert!(
        o.status.success() && text(&o).contains("no saved key"),
        "{}",
        text(&o)
    );

    for sub in ["set", "delete", "status"] {
        let o = ahw(&h, &["key", sub, "ghost"], None, "x\n");
        assert!(
            !o.status.success() && text(&o).contains("unknown model"),
            "{sub}"
        );
    }
    // Not a subcommand: usage, exit code 2.
    assert_eq!(
        ahw(&h, &["key", "show", "m1"], None, "").status.code(),
        Some(2)
    );
}
