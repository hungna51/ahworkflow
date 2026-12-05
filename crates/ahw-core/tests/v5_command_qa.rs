//! V5 QA gaps: edge cases around the edit commands not pinned by `v5_command.rs`.

use std::fs;

use ahw_core::command::{Command as C, CommandError as E, Editor};
use ahw_core::context::Context;
use ahw_core::model::{ModelError, Position, Workflow};
use ahw_core::registry::register_builtins;
use ahw_core::store::EngineLock;
use ahw_core::types::PortTypes;

fn editor(dir: &std::path::Path, ctx: Context) -> Editor {
    Editor::open(dir, ctx, PortTypes::default()).unwrap()
}

fn setup() -> (tempfile::TempDir, Context) {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(
        tmp.path().join("workflow.json"),
        r#"{"schema_version":1,"blocks":[]}"#,
    )
    .unwrap();
    (tmp, Context::new())
}

fn add(ed: &mut Editor, kind: &str) -> String {
    let position = Position::default();
    ed.apply(C::AddBlock {
        kind: kind.into(),
        position,
    })
    .unwrap();
    ed.workflow().blocks.last().unwrap().id.clone()
}

fn connect(ed: &mut Editor, from: &str, to: &str) -> Result<(), E> {
    ed.apply(C::Connect {
        from: format!("{from}.out"),
        to: format!("{to}.in"),
    })
    .map(drop)
}

#[test]
fn qa_v5_03_longer_cycle_names_every_block_and_self_loop_is_rejected() {
    let (tmp, ctx) = setup();
    let _regs = register_builtins(&ctx).unwrap();
    let mut ed = editor(tmp.path(), ctx);
    let (a, b, c) = (
        add(&mut ed, "process"),
        add(&mut ed, "process"),
        add(&mut ed, "process"),
    );
    connect(&mut ed, &a, &b).unwrap();
    connect(&mut ed, &b, &c).unwrap();
    let before = fs::read(tmp.path().join("workflow.json")).unwrap();

    let err = connect(&mut ed, &c, &a).unwrap_err();
    assert!(matches!(err, E::Model(ModelError::Cycle(_))), "{err:?}");
    for id in [&a, &b, &c] {
        assert!(err.to_string().contains(id.as_str()), "{err}");
    }
    let err = connect(&mut ed, &a, &a).unwrap_err();
    assert!(matches!(err, E::Model(ModelError::Cycle(_))), "{err:?}");
    assert_eq!(fs::read(tmp.path().join("workflow.json")).unwrap(), before);
    assert_eq!(ed.workflow().wires.len(), 2);
}

#[test]
fn qa_v5_01_revision_survives_reopen_and_lock_is_released_after_each_edit() {
    let (tmp, ctx) = setup();
    let _regs = register_builtins(&ctx).unwrap();
    let mut ed = editor(tmp.path(), ctx.clone());
    let a = add(&mut ed, "process");
    // The editor does not keep the engine lock between edits: an engine can start.
    drop(EngineLock::acquire(tmp.path()).unwrap());
    ed.apply(C::MoveBlock {
        id: a.clone(),
        position: Position { x: 5.0, y: 6.0 },
    })
    .unwrap();
    drop(ed);

    let mut ed = editor(tmp.path(), ctx);
    assert_eq!(ed.workflow().revision, 2);
    let change = ed
        .apply(C::RenameBlock {
            id: a,
            title: "t".into(),
        })
        .unwrap();
    assert_eq!(change.revision, 3);
    assert_eq!(Workflow::load(tmp.path()).unwrap().revision, 3);
    // No temp file is left next to workflow.json.
    assert!(!tmp.path().join("workflow.json.tmp").exists());
}

#[test]
fn qa_v5_05_kind_unknown_once_its_registration_is_dropped() {
    let (tmp, ctx) = setup();
    let regs = register_builtins(&ctx).unwrap();
    let mut ed = editor(tmp.path(), ctx);
    add(&mut ed, "process");
    drop(regs);
    let err = ed
        .apply(C::AddBlock {
            kind: "process".into(),
            position: Position::default(),
        })
        .unwrap_err();
    assert!(matches!(err, E::UnknownKind(k) if k == "process"));
    assert_eq!(ed.workflow().revision, 1);
}

#[test]
fn qa_v5_06_choice_outside_its_options_is_rejected_naming_the_key() {
    let (tmp, ctx) = setup();
    let _regs = register_builtins(&ctx).unwrap();
    let mut ed = editor(tmp.path(), ctx);
    let id = add(&mut ed, "merge");
    let before = fs::read(tmp.path().join("workflow.json")).unwrap();
    let err = ed
        .apply(C::SetBlockConfig {
            id,
            config: serde_json::json!({ "mode": "bogus" }),
        })
        .unwrap_err();
    assert!(
        matches!(err, E::Config(_)) && err.to_string().contains("mode"),
        "{err}"
    );
    assert_eq!(fs::read(tmp.path().join("workflow.json")).unwrap(), before);
    assert_eq!(ed.workflow().revision, 1);
}

#[test]
fn qa_v5_06_valid_choice_with_other_keys_unset_is_accepted_and_written() {
    let (tmp, ctx) = setup();
    let _regs = register_builtins(&ctx).unwrap();
    let mut ed = editor(tmp.path(), ctx);
    let id = add(&mut ed, "merge");
    let change = ed
        .apply(C::SetBlockConfig {
            id: id.clone(),
            config: serde_json::json!({ "mode": "gather" }),
        })
        .unwrap();
    assert_eq!(change.revision, 2);
    let saved = Workflow::load(tmp.path()).unwrap();
    let block = saved.blocks.iter().find(|b| b.id == id).unwrap();
    assert_eq!(block.config["mode"], "gather");
}
