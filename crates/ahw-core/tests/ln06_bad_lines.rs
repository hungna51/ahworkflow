//! G7, LN-06: broken lines from the listener are dropped and noted; the engine carries on (spec item 6).

use serde_json::{Value, json};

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
fn ln_06_three_broken_lines_then_a_job() {
    let script = [
        expect("ready"),
        json!({ "raw": "khong phai json" }),
        json!({ "send": { "la": 1 } }),
        json!({ "raw": "y".repeat(2 << 20) }),
        job("k1", json!({ "don": 1 })),
        expect("ack"),
    ];
    let rig = ListenRig::sourced(&script, &["echo"]);
    rig.host.start().unwrap();
    rig.wait_count("ack", 1);
    assert_eq!(rig.jobs_at("n1").len(), 1, "the job of the good line");
    let log = rig.log();
    assert_eq!(log.matches("not a JSON object").count(), 1, "{log}");
    assert_eq!(log.matches("unknown type `la`").count(), 1, "{log}");
    assert_eq!(log.matches("longer than 1 MB").count(), 1, "{log}");
    assert_eq!(rig.host.status(), ahw_core::host::Status::Running);
}
