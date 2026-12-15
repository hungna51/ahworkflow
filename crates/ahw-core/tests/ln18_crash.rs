//! G7 L2, LN-18: an engine killed between `job` and `ack` neither loses nor doubles the job (spec item 12, N2).

use serde_json::{Value, json};
use std::process::{Child, Command, Stdio};

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{ListenRig, wait_until};

fn job(key: &str, outputs: Value) -> Value {
    json!({ "send": { "job": { "block": "n1", "key": key, "outputs": outputs } } })
}

fn expect(kind: &str) -> Value {
    json!({ "expect": kind })
}

/// `ahw run` on the rig's workflow; `die_at` names the point where it ends itself.
fn ahw_run(rig: &ListenRig, die_at: Option<&str>) -> Child {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ahw"));
    c.arg("run")
        .arg(rig.wf())
        .env("AHW_DATA_DIR", rig.tmp.path())
        .env("AHW_SECRETS", "memory")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(point) = die_at {
        c.env("AHW_G7_DIE_AT", point);
    }
    c.spawn().unwrap()
}

/// The engine dies at `point`; it runs again and the plugin sends the same key again.
fn killed_at(point: &str) {
    let script = [
        expect("ready"),
        job("k1", json!({ "don": 1 })),
        expect("ack"),
    ];
    // `x` takes two seconds, so the job is still unfinished when the key comes again.
    let rig = ListenRig::sourced(&script, &["sleep", "2"]);
    let mut first = ahw_run(&rig, Some(point));
    wait_until("the engine to die", || first.try_wait().unwrap().is_some());
    assert_eq!(
        first.wait().unwrap().code(),
        Some(86),
        "died at the named point"
    );

    let mut second = ahw_run(&rig, None);
    wait_until("the job to reach the end", || {
        rig.jobs_at("x").iter().any(|j| rig.done("x", j))
    });
    std::thread::sleep(std::time::Duration::from_millis(1500));
    second.kill().unwrap();
    second.wait().unwrap();
    assert_eq!(rig.jobs_at("n1").len(), 1, "exactly one job for the key");
    assert_eq!(rig.jobs_at("x").len(), 1);
}

#[test]
fn ln_18_killed_after_the_record_was_written() {
    killed_at("record");
}

#[test]
fn ln_18_killed_after_the_job_was_made() {
    killed_at("job");
}

#[test]
fn ln_18_killed_after_the_ack_was_sent() {
    killed_at("ack");
}
