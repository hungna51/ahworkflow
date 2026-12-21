//! G17 item 24 (AJ-01..07): a job made with `--ma-don` is found by the order, and the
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
    workflow_of("1-chain")
}

fn workflow_of(name: &str) -> tempfile::TempDir {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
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
    let long = "x".repeat(101);
    for bad in [
        "../x",
        "a/b",
        "a\\b",
        "..",
        "CON",
        "nul.txt",
        "com1",
        "Lpt9",
        "a*b",
        "a?b",
        "a|b",
        "a<b",
        "a\"b",
        "a ",
        "x.",
        ".x",
        " x",
        long.as_str(),
    ] {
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

#[test]
fn aj_02_bad_names_leave_nothing_behind() {
    let tmp = workflow();
    let wf = tmp.path();
    assert!(!ahw(&["trigger", "src", "--ma-don", "CON"], wf).0);
    assert!(!wf.join("runs").exists() || fs::read_dir(wf.join("runs")).unwrap().next().is_none());
}

#[test]
fn aj_04_a_finished_order_can_run_again_a_live_one_cannot() {
    let tmp = workflow();
    let wf = tmp.path();
    let (_, first) = ahw(&["trigger", "src", "--text", "x", "--ma-don", "D-9"], wf);
    for _ in 0..4 {
        assert!(ahw(&["step"], wf).0);
    }
    let (ok, second) = ahw(&["trigger", "src", "--text", "x", "--ma-don", "D-9"], wf);
    assert!(ok, "{second}");
    assert_ne!(first.trim(), second.trim());
    assert_eq!(don_json(wf, "D-9")["job"], second.trim());
    assert!(!ahw(&["trigger", "src", "--ma-don", "D-9"], wf).0);
}

#[test]
fn aj_05_a_cancelled_order_can_run_again() {
    let tmp = workflow();
    let wf = tmp.path();
    let (_, first) = ahw(&["trigger", "src", "--ma-don", "D-5"], wf);
    assert!(ahw(&["cancel", first.trim()], wf).0);
    let (ok, text) = ahw(&["trigger", "src", "--ma-don", "D-5"], wf);
    assert!(ok, "{text}");
}

#[test]
fn aj_06_a_state_file_of_a_job_that_is_gone_is_stale() {
    let tmp = workflow();
    let wf = tmp.path();
    fs::create_dir_all(wf.join("state/don")).unwrap();
    fs::write(
        wf.join("state/don/D-6.json"),
        r#"{"ma_don":"D-6","job":"GONE","paused":true,"paused_at_ms":1}"#,
    )
    .unwrap();
    let (ok, job) = ahw(&["trigger", "src", "--ma-don", "D-6"], wf);
    assert!(ok, "{job}");
    let st = don_json(wf, "D-6");
    assert_eq!(st["job"], job.trim());
    assert_eq!(st["paused"], false);
}

#[test]
fn aj_07_child_jobs_of_a_paused_order_are_held() {
    let tmp = workflow_of("4-split-gather");
    let wf = tmp.path();
    let (_, job) = ahw(
        &[
            "trigger",
            "src",
            "--text",
            r#"["a","b"]"#,
            "--ma-don",
            "D-8",
        ],
        wf,
    );
    let job = job.trim();
    assert!(ahw(&["step"], wf).0 && ahw(&["step"], wf).0); // src, then split
    assert!(ahw(&["pause-don", "D-8"], wf).0);
    for _ in 0..4 {
        assert!(ahw(&["step"], wf).0);
    }
    let (_, text) = ahw(&["job", job], wf);
    assert!(
        text.contains(&format!("  {job}.1: passed nothing yet; at `p`")),
        "{text}"
    );
    assert!(ahw(&["resume-don", "D-8"], wf).0);
    for _ in 0..4 {
        assert!(ahw(&["step"], wf).0);
    }
    let (_, text) = ahw(&["job", job], wf);
    assert!(text.contains(&format!("  {job}.1: passed p")), "{text}");
}
