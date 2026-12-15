//! V10: an edit that would take a block or wire from an unfinished job is
//! refused, by the revision that job runs at (G2 tests.md, V10-01 to V10-07).

use std::fs;
use std::path::Path;
use std::sync::Arc;

use ahw_core::command::{Command as C, CommandError as E, Editor};
use ahw_core::context::{Context, Registration};
use ahw_core::engine::Engine;
use ahw_core::model::Position;
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::store::Queue;
use ahw_core::types::PortTypes;
use serde_json::{Map, Value, json};

fn port(n: &str, ty: &str) -> Value {
    json!({ "name": n, "type": ty })
}

/// Hands its input on unchanged.
fn pass() -> BlockType {
    BlockType {
        kind: "pass".to_owned(),
        inputs: vec![Port::new("in", "json")],
        outputs: vec![Port::new("out", "json")],
        config: Map::new(),
        run: Arc::new(|input| {
            let v = input.inputs.get("in").cloned().unwrap_or(Value::Null);
            Ok(Map::from_iter([("out".to_owned(), v)]))
        }),
    }
}

fn ctx() -> (Context, Vec<Registration>) {
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register(&ctx, pass()).unwrap());
    (ctx, regs)
}

fn engine(dir: &Path) -> (Engine, Vec<Registration>) {
    let (ctx, regs) = ctx();
    (Engine::new(dir, ctx).unwrap(), regs)
}

fn editor(dir: &Path) -> (Editor, Vec<Registration>) {
    let (ctx, regs) = ctx();
    (Editor::open(dir, ctx, PortTypes::default()).unwrap(), regs)
}

fn pass_block(id: &str) -> Value {
    json!({ "id": id, "kind": "pass",
        "inputs": [port("in", "json")], "outputs": [port("out", "json")] })
}

/// `src -> x -> y`, and `z` with nothing wired.
fn chain(dir: &Path) {
    let wf = json!({ "schema_version": 1, "revision": 1,
        "blocks": [
            { "id": "src", "kind": "manual_input", "outputs": [port("text", "json")] },
            pass_block("x"), pass_block("y"), pass_block("z"),
        ],
        "wires": [
            { "from": "src.text", "to": "x.in" },
            { "from": "x.out", "to": "y.in" },
        ] });
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
}

/// One job that `src` has run; it waits in `x`'s queue.
fn job_at_x(dir: &Path) -> String {
    let (eng, _regs) = engine(dir);
    let job = eng.trigger("src", Some("go"), None).unwrap();
    assert_eq!(eng.step().unwrap(), 1);
    assert_eq!(
        Queue::open(dir, "x").unwrap().jobs().unwrap(),
        std::slice::from_ref(&job)
    );
    job
}

fn remove(id: &str) -> C {
    C::RemoveBlock { id: id.into() }
}

fn disconnect(from: &str, to: &str) -> C {
    C::Disconnect {
        from: from.into(),
        to: to.into(),
    }
}

/// The blocks and job count of a refusal; the message names both too.
fn pending(err: E) -> (Vec<String>, usize) {
    let msg = err.to_string();
    match err {
        E::JobsPending { blocks, jobs } => {
            for b in &blocks {
                assert!(msg.contains(&format!("`{b}`")), "{msg} names {b}");
            }
            assert!(msg.contains(&jobs.to_string()), "{msg} counts {jobs}");
            (blocks, jobs)
        }
        other => panic!("expected JobsPending, got {other:?}"),
    }
}

/// Refused: the workflow, the file and the revision stay as they were.
fn refused(ed: &mut Editor, dir: &Path, cmd: C) -> (Vec<String>, usize) {
    let (before, file) = (ed.workflow().clone(), fs::read(dir.join("workflow.json")));
    let err = ed.apply(cmd).unwrap_err();
    assert_eq!(ed.workflow(), &before);
    assert_eq!(fs::read(dir.join("workflow.json")).ok(), file.ok());
    pending(err)
}

#[test]
fn v10_01_removing_a_block_with_queued_jobs_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    chain(dir);
    job_at_x(dir);
    let (mut ed, _regs) = editor(dir);
    assert_eq!(refused(&mut ed, dir, remove("x")), (vec!["x".into()], 1));
    // The job still goes on to `y` by its revision.
    assert_eq!(refused(&mut ed, dir, remove("y")), (vec!["y".into()], 1));
}

#[test]
fn v10_02_removing_a_block_with_an_inflight_job_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    chain(dir);
    let job = job_at_x(dir);
    let q = Queue::open(dir, "x").unwrap();
    assert_eq!(q.take().unwrap().map(|t| t.0), Some(job.clone()));
    assert_eq!(q.inflight().unwrap(), [job]);
    let (mut ed, _regs) = editor(dir);
    assert_eq!(refused(&mut ed, dir, remove("x")), (vec!["x".into()], 1));
}

#[test]
fn v10_03_a_block_with_only_old_workspaces_can_go_and_they_stay_on_disk() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    chain(dir);
    let job = job_at_x(dir);
    let (eng, _regs) = engine(dir);
    while eng.step().unwrap() > 0 {}
    drop(eng);
    let ws = dir.join("workspaces/x").join(&job);
    assert!(ws.join("done.json").exists());

    let (mut ed, _regs) = editor(dir);
    ed.apply(remove("x")).unwrap();
    assert!(ed.workflow().blocks.iter().all(|b| b.id != "x"));
    assert!(ws.join("done.json").exists(), "the workspace stays");
}

#[test]
fn v10_04_a_wire_an_old_revision_job_still_needs_stays_others_can_go() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    chain(dir);
    job_at_x(dir); // pinned to revision 1
    let (mut ed, _regs) = editor(dir);
    // The workflow moves on: revision 2 adds `x -> z`, which the job never had.
    ed.apply(C::Connect {
        from: "x.out".into(),
        to: "z.in".into(),
    })
    .unwrap();

    let (blocks, jobs) = refused(&mut ed, dir, disconnect("x.out", "y.in"));
    assert_eq!((blocks, jobs), (vec!["x".into(), "y".into()], 1));
    // Nobody needs these: `src` already ran, and `x -> z` is not in revision 1.
    ed.apply(disconnect("src.text", "x.in")).unwrap();
    ed.apply(disconnect("x.out", "z.in")).unwrap();
}

#[test]
fn v10_05_removing_a_gather_merge_with_children_outstanding_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let wf = json!({ "schema_version": 1,
        "blocks": [
            { "id": "src", "kind": "manual_input", "outputs": [port("text", "json")] },
            { "id": "s", "kind": "split",
                "inputs": [port("in", "json")], "outputs": [port("item", "json")] },
            pass_block("p"),
            { "id": "m", "kind": "merge", "config": { "mode": "gather" },
                "inputs": [port("in", "json")], "outputs": [port("out", "json")] },
        ],
        "wires": [
            { "from": "src.text", "to": "s.in" },
            { "from": "s.item", "to": "p.in" },
            { "from": "p.out", "to": "m.in" },
        ] });
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
    let job = {
        let (eng, _regs) = engine(dir);
        let job = eng.trigger("src", Some("[1, 2, 3]"), None).unwrap();
        eng.step().unwrap(); // src
        eng.step().unwrap(); // split: three children wait at `p`
        job
    };
    assert!(dir.join(format!("state/gather/m/{job}.json")).exists());
    // Only the gather is left: the children leave `p` without delivering.
    let p = Queue::open(dir, "p").unwrap();
    while let Some((child, _)) = p.take().unwrap() {
        p.complete(&child).unwrap();
    }

    let (mut ed, _regs) = editor(dir);
    assert_eq!(refused(&mut ed, dir, remove("m")), (vec!["m".into()], 1));
    // The parent waits at `m`, so blocks before it are free.
    ed.apply(remove("p")).unwrap();
}

#[test]
fn v10_06_undoing_an_add_block_whose_block_has_jobs_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    chain(dir);
    let (mut ed, _regs) = editor(dir);
    let change = ed
        .apply(C::AddBlock {
            kind: "pass".into(),
            position: Position { x: 0.0, y: 0.0 },
        })
        .unwrap();
    let ahw_core::change::Edit::AddBlock { block, .. } = change.forward else {
        panic!("AddBlock gives an AddBlock edit");
    };
    Queue::open(dir, &block.id)
        .unwrap()
        .push("j1", b"{}")
        .unwrap();

    let before = ed.workflow().clone();
    let err = ed.undo().unwrap_err();
    assert_eq!(pending(err), (vec![block.id.clone()], 1));
    assert_eq!(ed.workflow(), &before);
    assert!(ed.history().can_undo(), "the step is kept");
    // Same reason as removing it outright.
    assert_eq!(
        refused(&mut ed, dir, remove(&block.id)),
        (vec![block.id], 1)
    );
}

#[test]
fn v10_07_a_refusal_names_every_block_and_counts_every_job() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    chain(dir);
    for (block, job) in [("x", "j1"), ("x", "j2"), ("y", "j3")] {
        Queue::open(dir, block).unwrap().push(job, b"{}").unwrap();
    }
    let (mut ed, _regs) = editor(dir);
    assert_eq!(refused(&mut ed, dir, remove("x")), (vec!["x".into()], 2));
    // j1 and j2 go on to `y`; j3 is there already.
    assert_eq!(refused(&mut ed, dir, remove("y")), (vec!["y".into()], 3));
    assert_eq!(
        refused(&mut ed, dir, disconnect("x.out", "y.in")),
        (vec!["x".into(), "y".into()], 2)
    );
    ed.apply(remove("z")).unwrap();
}
