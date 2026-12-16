//! G11 B1: how deep calls go and the call of a workflow into itself (RW-16, RW-17).

use std::fs;

use serde_json::json;

#[path = "support/rw_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::*;

fn child_depth(r: &Rig, job: &str) -> u64 {
    let text = fs::read_to_string(r.dir("wfs").join("runs").join(job).join("call_depth"));
    text.unwrap().trim().parse().unwrap()
}

/// `wfa` calls itself at `src`, as many times as `max_depth` lets it.
fn selfcall(r: &Rig, max_depth: u64) -> ahw_core::engine::Engine {
    let mut c = call("call", "__self__", "src", "text", "");
    c["config"]["max_depth"] = json!(max_depth);
    r.write(
        "wfa",
        json!([input("src", json!({})), c]),
        json!([wire("src.text", "call.data")]),
    );
    r.engine("wfa")
}

#[test]
fn rw_16_a_workflow_may_call_itself_and_the_two_jobs_run_one_after_the_other() {
    let r = Rig::new();
    let a = selfcall(&r, 1);
    // Valid: a call is not a wire, so the graph has no cycle.
    assert!(
        ahw_core::model::Workflow::load(&r.dir("wfa"))
            .unwrap()
            .validate(&Default::default())
            .is_ok()
    );
    let job0 = a.trigger("src", Some("t"), None).unwrap();
    // The first job calls the second; the second is stopped by `max_depth = 1` after it.
    let err = drain_err(&a);
    assert!(err.is_some_and(|e| e.contains('1')), "stopped at the limit");
    let out = answer(&r.dir("wfa"), &job0);
    let job1 = out["job"].as_str().unwrap();
    assert!(
        ws(&r.dir("wfa"), "src", job1).join("done.json").exists(),
        "job 1 ran after job 0 ended"
    );
    assert!(ws(&r.dir("wfa"), "call", &job0).join("done.json").exists());
}

#[test]
fn rw_17_call_depth_counts_calls_survives_a_split_and_stops_at_the_limit() {
    let r = Rig::new();
    let a = selfcall(&r, 2);
    let job0 = a.trigger("src", Some("t"), None).unwrap();
    let depth = |job: &str| -> u64 {
        fs::read_to_string(r.dir("wfa").join("runs").join(job).join("call_depth"))
            .map_or(0, |s| s.trim().parse().unwrap())
    };
    assert_eq!(depth(&job0), 0);
    let err = drain_err(&a).expect("the limit is reached");
    assert!(err.contains('2'), "{err}");
    let job1 = answer(&r.dir("wfa"), &job0)["job"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(depth(&job1), 1);
    let job2 = answer(&r.dir("wfa"), &job1)["job"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(depth(&job2), 2);
    // At the limit nothing more is made: the third job has no answer.
    assert!(
        !ws(&r.dir("wfa"), "call", &job2)
            .join("out/out/value.json")
            .exists()
    );
    // A child job of a split goes on at the depth of its parent.
    let emit = |id: &str, v: serde_json::Value| {
        json!({ "id": id, "kind": "emit", "config": { "value": v },
        "inputs": [port("in", "json")], "outputs": [port("out", "json")] })
    };
    r.write("wfs", json!([input("src", json!({})), emit("e", json!([1, 2])),
        { "id": "sp", "kind": "split", "inputs": [port("in", "json")], "outputs": [port("item", "json")] },
        emit("t", json!(0))]),
        json!([wire("src.text", "e.in"), wire("e.out", "sp.in"), wire("sp.item", "t.in")]));
    let s = r.engine("wfs");
    let parent = s.trigger("src", Some("x"), None).unwrap();
    let dir = r.dir("wfs").join("runs").join(&parent);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("call_depth"), "1").unwrap();
    drain(&s);
    assert_eq!(child_depth(&r, &format!("{parent}.1")), 1);
    assert_eq!(child_depth(&r, &format!("{parent}.2")), 1);
}
