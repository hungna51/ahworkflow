//! Issue #155: a block just added, not configured yet, keeps the workflow
//! openable; running it names the block and the missing key.

use std::fs;

use ahw_core::catalog;
use ahw_core::command::{Command as C, Editor};
use ahw_core::context::Context;
use ahw_core::engine::{BlockState, Engine};
use ahw_core::model::Position;
use ahw_core::registry::{self, register_builtins};
use ahw_core::types::PortTypes;

fn workflow_with(kind: &str) -> (tempfile::TempDir, String) {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(
        tmp.path().join("workflow.json"),
        r#"{"schema_version":1,"blocks":[]}"#,
    )
    .unwrap();
    let ctx = Context::new();
    let _regs = register_builtins(&ctx).unwrap();
    let mut ed = Editor::open(tmp.path(), ctx, PortTypes::default()).unwrap();
    let position = Position::default();
    ed.apply(C::AddBlock {
        kind: kind.to_owned(),
        position,
    })
    .unwrap();
    let id = ed.workflow().blocks.last().unwrap().id.clone();
    (tmp, id)
}

#[test]
fn every_builtin_kind_added_with_defaults_reopens_and_toggles() {
    let ctx = Context::new();
    let _regs = register_builtins(&ctx).unwrap();
    let kinds = registry::kinds(&ctx);
    assert!(kinds.len() >= 7, "{kinds:?}");
    for kind in kinds {
        let (tmp, id) = workflow_with(&kind);
        catalog::open(tmp.path()).unwrap_or_else(|e| panic!("{kind}: {e}"));
        let engine = Engine::open(tmp.path()).unwrap_or_else(|e| panic!("{kind}: {e}"));
        engine.pause(&id).unwrap_or_else(|e| panic!("{kind}: {e}"));
        engine.resume(&id).unwrap_or_else(|e| panic!("{kind}: {e}"));
        // Opened again after the toggle, as after closing the app.
        Engine::open(tmp.path()).unwrap_or_else(|e| panic!("{kind}: {e}"));
    }
}

#[test]
fn running_unconfigured_block_names_block_and_key_and_keeps_file() {
    for (kind, key) in [
        ("if", "expr"),
        ("write_files", "dir"),
        ("process", "command"),
    ] {
        let (tmp, id) = workflow_with(kind);
        let file = tmp.path().join("workflow.json");
        let before = fs::read(&file).unwrap();
        let engine = Engine::open(tmp.path()).unwrap();
        engine.trigger(&id, Some("x"), None).unwrap();
        let err = engine.step().expect_err(kind).to_string();
        assert!(err.contains(&format!("`{id}`")), "{kind}: {err}");
        assert!(
            err.contains(&format!("`{key}` is required")),
            "{kind}: {err}"
        );
        assert!(
            matches!(
                engine.block_state(&id).unwrap(),
                BlockState::PausedError { .. }
            ),
            "{kind}"
        );
        assert_eq!(fs::read(&file).unwrap(), before, "{kind}: file changed");
        Engine::open(tmp.path()).unwrap();
    }
}

#[test]
fn if_with_cleared_expr_still_opens() {
    let (tmp, id) = workflow_with("if");
    let ctx = Context::new();
    let _regs = register_builtins(&ctx).unwrap();
    let mut ed = Editor::open(tmp.path(), ctx, PortTypes::default()).unwrap();
    ed.apply(C::SetBlockConfig {
        id,
        config: serde_json::json!({ "expr": "" }),
    })
    .unwrap();
    catalog::open(tmp.path()).unwrap();
}
