//! G11 B1: the `run_workflow` module makes a job in another workflow (tests.md RW-01 to RW-11,
//! RW-18 to RW-24).

use std::fs;

use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::events::{self, EventKind};
use ahw_core::registry::{self, RunInput};
use ahw_core::report;
use serde_json::{Map, Value, json};

#[path = "support/rw_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::*;

/// `wfb` with a `manual_input` `m` that feeds nothing.
fn target(r: &Rig) {
    r.write("wfb", json!([input("m", json!({}))]), json!([]));
}

fn write_file(dir: &std::path::Path, name: &str, text: &str) -> std::path::PathBuf {
    fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    fs::write(&p, text).unwrap();
    p
}

/// Triggers `src` of `wfa` with `text` and `files`, runs it, returns (caller job, its answer).
fn fire(a: &Engine, r: &Rig, text: &str, files: &[&std::path::Path]) -> (String, Value) {
    let jobs = a.trigger_files("src", Some(text), files).unwrap();
    drain(a);
    (jobs[0].clone(), answer(&r.dir("wfa"), &jobs[0]))
}

#[test]
fn rw_01_the_kind_is_registered_apart_from_the_g1_set_and_engine_open_has_it() {
    let ctx = Context::new();
    let _g1 = registry::register_builtins(&ctx).unwrap();
    let before = registry::kinds(&ctx);
    assert!(!before.contains(&"run_workflow".to_owned()));
    let _rw = registry::register_run_workflow(&ctx).unwrap();
    assert_eq!(registry::kinds(&ctx).len(), before.len() + 1);
    let ty = registry::get(&ctx, "run_workflow").unwrap();
    let ports = |p: &[registry::Port]| -> Vec<(String, String)> {
        p.iter().map(|p| (p.name.clone(), p.ty.clone())).collect()
    };
    assert_eq!(
        ports(&ty.inputs),
        [
            ("data".into(), "json".into()),
            ("files".into(), "file".into())
        ]
    );
    assert_eq!(ports(&ty.outputs), [("out".into(), "json".into())]);
    assert_eq!(ty.config["max_depth"], json!(20));
    // `Engine::open` has it: a workflow of that kind runs.
    let r = Rig::new();
    target(&r);
    let a = r.caller("m", "text", "file");
    let dir = r.dir("wfa");
    drop(a);
    let open = Engine::open(&dir).unwrap();
    open.trigger("src", Some("x"), None).unwrap();
    drain(&open);
    assert!(!queued(&r.dir("wfb"), "m").is_empty());
}

#[test]
fn rw_02_data_and_files_go_to_the_chosen_ports_as_independent_copies() {
    let r = Rig::new();
    target(&r);
    r.write(
        "wfa",
        json!([
            input("src", json!({ "files_per_job": "all" })),
            { "id": "e", "kind": "emit", "config": { "value": { "a": 1, "b": "x" } },
              "inputs": [port("in", "json")], "outputs": [port("out", "json")] },
            call("call", "wfb", "m", "text", "file"),
        ]),
        json!([
            wire("src.text", "e.in"),
            wire("e.out", "call.data"),
            wire("src.file", "call.files")
        ]),
    );
    let a = r.engine("wfa");
    let f = r.dir("f");
    let (f1, f2) = (
        write_file(&f, "a.txt", "one"),
        write_file(&f, "b.txt", "two"),
    );
    let (ja, out) = fire(&a, &r, "t", &[&f1, &f2]);
    let jb = out["job"].as_str().unwrap().to_owned();
    assert_eq!(
        (out["workflow"].as_str(), out["block"].as_str()),
        (Some("wfb"), Some("m"))
    );
    let inbox = ws(&r.dir("wfb"), "m", &jb).join("in");
    assert_eq!(
        read_json(&inbox.join("text/value.json")),
        json!({ "a": 1, "b": "x" })
    );
    assert_eq!(fs::read_to_string(inbox.join("file/a.txt")).unwrap(), "one");
    assert_eq!(fs::read_to_string(inbox.join("file/b.txt")).unwrap(), "two");
    // Changing the caller's copy afterwards leaves the called job's files as they were.
    fs::write(
        ws(&r.dir("wfa"), "call", &ja).join("in/files/a.txt"),
        "changed",
    )
    .unwrap();
    assert_eq!(fs::read_to_string(inbox.join("file/a.txt")).unwrap(), "one");
}

#[test]
fn rw_03_files_per_job_of_the_target_is_ignored_one_job_gets_every_file() {
    let r = Rig::new();
    r.write(
        "wfb",
        json!([input("m", json!({ "files_per_job": "each" }))]),
        json!([]),
    );
    let a = r.caller("m", "text", "file");
    let f = r.dir("f");
    let files: Vec<_> = ["1", "2", "3"]
        .iter()
        .map(|n| write_file(&f, &format!("{n}.txt"), n))
        .collect();
    let refs: Vec<&std::path::Path> = files.iter().map(|p| p.as_path()).collect();
    let (_, out) = fire(&a, &r, "t", &refs);
    assert_eq!(queued(&r.dir("wfb"), "m"), [out["job"].as_str().unwrap()]);
    let inbox = ws(&r.dir("wfb"), "m", out["job"].as_str().unwrap()).join("in/file");
    assert_eq!(fs::read_dir(inbox).unwrap().count(), 3);
}

#[test]
fn rw_04_unwired_data_and_files_still_make_one_job_with_no_input() {
    let r = Rig::new();
    target(&r);
    r.write(
        "wfa",
        json!([input("src", json!({})), call("call", "wfb", "m", "", "")]),
        // Wired, but the module names no port, so nothing goes in.
        json!([wire("src.text", "call.data")]),
    );
    let a = r.engine("wfa");
    let job = a.trigger("src", Some("t"), None).unwrap();
    drain(&a);
    let out = answer(&r.dir("wfa"), &job);
    assert_eq!(queued(&r.dir("wfb"), "m").len(), 1);
    let inbox = ws(&r.dir("wfb"), "m", out["job"].as_str().unwrap()).join("in");
    assert!(!inbox.join("text").exists() && !inbox.join("file").exists());
}

#[test]
fn rw_05_a_text_port_takes_only_a_string() {
    let r = Rig::new();
    r.write(
        "wfb",
        json!([{ "id": "m", "kind": "manual_input", "outputs": [port("t", "text")] }]),
        json!([]),
    );
    let run = |value: Value, name: &str| {
        r.write(
            name,
            json!([input("src", json!({})),
                { "id": "e", "kind": "emit", "config": { "value": value },
                  "inputs": [port("in", "json")], "outputs": [port("out", "json")] },
                call("call", "wfb", "m", "t", "")]),
            json!([wire("src.text", "e.in"), wire("e.out", "call.data")]),
        );
        let a = r.engine(name);
        a.trigger("src", Some("t"), None).unwrap();
        drain_err(&a)
    };
    assert_eq!(run(json!("xin chào"), "ok"), None);
    assert_eq!(queued(&r.dir("wfb"), "m").len(), 1);
    for (i, bad) in [json!(123), json!({ "x": 1 })].into_iter().enumerate() {
        let err = run(bad, &format!("bad{i}")).expect("an error");
        assert!(err.contains("t"), "{err}");
    }
    assert_eq!(
        queued(&r.dir("wfb"), "m").len(),
        1,
        "no job for the bad ones"
    );
}

#[test]
fn rw_06_the_folder_name_finds_the_workflow_not_its_display_name() {
    let r = Rig::new();
    let dir = r.write("wfb", json!([input("m", json!({}))]), json!([]));
    let flow = json!({ "schema_version": 1, "name": "Tên khác hẳn", "blocks": [input("m", json!({}))], "wires": [] });
    fs::write(dir.join("workflow.json"), flow.to_string()).unwrap();
    let a = r.caller("m", "text", "file");
    fire(&a, &r, "t", &[]);
    assert_eq!(queued(&dir, "m").len(), 1);
}

#[test]
fn rw_07_this_workflow_follows_a_copy_to_another_folder() {
    let r = Rig::new();
    let blocks = json!([
        input("src", json!({})),
        input("sink", json!({})),
        call("call", "__self__", "sink", "text", "")
    ]);
    r.write(
        "old",
        blocks.clone(),
        json!([wire("src.text", "call.data")]),
    );
    // The copy has another folder name and the same file.
    let new = r.dir("new");
    fs::create_dir_all(&new).unwrap();
    fs::copy(
        r.dir("old").join("workflow.json"),
        new.join("workflow.json"),
    )
    .unwrap();
    let a = r.engine("new");
    a.trigger("src", Some("t"), None).unwrap();
    drain(&a);
    // The copy's own engine ran the job it made; the old folder never saw one.
    let made =
        |d: &std::path::Path| fs::read_dir(d.join("workspaces/sink")).map_or(0, |e| e.count());
    assert_eq!(made(&new), 1, "the new folder gets the job");
    assert_eq!(made(&r.dir("old")), 0);
}

#[test]
fn rw_08_a_called_job_keeps_the_revision_of_the_workflow_when_it_was_made() {
    let r = Rig::new();
    let dir = r.write("wfb", json!([input("m", json!({}))]), json!([]));
    let flow = |rev: u64| json!({ "schema_version": 1, "revision": rev, "blocks": [input("m", json!({}))], "wires": [] });
    fs::write(dir.join("workflow.json"), flow(1).to_string()).unwrap();
    let a = r.caller("m", "text", "file");
    let (_, out) = fire(&a, &r, "t", &[]);
    let jb = out["job"].as_str().unwrap();
    fs::write(dir.join("workflow.json"), flow(2).to_string()).unwrap();
    assert_eq!(
        fs::read_to_string(dir.join("runs").join(jb).join("revision"))
            .unwrap()
            .trim(),
        "1"
    );
}

#[test]
fn rw_09_the_caller_goes_on_at_once_and_the_two_jobs_are_independent() {
    let r = Rig::new();
    target(&r);
    let a = r.caller("m", "text", "file");
    let b = r.engine("wfb");
    b.pause("m").unwrap();
    let (ja, out) = fire(&a, &r, "t", &[]);
    let jb = out["job"].as_str().unwrap().to_owned();
    assert!(out["workflow"] == "wfb" && !jb.is_empty());
    // B is paused: the job waits there; A is already done.
    assert_eq!(queued(&r.dir("wfb"), "m"), std::slice::from_ref(&jb));
    assert!(ws(&r.dir("wfa"), "call", &ja).join("done.json").exists());
    b.resume("m").unwrap();
    drain(&b);
    assert!(ws(&r.dir("wfb"), "m", &jb).join("done.json").exists());
    // Cancelling the called job leaves the caller's job alone.
    let (ja2, out2) = fire(&a, &r, "u", &[]);
    b.pause("m").unwrap();
    let jb2 = out2["job"].as_str().unwrap().to_owned();
    assert!(b.cancel(&jb2).is_ok());
    assert!(ws(&r.dir("wfa"), "call", &ja2).join("done.json").exists());
}

#[test]
fn rw_10_a_call_takes_no_engine_lock_of_the_target() {
    let r = Rig::new();
    target(&r);
    let a = r.caller("m", "text", "file");
    // The target is held by "another process": its engine lock is taken.
    let _held = ahw_core::store::EngineLock::acquire_running(&r.dir("wfb")).unwrap();
    for n in 0..3 {
        fire(&a, &r, &format!("t{n}"), &[]);
    }
    assert_eq!(queued(&r.dir("wfb"), "m").len(), 3);
}

#[test]
fn rw_11_both_sides_say_who_called_whom() {
    let r = Rig::new();
    target(&r);
    let a = r.caller("m", "text", "file");
    let (ja, out) = fire(&a, &r, "t", &[]);
    let jb = out["job"].as_str().unwrap();
    let kinds = |dir: &str, job: &str| -> Vec<EventKind> {
        events::read(&r.dir(dir), job)
            .unwrap()
            .into_iter()
            .map(|e| e.kind)
            .collect()
    };
    assert!(kinds("wfa", &ja).contains(&EventKind::CalledWorkflow {
        target_workflow: "wfb".into(),
        target_block: "m".into(),
        target_job: jb.into(),
    }));
    assert!(kinds("wfb", jb).contains(&EventKind::CalledBy {
        caller_workflow: "wfa".into(),
        caller_block: "call".into(),
        caller_job: ja.clone(),
    }));
    let there = report::render(&r.dir("wfa"), &ja).unwrap();
    assert!(
        there.contains("wfb") && there.contains('m') && there.contains(jb),
        "{there}"
    );
    let here = report::render(&r.dir("wfb"), jb).unwrap();
    assert!(
        here.contains("wfa") && here.contains("call") && here.contains(&ja),
        "{here}"
    );
}

#[test]
fn rw_18_a_bad_setup_makes_no_job_and_a_fix_then_resume_makes_it() {
    let r = Rig::new();
    let a = r.caller("m", "text", "file");
    // wfb is not there yet.
    a.trigger("src", Some("t"), None).unwrap();
    assert!(drain_err(&a).is_some(), "a workflow that is not there");
    r.write("wfb", json!([input("m", json!({}))]), json!([]));
    fs::write(r.dir("wfb").join("workflow.json"), "{ not json").unwrap();
    a.resume("call").unwrap();
    assert!(drain_err(&a).is_some(), "a broken workflow.json");
    r.write(
        "wfb",
        json!([{ "id": "m", "kind": "manual_input", "outputs": [port("other", "json")] }]),
        json!([]),
    );
    a.resume("call").unwrap();
    assert!(drain_err(&a).is_some(), "the port is gone");
    assert!(!r.dir("wfb").join("state/queues/m").exists() || queued(&r.dir("wfb"), "m").is_empty());
    r.write("wfb", json!([input("m", json!({}))]), json!([]));
    a.resume("call").unwrap();
    assert_eq!(drain_err(&a), None);
    assert_eq!(
        queued(&r.dir("wfb"), "m").len(),
        1,
        "exactly one job after the fix"
    );
    // Nothing chosen: the engine names the key.
    r.write(
        "wfa2",
        json!([input("src", json!({})), call("call", "", "", "", "")]),
        json!([wire("src.text", "call.data")]),
    );
    let a2 = r.engine("wfa2");
    a2.trigger("src", Some("t"), None).unwrap();
    assert!(drain_err(&a2).unwrap().contains("is required"));
}

#[test]
fn rw_19_the_target_can_be_in_the_middle_or_at_the_end_and_the_job_starts_there() {
    let r = Rig::new();
    r.write(
        "wfb",
        json!([input("first", json!({})),
            { "id": "mid", "kind": "emit", "config": { "value": "dữ liệu" },
              "inputs": [port("in", "json")], "outputs": [port("out", "json")] },
            { "id": "last", "kind": "emit", "config": { "value": "cuối" },
              "inputs": [port("in", "json")], "outputs": [port("out", "json")] }]),
        json!([wire("first.text", "mid.in"), wire("mid.out", "last.in")]),
    );
    let a = r.caller("mid", "in", "");
    let (_, out) = fire(&a, &r, "t", &[]);
    let jb = out["job"].as_str().unwrap();
    let b = r.engine("wfb");
    drain(&b);
    assert!(ws(&r.dir("wfb"), "mid", jb).join("done.json").exists());
    assert!(
        ws(&r.dir("wfb"), "last", jb).join("done.json").exists(),
        "goes on down the wire"
    );
    assert!(
        !ws(&r.dir("wfb"), "first", jb).exists(),
        "the block before does not run"
    );
}

#[test]
fn rw_20_every_input_port_of_the_target_needs_data_and_the_missing_ones_are_named() {
    let r = Rig::new();
    r.write(
        "wfb",
        json!([{ "id": "mg", "kind": "merge", "config": { "mode": "branch" },
            "inputs": [port("a", "json"), port("b", "json")], "outputs": [port("out", "json")] }]),
        json!([]),
    );
    let a = r.caller("mg", "a", "");
    a.trigger_files("src", Some("t"), &[]).unwrap();
    let err = drain_err(&a).expect("port b has nothing");
    assert!(err.contains('b') && !err.contains("`a`"), "{err}");
    assert!(queued(&r.dir("wfb"), "mg").is_empty());
}

#[test]
fn rw_21_a_gather_merge_or_a_block_between_split_and_gather_is_refused() {
    let r = Rig::new();
    r.write(
        "wfb",
        json!([input("src", json!({})),
            { "id": "sp", "kind": "split", "inputs": [port("in", "json")], "outputs": [port("item", "json")] },
            { "id": "mid", "kind": "process", "config": { "command": ["x"] },
              "inputs": [port("in", "json")], "outputs": [port("out", "json")] },
            { "id": "mg", "kind": "merge", "config": { "mode": "gather" },
              "inputs": [port("in", "json")], "outputs": [port("out", "json")] }]),
        json!([wire("src.text", "sp.in"), wire("sp.item", "mid.in"), wire("mid.out", "mg.in")]),
    );
    for (block, port_name) in [("mid", "in"), ("mg", "in")] {
        let a = r.caller_named(&format!("wfa_{block}"), block, port_name, "");
        a.trigger("src", Some("t"), None).unwrap();
        assert!(drain_err(&a).is_some(), "{block}");
        assert!(queued(&r.dir("wfb"), block).is_empty(), "{block}");
    }
    // The split itself is not between them.
    let a = r.caller("sp", "in", "");
    a.trigger("src", Some("[1]"), None).unwrap();
    let _ = drain_err(&a);
    assert_eq!(queued(&r.dir("wfb"), "sp").len(), 1);
}

#[test]
fn rw_23_a_death_before_the_queue_leaves_no_job_and_a_death_after_it_makes_no_second() {
    let r = Rig::new();
    target(&r);
    r.write("wfa", json!([call("call", "wfb", "m", "", "")]), json!([]));
    let ty = registry::get(&r.ctx, "run_workflow").unwrap();
    let ws_a = ws(&r.dir("wfa"), "call", "JOBA");
    fs::create_dir_all(&ws_a).unwrap();
    let config: Map<String, Value> = json!({ "workflow": "wfb", "block": "m", "data_port": "", "files_port": "", "max_depth": 20 })
        .as_object().unwrap().clone();
    let inputs = Map::new();
    let run = || {
        (ty.run)(&RunInput {
            job: "JOBA",
            workspace: &ws_a,
            config: &config,
            inputs: &inputs,
        })
    };
    // Died while the files were being copied: a half-made inbox and a record not yet sent.
    let half = ws(&r.dir("wfb"), "m", "JOBB").join("in/file");
    fs::create_dir_all(&half).unwrap();
    fs::write(half.join("half.txt"), "x").unwrap();
    fs::write(
        ws_a.join("dispatch.json"),
        json!({ "target_dir": r.dir("wfb"), "target_block": "m", "target_job": "JOBB", "dispatched": false }).to_string(),
    )
    .unwrap();
    assert!(
        queued(&r.dir("wfb"), "m").is_empty(),
        "nothing queued by the half-made job"
    );
    let first = run().unwrap();
    assert_eq!(queued(&r.dir("wfb"), "m"), ["JOBB"]);
    assert!(
        !half.join("half.txt").exists(),
        "the inbox is made again from nothing"
    );
    // Died after the queue and before `done.json`: running again gives the same answer.
    let second = run().unwrap();
    assert_eq!(first, second);
    assert_eq!(queued(&r.dir("wfb"), "m").len(), 1);
}

#[test]
fn rw_24_a_call_touches_nothing_else_and_ahw_trigger_keeps_its_old_rules() {
    let r = Rig::new();
    let dir = r.write("wfb", json!([input("m", json!({})), { "id": "p", "kind": "process", "config": { "command": ["x"] },
        "inputs": [port("in", "json")], "outputs": [port("out", "json")] }]), json!([]));
    let before = fs::read(dir.join("workflow.json")).unwrap();
    let a = r.caller("m", "text", "file");
    let (_, out) = fire(&a, &r, "t", &[]);
    assert_eq!(fs::read(dir.join("workflow.json")).unwrap(), before);
    assert!(!out.to_string().contains("Teams") && !out.to_string().contains("đơn"));
    // `Engine::trigger` into a block with input ports does not check them, as before G11.
    let b = r.engine("wfb");
    assert!(b.trigger("p", Some("x"), None).is_ok());
}
