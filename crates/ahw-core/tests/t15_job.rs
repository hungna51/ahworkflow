//! T15-01: `ahw job <workflow> <job>` says which blocks a job has passed, where it
//! is now and why it stopped, and lists its child jobs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn ahw(args: &[&str], wf: &Path) -> (bool, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ahw"));
    let out = cmd.arg(args[0]).arg(wf).args(&args[1..]).output().unwrap();
    let text = [out.stdout, out.stderr]
        .map(|b| String::from_utf8(b).unwrap())
        .concat();
    (out.status.success(), text)
}

/// A temp workflow folder holding `examples/<name>/workflow.json`.
fn workflow(name: &str) -> tempfile::TempDir {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    let tmp = tempfile::tempdir().unwrap();
    fs::copy(src.join("workflow.json"), tmp.path().join("workflow.json")).unwrap();
    tmp
}

fn trigger(wf: &Path, text: &str) -> String {
    ahw(&["trigger", "src", "--text", text], wf)
        .1
        .trim()
        .to_owned()
}

#[test]
fn t15_01_lists_passed_blocks_the_current_block_and_child_jobs() {
    let tmp = workflow("4-split-gather");
    let wf = tmp.path();
    let job = trigger(wf, r#"["a","b"]"#);
    assert!(ahw(&["step"], wf).0 && ahw(&["step"], wf).0); // src, then split

    let (ok, text) = ahw(&["job", &job], wf);
    let lines: Vec<&str> = text.lines().collect();
    assert!(ok, "{text}");
    assert_eq!(lines.len(), 3, "{text}");
    assert_eq!(lines[0], format!("{job}: passed src, s; no block waiting"));
    assert_eq!(lines[1], format!("  {job}.1: passed nothing yet; at `p`"));
    assert_eq!(lines[2], format!("  {job}.2: passed nothing yet; at `p`"));

    for _ in 0..20 {
        ahw(&["step"], wf);
    }
    let (_, text) = ahw(&["job", &job], wf);
    assert!(
        text.starts_with(&format!("{job}: passed src, s, g; no block waiting")),
        "{text}"
    );
    assert!(text.contains(&format!("  {job}.2: passed p;")), "{text}");
}

#[test]
fn t15_01_says_why_a_job_is_stopped() {
    let tmp = workflow("5-broken");
    let wf = tmp.path();
    let job = trigger(wf, "x");
    assert!(ahw(&["step"], wf).0);
    assert!(!ahw(&["step"], wf).0); // block `c` fails and pauses
    let (_, text) = ahw(&["job", &job], wf);
    assert!(
        text.contains("at `c`, paused: ") && text.contains("no matching overload"),
        "{text}"
    );

    let tmp = workflow("1-chain");
    let wf = tmp.path();
    let job = trigger(wf, "x");
    assert!(ahw(&["pause", "a"], wf).0);
    assert!(ahw(&["step"], wf).0);
    let (_, text) = ahw(&["job", &job], wf);
    assert!(text.contains("at `a`, paused by hand"), "{text}");
    assert!(!ahw(&["job", "nope"], wf).0);
}
