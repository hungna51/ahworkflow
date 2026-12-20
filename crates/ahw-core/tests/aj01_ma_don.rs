//! G17 item 24 (AJ-01..04): a job made with `--ma-don` is found by the order, and the
//! order's job pauses and resumes as a whole. Real `ahw` binary, no network.

use std::fs;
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

fn workflow() -> tempfile::TempDir {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/1-chain");
    let tmp = tempfile::tempdir().unwrap();
    fs::copy(src.join("workflow.json"), tmp.path().join("workflow.json")).unwrap();
    tmp
}

fn don_json(wf: &Path, don: &str) -> serde_json::Value {
    let (ok, text) = ahw(&["don", don], wf);
    assert!(ok, "{text}");
    serde_json::from_str(text.trim()).unwrap()
}

#[test]
fn aj_01_trigger_with_ma_don_writes_the_state_file() {
    let tmp = workflow();
    let wf = tmp.path();
    let (ok, job) = ahw(&["trigger", "src", "--text", "x", "--ma-don", "D-100"], wf);
    assert!(ok, "{job}");
    let st = don_json(wf, "D-100");
    assert_eq!(st["ma_don"], "D-100");
    assert_eq!(st["job"], job.trim());
    assert_eq!(st["paused"], false);
    assert!(wf.join("state/don/D-100.json").exists());
}

#[test]
fn aj_02_one_order_has_one_job_and_the_name_is_checked() {
    let tmp = workflow();
    let wf = tmp.path();
    assert!(ahw(&["trigger", "src", "--ma-don", "D-1"], wf).0);
    let (ok, text) = ahw(&["trigger", "src", "--ma-don", "D-1"], wf);
    assert!(!ok && text.contains("has a job already"), "{text}");
    for bad in ["../x", "a/b", "a\\b", ".."] {
        let (ok, text) = ahw(&["trigger", "src", "--ma-don", bad], wf);
        assert!(!ok && text.contains("not a usable ma_don"), "{bad}: {text}");
    }
    assert!(!ahw(&["don", "D-404"], wf).0);
    assert!(!ahw(&["pause-don", "D-404"], wf).0);
}

#[test]
fn aj_03_a_paused_order_does_not_move_and_resume_lets_it_go() {
    let tmp = workflow();
    let wf = tmp.path();
    let (_, held) = ahw(&["trigger", "src", "--text", "x", "--ma-don", "D-7"], wf);
    let (_, free) = ahw(&["trigger", "src", "--text", "y"], wf);
    let (held, free) = (held.trim(), free.trim());
    assert!(ahw(&["pause-don", "D-7"], wf).0);
    let st = don_json(wf, "D-7");
    assert_eq!(st["paused"], true);
    assert!(st["paused_at_ms"].as_u64().unwrap() > 0);

    for _ in 0..4 {
        assert!(ahw(&["step"], wf).0);
    }
    let (_, text) = ahw(&["job", free], wf);
    assert!(text.contains("passed src, a, b"), "{text}");
    let (_, text) = ahw(&["job", held], wf);
    assert!(text.contains("passed nothing yet; at `src`"), "{text}");

    assert!(ahw(&["resume-don", "D-7"], wf).0);
    assert_eq!(don_json(wf, "D-7")["paused"], false);
    for _ in 0..4 {
        assert!(ahw(&["step"], wf).0);
    }
    let (_, text) = ahw(&["job", held], wf);
    assert!(text.contains("passed src, a, b"), "{text}");
}
