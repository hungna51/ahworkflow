//! QA edge cases for T15-01 `ahw job`: crash-cut log, child order, unknown job.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

fn ahw(args: &[&str], wf: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ahw"))
        .arg(args[0])
        .arg(wf)
        .args(&args[1..])
        .output()
        .unwrap();
    let text = [out.stdout, out.stderr]
        .map(|b| String::from_utf8(b).unwrap())
        .concat();
    (out.status.success(), text)
}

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
fn t15_01_qa_children_are_listed_in_numeric_order() {
    let tmp = workflow("4-split-gather");
    let wf = tmp.path();
    let items: Vec<String> = (0..11).map(|i| format!("\"i{i}\"")).collect();
    let job = trigger(wf, &format!("[{}]", items.join(",")));
    assert!(ahw(&["step"], wf).0 && ahw(&["step"], wf).0);
    let (ok, text) = ahw(&["job", &job], wf);
    assert!(ok, "{text}");
    let kids: Vec<&str> = text
        .lines()
        .skip(1)
        .map(|l| l.trim().split(':').next().unwrap())
        .collect();
    let want: Vec<String> = (1..=11).map(|n| format!("{job}.{n}")).collect();
    assert_eq!(kids, want, "{text}");
}

#[test]
fn t15_01_qa_a_log_cut_mid_line_is_skipped_and_a_plain_job_has_one_line() {
    let tmp = workflow("1-chain");
    let wf = tmp.path();
    let job = trigger(wf, "x");
    assert!(ahw(&["step"], wf).0);
    let mut log = fs::OpenOptions::new()
        .append(true)
        .open(wf.join("runs").join(&job).join("events.jsonl"))
        .unwrap();
    log.write_all(b"{\"kind\":\"fini").unwrap();
    let (ok, text) = ahw(&["job", &job], wf);
    assert!(ok, "{text}");
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.starts_with(&format!("{job}: passed src; ")), "{text}");
}

#[test]
fn t15_01_fan_out_keeps_the_paused_branch_after_the_other_finishes() {
    let tmp = workflow("5-broken");
    let wf = tmp.path();
    // Add `y`, wired from `src.text` too, so the job waits at both `c` and `y`.
    let path = wf.join("workflow.json");
    let mut doc: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    doc["blocks"].as_array_mut().unwrap().push(serde_json::json!(
        {"id": "y", "kind": "merge", "config": {"mode": "branch"},
         "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "out", "type": "json"}]}
    ));
    doc["wires"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"from": "src.text", "to": "y.in"}));
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    let job = trigger(wf, "\"not a number\"");
    for _ in 0..4 {
        ahw(&["step"], wf);
    }
    let (ok, text) = ahw(&["job", &job], wf);
    assert!(ok, "{text}");
    assert!(text.contains("at `c`, paused:"), "{text}");
    assert!(!text.contains("no block waiting"), "{text}");
}

#[test]
fn t15_01_qa_unknown_job_names_the_job() {
    let tmp = workflow("1-chain");
    let (ok, text) = ahw(&["job", "nope"], tmp.path());
    assert!(!ok);
    assert!(text.contains("job `nope` has no log"), "{text}");
}
