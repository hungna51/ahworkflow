//! KH-59, KH-61 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B3; items 38, 39, N8): what the ping
//! log holds, how the pings are costed, and that no key or prompt gets into the logs.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::fs;
use std::path::Path;

use ahw_core::ai::cost::cost_report;
use ahw_core::secrets::SecretStore;
use keep_rig::{read_step, warm_rig};
use serde_json::json;

#[test]
fn kh59_every_ping_is_a_line_and_costs_its_own_money() {
    let kr = warm_rig(vec![read_step()], json!({}));
    let j1 = kr.go("D-1");
    let before = cost_report(&kr.wf(), 0).unwrap();
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    for n in 1..=3 {
        kr.tick(&kw, 50 * n, 0);
    }
    let lines = kr.jsonl("ai1");
    assert_eq!(lines.len(), 4, "a start and three pings");
    assert_eq!(lines[0]["event"], "start");
    for ping in &lines[1..] {
        let mut keys: Vec<_> = ping.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        let want = [
            "cache_read",
            "cache_write",
            "input",
            "key",
            "model",
            "module",
            "output",
            "result",
            "ts",
            "usd",
        ];
        assert_eq!(keys, want);
        assert_eq!(ping["result"], "hit");
    }
    let after = cost_report(&kr.wf(), 0).unwrap();
    assert!(
        (after.keepwarm.usd - 0.09).abs() < 1e-9,
        "{}",
        after.keepwarm.usd
    );
    assert_eq!(after.by_block, before.by_block, "ai1 costs what it did");
    assert!((after.total.usd - before.total.usd - 0.09).abs() < 1e-9);
    assert!(!kr.of_kind(&j1, "ai_call").is_empty());
    kr.tick(&kw, 200, 0);
    kr.tick(&kw, 250, 0);
    let stop = kr.jsonl("ai1").pop().unwrap();
    assert!(
        stop["event"] == "stop" && stop["reason"].is_string(),
        "{stop}"
    );
}

fn scan(dir: &Path, needles: &[&str], hits: &mut Vec<String>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.ends_with("workspaces") {
                scan_runs(&p, needles, hits);
            } else {
                scan(&p, needles, hits);
            }
        } else {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let ours = name == "keepwarm.jsonl" || name == "events.jsonl" || name == "run.log";
            let text = fs::read_to_string(&p).unwrap_or_default();
            for n in needles {
                if ours && text.contains(n) {
                    hits.push(format!("{} has {n}", p.display()));
                }
            }
        }
    }
}

/// The `run.log` of every job in a workspace.
fn scan_runs(dir: &Path, needles: &[&str], hits: &mut Vec<String>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.path().is_dir() {
            scan(&e.path(), needles, hits);
        }
    }
}

#[test]
fn kh61_a_rejected_ping_leaves_neither_the_key_nor_the_prompt_in_a_log() {
    const KEY: &str = "sk-kh61-API";
    const PROMPT: &str = "LOI-NHAC-KH61";
    let kr = warm_rig(vec![json!({ "status": 401 })], json!({ "prompt": PROMPT }));
    kr.store.set("model:m1", KEY).unwrap();
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    kr.tick(&kw, 50, 0);
    let ping = kr.pings("ai1").pop().unwrap();
    assert_eq!(ping["result"], "error");
    assert!(ping["error"].as_str().unwrap().contains("***"), "{ping}");
    let mut hits = vec![];
    scan(&kr.wf(), &[KEY, PROMPT], &mut hits);
    assert!(hits.is_empty(), "{hits:?}");
}
