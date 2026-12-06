//! V8: a job runs every step by the blocks and wires of the revision it was
//! created at, not by whatever the workflow is now (G2 tests.md, V8-01 to V8-04).

use std::fs;
use std::path::Path;
use std::sync::Arc;

use ahw_core::command::{Command as C, Editor};
use ahw_core::context::{Context, Registration};
use ahw_core::engine::Engine;
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::store::Queue;
use ahw_core::types::PortTypes;
use serde_json::{Map, Value, json};

fn port(n: &str, ty: &str) -> Value {
    json!({ "name": n, "type": ty })
}

/// Outputs its own `tag` config, so the output says which config ran.
fn tag() -> BlockType {
    BlockType {
        kind: "tag".to_owned(),
        inputs: vec![Port::new("in", "json")],
        outputs: vec![Port::new("out", "json")],
        config: Map::from_iter([("tag".to_owned(), json!("default"))]),
        run: Arc::new(|input| {
            let tag = input.config.get("tag").cloned().unwrap_or(Value::Null);
            Ok(Map::from_iter([("out".to_owned(), tag)]))
        }),
    }
}

fn engine(dir: &Path) -> (Engine, Vec<Registration>) {
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register(&ctx, tag()).unwrap());
    (Engine::new(dir, ctx).unwrap(), regs)
}

fn editor(dir: &Path) -> (Editor, Vec<Registration>) {
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register(&ctx, tag()).unwrap());
    (Editor::open(dir, ctx, PortTypes::default()).unwrap(), regs)
}

fn drain(engine: &Engine) {
    while engine.step().unwrap() > 0 {}
}

fn tagged(id: &str, tag: &str) -> Value {
    json!({ "id": id, "kind": "tag", "config": { "tag": tag },
        "inputs": [port("in", "json")], "outputs": [port("out", "json")] })
}

/// `src` feeds `x` and `y`; the wires say which of them gets the job.
fn write_workflow(dir: &Path, revision: u64, wires: &[(&str, &str)]) {
    let wires: Vec<Value> = wires
        .iter()
        .map(|(f, t)| json!({ "from": f, "to": t }))
        .collect();
    let wf = json!({ "schema_version": 1, "revision": revision,
        "blocks": [
            { "id": "src", "kind": "manual_input", "outputs": [port("text", "json")] },
            tagged("x", "old"),
            tagged("y", "old"),
        ],
        "wires": wires });
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
}

fn output(dir: &Path, block: &str, job: &str) -> Value {
    let path = dir.join(format!("workspaces/{block}/{job}/out/out/value.json"));
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn done(dir: &Path, block: &str, job: &str) -> bool {
    dir.join(format!("workspaces/{block}/{job}/done.json"))
        .exists()
}

fn set_tag(ed: &mut Editor, id: &str, tag: &str) {
    let config = json!({ "tag": tag });
    ed.apply(C::SetBlockConfig {
        id: id.into(),
        config,
    })
    .unwrap();
}

#[test]
fn v8_01_a_running_job_finishes_with_the_config_it_started_with() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write_workflow(dir, 1, &[("src.text", "x.in")]);
    let job = {
        let (eng, _regs) = engine(dir);
        let job = eng.trigger("src", Some("go"), None).unwrap();
        assert_eq!(eng.step().unwrap(), 1); // src ran; the job waits at x
        job
    };

    let (mut ed, _ed_regs) = editor(dir);
    set_tag(&mut ed, "x", "new");
    assert_eq!(ed.workflow().revision, 2);
    drop(ed);

    let (eng, _regs) = engine(dir);
    drain(&eng);
    assert_eq!(output(dir, "x", &job), "old");
}

#[test]
fn v8_02_a_job_created_after_the_edit_uses_the_new_config() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write_workflow(dir, 1, &[("src.text", "x.in")]);
    let (mut ed, _ed_regs) = editor(dir);
    set_tag(&mut ed, "x", "new");
    drop(ed);

    let (eng, _regs) = engine(dir);
    let job = eng.trigger("src", Some("go"), None).unwrap();
    drain(&eng);
    assert_eq!(output(dir, "x", &job), "new");
}

#[test]
fn v8_03_an_old_job_follows_the_wires_of_its_own_revision() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write_workflow(dir, 1, &[("src.text", "x.in")]);
    let old = {
        let (eng, _regs) = engine(dir);
        eng.trigger("src", Some("go"), None).unwrap() // not run yet
    };

    // The wire moves from x to y before src runs. Written to the file: the editor refuses to
    // move a wire a pending job needs (V10-04), but a hand edit or a restore can still do it.
    fs::create_dir_all(dir.join("state/revisions")).unwrap();
    fs::copy(
        dir.join("workflow.json"),
        dir.join("state/revisions/1.json"),
    )
    .unwrap();
    write_workflow(dir, 2, &[("src.text", "y.in")]);

    let (eng, _regs) = engine(dir);
    let fresh = eng.trigger("src", Some("go"), None).unwrap();
    drain(&eng);
    assert!(done(dir, "x", &old) && !done(dir, "y", &old));
    assert!(done(dir, "y", &fresh) && !done(dir, "x", &fresh));
}

#[test]
fn v8_04_a_job_run_again_after_a_kill_keeps_its_pinned_revision() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write_workflow(dir, 1, &[("src.text", "x.in")]);
    let job = {
        let (eng, _regs) = engine(dir);
        let job = eng.trigger("src", Some("go"), None).unwrap();
        eng.step().unwrap();
        job
    };
    // A kill while x ran it: inflight, no `done.json`.
    let q = Queue::open(dir, "x").unwrap();
    assert_eq!(q.take().unwrap().unwrap().0, job);
    assert_eq!(q.inflight().unwrap(), std::slice::from_ref(&job));

    let (mut ed, _ed_regs) = editor(dir);
    set_tag(&mut ed, "x", "new");
    drop(ed);

    let (eng, _regs) = engine(dir);
    drain(&eng);
    assert!(q.inflight().unwrap().is_empty());
    assert_eq!(output(dir, "x", &job), "old");
}
