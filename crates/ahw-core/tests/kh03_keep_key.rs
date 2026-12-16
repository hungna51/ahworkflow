//! KH-03, KH-04 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1): the key of a conversation
//! (items 2, 3) and the hours to keep it (item 4).

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::fs;

use ahw_core::ai::models::ModelKind;
use ahw_core::command::{Command, Editor};
use ahw_core::context::Context;
use ahw_core::model::Position;
use ahw_core::registry;
use ahw_core::types::PortTypes;
use keep_rig::Kr;
use serde_json::json;

fn rig() -> Kr {
    Kr::new(
        ModelKind::Anthropic,
        json!({ "steps": [{ "text": "xong", "tokens_in": 5, "tokens_out": 2 }] }),
        &[("ai1", json!({ "tools": null }))],
    )
}

#[test]
fn kh03_a_bad_key_runs_the_job_without_keeping() {
    let long = "đ".repeat(201);
    for text in ["", long.as_str()] {
        let kr = rig();
        let job = kr.go(text);
        assert!(kr.out("ai1", &job).is_string(), "the job finished");
        assert!(!kr.wf().join("state/conversations").exists(), "{text:?}");
        assert_eq!(kr.keep_event(&job), ("off".into(), "bad_key".into()));
    }
}

#[test]
fn kh03_a_key_of_200_characters_is_kept_whole() {
    let key = "đ".repeat(200);
    let kr = rig();
    let job = kr.go(&key);
    let conv = kr.conv("ai1", &key).expect("a conversation file");
    assert_eq!(conv["key"], json!(key));
    assert_eq!(kr.keep_event(&job).0, "fresh");
}

#[test]
fn kh04_keep_hours_is_a_whole_number_from_1_to_72() {
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_ai(&ctx).unwrap());
    let dir = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1, "name": "t", "blocks": [], "wires": [] });
    fs::write(dir.path().join("workflow.json"), wf.to_string()).unwrap();
    let mut ed = Editor::open(dir.path(), ctx, PortTypes::default()).unwrap();
    ed.apply(Command::AddBlock {
        kind: "ai".into(),
        position: Position { x: 0.0, y: 0.0 },
    })
    .unwrap();
    let id = ed.workflow().blocks[0].id.clone();
    let set = |ed: &mut Editor, v: serde_json::Value| {
        let config = json!({ "model": "m1", "prompt": "p", "keep_hours": v });
        ed.apply(Command::SetBlockConfig {
            id: id.clone(),
            config,
        })
    };
    for good in [1, 72] {
        set(&mut ed, json!(good)).unwrap();
    }
    let before = ed.workflow().blocks[0].config.clone();
    assert_eq!(before["keep_hours"], json!(72));
    for bad in [json!(0), json!(73), json!(1.5), json!(-1), json!("8")] {
        let err = set(&mut ed, bad.clone()).expect_err(&bad.to_string());
        assert!(err.to_string().contains("keep_hours"), "{bad}: {err}");
        assert_eq!(ed.workflow().blocks[0].config, before, "{bad}");
    }
}

#[test]
fn kh03_a_key_that_cannot_be_made_is_a_bad_key() {
    let kr = Kr::new(
        ModelKind::Anthropic,
        json!({ "steps": [{ "text": "xong", "tokens_in": 5, "tokens_out": 2 }] }),
        &[(
            "ai1",
            json!({ "tools": null, "keep_key": "{{in.khong_co}}" }),
        )],
    );
    let job = kr.go("D-1");
    assert!(kr.out("ai1", &job).is_string(), "the job finished");
    assert_eq!(kr.keep_event(&job), ("off".into(), "bad_key".into()));
}
