//! G7 L2, LN-15 and LN-20: `job` lines the engine refuses (spec items 13, 41, 49).

use serde_json::{Value, json};
use std::fs;

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::ListenRig;

fn job(key: &str, outputs: Value) -> Value {
    json!({ "send": { "job": { "block": "n1", "key": key, "outputs": outputs } } })
}

fn expect(kind: &str) -> Value {
    json!({ "expect": kind })
}

#[test]
fn ln_15_a_bad_job_line_gets_a_nack_and_makes_no_job() {
    let long = "k".repeat(201);
    let at = |block: &str, key: &str, outputs: Value| json!({ "send": { "job": { "block": block, "key": key, "outputs": outputs } } });
    let script = [
        expect("ready"),
        at("khong-co", "a", json!({})),
        at("x", "b", json!({})),
        at("n1", "c", json!({ "la": 1 })),
        at("n1", "", json!({})),
        at("n1", &long, json!({})),
        at("n1", "f", json!({ "tep": "khong-co.txt" })),
    ];
    let rig = ListenRig::sourced(&script, &["echo"]);
    rig.host.start().unwrap();
    rig.wait_count("nack", 6);
    let nacks: Vec<Value> = rig
        .received()
        .into_iter()
        .filter_map(|l| l.get("nack").cloned())
        .collect();
    let keys: Vec<&str> = nacks.iter().map(|n| n["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["a", "b", "c", "", long.as_str(), "f"]);
    for n in &nacks {
        assert!(!n["reason"].as_str().unwrap().is_empty(), "{n}");
    }
    assert_eq!(rig.count("ack"), 0);
    assert!(rig.jobs_at("n1").is_empty(), "no job");
}

#[test]
fn ln_20_a_full_queue_refuses_the_next_job() {
    let script = [
        expect("ready"),
        job("k1", json!({ "don": 1 })),
        expect("ack"),
        job("k2", json!({ "don": 2 })),
    ];
    let rig = ListenRig::sourced(&script, &["echo"]);
    // Paused, so the queue keeps what it holds: 9 999 jobs before the listener starts.
    rig.host.pause("n1").unwrap();
    let queue = rig.wf().join("state/queues/n1");
    fs::create_dir_all(&queue).unwrap();
    for n in 0..9_999 {
        fs::write(queue.join(format!("{n}_J{n}.json")), b"{}").unwrap();
    }
    rig.host.start().unwrap();
    rig.wait_count("nack", 1);
    let got = rig.received();
    assert!(
        got.contains(&json!({ "ack": "k1" })),
        "9 999 waiting: one more fits"
    );
    let nack = got.iter().find_map(|l| l.get("nack")).unwrap();
    assert_eq!(nack["key"], "k2");
    assert_eq!(nack["reason"], "hàng đợi đầy");
}
