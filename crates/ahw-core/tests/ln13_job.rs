//! G7 L2, LN-13 and LN-14: a `job` line makes one job, once per key (spec items 11, 12, 41, 42).

use serde_json::{Value, json};
use std::fs;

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

#[test]
fn ln_13_a_job_line_makes_a_job_with_its_values_and_files() {
    let rig = ListenRig::sourced(&[], &["echo"]);
    let outside = rig.tmp.path().join("ngoai.txt");
    let inside = rig.plugin_dir().join("trong.txt");
    fs::write(&outside, "tuyet doi").unwrap();
    fs::write(&inside, "tuong doi").unwrap();
    rig.script(&[
        expect("ready"),
        job("k1", json!({ "don": { "so": 7 }, "tep": outside })),
        expect("ack"),
        job("k2", json!({ "don": "hai", "tep": "trong.txt" })),
        expect("ack"),
    ]);
    // `x` waits, so the files are deleted while the jobs still need them.
    rig.host.pause("x").unwrap();
    rig.host.start().unwrap();
    rig.wait_count("ack", 2);
    let acks: Vec<Value> = rig
        .received()
        .into_iter()
        .filter(|l| l.get("ack").is_some())
        .collect();
    assert_eq!(acks, [json!({ "ack": "k1" }), json!({ "ack": "k2" })]);
    let jobs = rig.jobs_at("n1");
    assert_eq!(jobs.len(), 2, "one job per line");

    fs::remove_file(&outside).unwrap();
    fs::remove_file(&inside).unwrap();
    rig.host.resume("x").unwrap();
    wait_until("x to finish both jobs", || {
        jobs.iter().all(|j| rig.done("x", j))
    });
    let at_x = |job: &str, rest: &str| {
        rig.wf()
            .join("workspaces/x")
            .join(job)
            .join("in")
            .join(rest)
    };
    let value = |job: &str| -> Value {
        serde_json::from_slice(&fs::read(at_x(job, "don/value.json")).unwrap()).unwrap()
    };
    assert_eq!(value(&jobs[0]), json!({ "so": 7 }));
    assert_eq!(value(&jobs[1]), json!("hai"));
    assert_eq!(
        fs::read_to_string(at_x(&jobs[0], "tep/ngoai.txt")).unwrap(),
        "tuyet doi"
    );
    assert_eq!(
        fs::read_to_string(at_x(&jobs[1], "tep/trong.txt")).unwrap(),
        "tuong doi"
    );
}

#[test]
fn ln_14_the_same_key_makes_no_second_job_until_the_first_has_ended() {
    let one = || job("k1", json!({ "don": 1 }));
    let script = [
        expect("ready"),
        one(),
        expect("ack"),
        one(),
        expect("ack"),
        expect("done"),
        one(),
        expect("ack"),
    ];
    let rig = ListenRig::sourced(&script, &["echo"]);
    rig.host.pause("x").unwrap();
    rig.host.start().unwrap();
    rig.wait_count("ack", 2);
    assert_eq!(
        rig.jobs_at("n1").len(),
        1,
        "sent twice, made once, acknowledged twice"
    );

    rig.host.resume("x").unwrap();
    rig.wait_count("ack", 3);
    assert_eq!(
        rig.jobs_at("n1").len(),
        2,
        "the key of a finished job makes a new job"
    );
}
