//! E-14, E-15, E-16 (docs/specs/G5-khung-plugin-tro-ly/g5a-tests.md): every command writes
//! exactly one line to `actions.jsonl` with the right `by`; a key value is never in it; a log
//! that cannot be written does not fail the command and leaves a warning.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ahw_core::actions::{self, ActionLog, Actor, Filter};
use ahw_core::ai::models::{ModelDef, ModelKind, Models};
use ahw_core::command::{
    Command, Editor, add_model_as, delete_key_as, remove_model_and_key_as, reveal_key_as,
    set_key_as, set_retention_as, update_model_as,
};
use ahw_core::context::{Context, Registration};
use ahw_core::model::Position;
use ahw_core::registry;
use ahw_core::secrets::{MemStore, SecretStore, key_name};
use ahw_core::settings::{Settings, SettingsStore, Theme};
use ahw_core::types::PortTypes;
use serde_json::json;

const KEY: &str = "sk-e15-very-secret-value";

struct Rig {
    tmp: tempfile::TempDir,
    ctx: Context,
    ed: Editor,
    _regs: Vec<Registration>,
}

impl Rig {
    fn data(&self) -> PathBuf {
        self.tmp.path().join("data")
    }

    /// The log, oldest first, as (by, command).
    fn lines(&self) -> Vec<(Actor, String)> {
        let mut list = ActionLog::open(&self.data()).read(&Filter::default());
        list.reverse();
        list.into_iter().map(|a| (a.by, a.command)).collect()
    }

    fn commands(&self) -> Vec<String> {
        self.lines().into_iter().map(|(_, c)| c).collect()
    }
}

fn rig() -> Rig {
    let tmp = tempfile::tempdir().unwrap();
    let (data, wf) = (tmp.path().join("data"), tmp.path().join("wf"));
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&wf).unwrap();
    let doc = json!({ "schema_version": 1, "name": "t", "wires": [], "blocks": [
        { "id": "ai-1", "kind": "ai", "config": { "model": "old", "prompt": "p" } },
        { "id": "ai-2", "kind": "ai", "config": { "model": "old", "prompt": "q" } },
        { "id": "m", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
    ] });
    fs::write(wf.join("workflow.json"), doc.to_string()).unwrap();
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(actions::provide(&ctx, ActionLog::open(&data)));
    let ed = Editor::open(&wf, ctx.clone(), PortTypes::default()).unwrap();
    Rig {
        tmp,
        ctx,
        ed,
        _regs: regs,
    }
}

fn model(id: &str) -> ModelDef {
    ModelDef {
        id: id.into(),
        name: format!("Model {id}"),
        kind: ModelKind::OpenAi,
        model_id: "x".into(),
        endpoint: "http://127.0.0.1:1/v1".into(),
        key_env: String::new(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 1000,
        max_parallel: 1,
    }
}

fn at(x: f64) -> Position {
    Position { x, y: 0.0 }
}

fn mv(id: &str, x: f64) -> Command {
    Command::MoveBlock {
        id: id.into(),
        position: at(x),
    }
}

#[test]
fn e14_01_five_kinds_of_command_each_write_one_line_by_user() {
    let mut r = rig();
    let models = Models::open(r.data().join("models.json"));

    r.ed.apply(Command::AddBlock {
        kind: "manual_input".into(),
        position: at(1.0),
    })
    .unwrap();
    assert_eq!(r.commands(), ["add_block"]);
    assert!(r.ed.undo().unwrap());
    assert_eq!(r.commands(), ["add_block", "undo"]);
    r.ed.assign_model("ai-1", "m1").unwrap();
    assert_eq!(r.commands().len(), 3);
    assert_eq!(r.ed.assign_all("m2").unwrap(), 2);
    assert_eq!(r.commands().len(), 4);
    add_model_as(&r.ctx, Actor::User, &models, model("m1")).unwrap();
    assert_eq!(
        r.commands(),
        [
            "add_block",
            "undo",
            "assign_model",
            "assign_all",
            "add_model"
        ]
    );
    assert!(r.lines().iter().all(|(by, _)| *by == Actor::User));

    // The line says what and where, and the revisions around a workflow edit.
    let newest = ActionLog::open(&r.data()).read(&Filter::default());
    assert_eq!(newest[0].target, "model/m1");
    assert!(newest[0].ok);
    let assign_all = &newest[1];
    assert_eq!(assign_all.target, "workflow/wf");
    assert_eq!(
        assign_all.rev_after,
        Some(assign_all.rev_before.unwrap() + 1)
    );
}

#[test]
fn e14_02_redo_and_the_other_model_commands_write_a_line_too() {
    let mut r = rig();
    let models = Models::open(r.data().join("models.json"));
    r.ed.apply(mv("m", 5.0)).unwrap();
    r.ed.undo().unwrap();
    assert!(r.ed.redo().unwrap());
    update_model_as(&r.ctx, Actor::User, &models, model("m1")).unwrap_err();
    add_model_as(&r.ctx, Actor::User, &models, model("m1")).unwrap();
    update_model_as(&r.ctx, Actor::User, &models, model("m1")).unwrap();
    let store = MemStore::default();
    remove_model_and_key_as(&r.ctx, Actor::User, &models, &store, "m1", &[]).unwrap();
    assert_eq!(
        r.commands(),
        [
            "move_block",
            "undo",
            "redo",
            "update_model", // the failed one is a line too, with ok = false
            "add_model",
            "update_model",
            "remove_model"
        ]
    );
    let list = ActionLog::open(&r.data()).read(&Filter::default());
    assert_eq!(list.iter().filter(|a| !a.ok).count(), 1);
    assert!(!list[3].ok, "the first update_model had no model to update");
}

#[test]
fn e14_03_a_nothing_to_do_command_writes_no_line() {
    let mut r = rig();
    assert!(!r.ed.undo().unwrap());
    assert!(!r.ed.redo().unwrap());
    // A workflow with no `ai` block: `assign_all` changes nothing.
    r.ed.apply(Command::RemoveBlock { id: "ai-1".into() })
        .unwrap();
    r.ed.apply(Command::RemoveBlock { id: "ai-2".into() })
        .unwrap();
    assert_eq!(r.ed.assign_all("m").unwrap(), 0);
    assert_eq!(r.commands(), ["remove_block", "remove_block"]);
}

#[test]
fn e14_04_one_drag_is_one_line() {
    let mut r = rig();
    for x in [1.0, 2.0, 3.0, 4.0] {
        r.ed.apply_drag(mv("m", x), 7).unwrap();
    }
    assert_eq!(r.commands(), ["move_block"], "four moves of drag 7");
    r.ed.apply_drag(mv("m", 9.0), 8).unwrap();
    r.ed.apply_drag(mv("m", 10.0), 8).unwrap();
    assert_eq!(
        r.commands(),
        ["move_block", "move_block"],
        "drag 8 is the next"
    );
    // The same number after another command is a new drag, not the old one.
    r.ed.apply(mv("m", 0.0)).unwrap();
    r.ed.apply_drag(mv("m", 11.0), 8).unwrap();
    assert_eq!(r.commands().len(), 4);
}

#[test]
fn e14_05_as_actor_writes_assistant_and_hands_back_to_the_user() {
    let mut r = rig();
    r.ed.as_actor(Actor::Assistant).apply(mv("m", 1.0)).unwrap();
    {
        let mut assistant = r.ed.as_actor(Actor::Assistant);
        assistant.assign_model("ai-1", "m1").unwrap();
        assistant.undo().unwrap();
    }
    r.ed.apply(mv("m", 2.0)).unwrap();
    let by: Vec<Actor> = r.lines().into_iter().map(|(by, _)| by).collect();
    assert_eq!(
        by,
        [
            Actor::Assistant,
            Actor::Assistant,
            Actor::Assistant,
            Actor::User
        ]
    );
    // One history for both: the user can undo what the assistant did.
    assert!(r.ed.undo().unwrap());
    assert!(r.ed.undo().unwrap());
}

#[test]
fn e15_01_key_commands_write_one_line_each_and_never_the_key() {
    let r = rig();
    let store = MemStore::default();
    set_key_as(&r.ctx, Actor::User, &store, "m1", KEY).unwrap();
    let shown = reveal_key_as(&r.ctx, Actor::User, &store, "m1")
        .unwrap()
        .unwrap();
    assert_eq!(shown.expose(), KEY);
    assert!(delete_key_as(&r.ctx, Actor::User, &store, "m1").unwrap());
    assert_eq!(r.commands(), ["set_key", "reveal_key", "delete_key"]);

    // A key that was refused (empty) is a failed line, still without any value.
    set_key_as(&r.ctx, Actor::User, &store, "m1", "  ").unwrap_err();
    // Nothing saved, nothing shown, so no line.
    assert!(
        reveal_key_as(&r.ctx, Actor::User, &store, "m1")
            .unwrap()
            .is_none()
    );
    assert_eq!(r.commands().len(), 4);

    let log = fs::read_to_string(r.data().join("actions.jsonl")).unwrap();
    assert!(!log.contains(KEY), "the key is not in the log");
    assert_eq!(store.get(&key_name("m1")).unwrap(), None);
}

#[test]
fn e15_02_display_habits_write_no_line() {
    let r = rig();
    let (store, err) = SettingsStore::open(r.data().join("settings.json"));
    assert!(err.is_none());
    let mut s = Settings::default();
    (s.theme, s.accent, s.grid) = (Theme::Light, "green".into(), false);
    (s.utc_offset_min, s.inspector_width) = (Some(540), 400);
    store.save(s).unwrap();
    assert!(r.commands().is_empty());
    // Retention changes data kept, so it is a line.
    set_retention_as(&r.ctx, Actor::User, &store, Some(30)).unwrap();
    assert_eq!(r.commands(), ["set_retention"]);
    set_retention_as(&r.ctx, Actor::User, &store, Some(5)).unwrap_err();
    assert_eq!(r.commands().len(), 2);
}

/// `actions.jsonl` is a folder: nothing can be appended to it.
fn break_log(data: &Path) {
    fs::create_dir(data.join("actions.jsonl")).unwrap();
}

#[test]
fn e16_01_a_log_that_cannot_be_written_does_not_fail_the_command() {
    let mut r = rig();
    break_log(&r.data());
    let log = actions::log(&r.ctx).unwrap();
    assert!(log.take_warnings().is_empty());

    r.ed.apply(mv("m", 3.0)).unwrap();
    assert_eq!(r.ed.assign_all("m9").unwrap(), 2);
    // The edits are on disk, as the command made them.
    let doc: serde_json::Value =
        serde_json::from_slice(&fs::read(r.tmp.path().join("wf/workflow.json")).unwrap()).unwrap();
    assert_eq!(doc["blocks"][0]["config"]["model"], "m9");
    assert_eq!(doc["blocks"][2]["position"]["x"], 3.0);

    // The loss is not silent: one warning per line that was lost.
    let warnings = log.take_warnings();
    assert_eq!(warnings.len(), 2);
    assert!(warnings[0].contains("nhật ký thao tác"));
    assert!(log.take_warnings().is_empty(), "taken once");
}

#[test]
fn e16_02_a_key_command_survives_a_broken_log_too() {
    let r = rig();
    break_log(&r.data());
    let store: Arc<dyn SecretStore> = Arc::new(MemStore::default());
    set_key_as(&r.ctx, Actor::Assistant, store.as_ref(), "m1", KEY).unwrap();
    assert_eq!(store.get(&key_name("m1")).unwrap().as_deref(), Some(KEY));
    let warnings = actions::log(&r.ctx).unwrap().take_warnings();
    assert_eq!(warnings.len(), 1);
    assert!(!warnings[0].contains(KEY));
}

#[test]
fn e16_03_without_a_log_nothing_is_written_and_nothing_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let wf = tmp.path().join("wf");
    fs::create_dir_all(&wf).unwrap();
    let doc = json!({ "schema_version": 1, "blocks": [{ "id": "m", "kind": "manual_input" }], "wires": [] });
    fs::write(wf.join("workflow.json"), doc.to_string()).unwrap();
    let mut ed = Editor::open(&wf, Context::new(), PortTypes::default()).unwrap();
    ed.apply(mv("m", 1.0)).unwrap();
    assert!(!tmp.path().join("actions.jsonl").exists());
}
