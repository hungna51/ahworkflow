//! KH-29, KH-30, KH-31 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B2; items 25, 26, N1): the
//! four numbers of every call, and no `ai_cache` where nothing asks for one.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use ahw_core::ai::models::ModelKind;
use keep_rig::Kr;
use serde_json::{Value, json};

fn rig(kind: ModelKind, step: Value, over: Value) -> Kr {
    let mut cfg = json!({ "tools": null });
    cfg.as_object_mut()
        .unwrap()
        .extend(over.as_object().unwrap().clone());
    Kr::new(kind, json!({ "steps": [step] }), &[("ai1", cfg)])
}

fn numbers(e: &Value) -> [u64; 5] {
    [
        "input",
        "cache_write",
        "cache_write_1h",
        "cache_read",
        "output",
    ]
    .map(|k| e[k].as_u64().unwrap())
}

#[test]
fn kh29_a_short_prompt_with_no_cache_is_no_error() {
    let kr = rig(
        ModelKind::Anthropic,
        json!({ "text": "xong", "tokens_in": 10, "tokens_out": 2 }),
        json!({}),
    );
    let job = kr.go("D-1");
    let kinds = kr.kinds(&job);
    assert!(!kinds.contains(&"block_paused".to_owned()));
    assert_eq!(numbers(&kr.of_kind(&job, "ai_cache")[0]), [10, 0, 0, 0, 2]);
}

#[test]
fn kh30_four_numbers_for_each_kind() {
    let a = json!({ "text": "x", "tokens_in": 100, "tokens_out": 40,
                    "cache_write": 2000, "cache_write_1h": 2000, "cache_read": 500 });
    let kr = rig(ModelKind::Anthropic, a, json!({}));
    let job = kr.go("D-1");
    let kinds = kr.kinds(&job);
    let at = kinds.iter().position(|k| k == "ai_call").unwrap();
    assert_eq!(kinds[at + 1], "ai_cache");
    assert_eq!(kr.of_kind(&job, "ai_call")[0]["tokens_in"], 2600);
    assert_eq!(
        numbers(&kr.of_kind(&job, "ai_cache")[0]),
        [100, 2000, 2000, 500, 40]
    );

    let o = json!({ "text": "x", "tokens_in": 2000, "tokens_out": 30, "cache_read": 1500, "cache_write": 300 });
    let kr = rig(ModelKind::OpenAi, o, json!({}));
    let job = kr.go("D-1");
    assert_eq!(
        numbers(&kr.of_kind(&job, "ai_cache")[0]),
        [200, 300, 0, 1500, 30]
    );

    let plain = json!({ "text": "x", "tokens_in": 2000, "tokens_out": 30 });
    let kr = rig(ModelKind::OpenAi, plain, json!({}));
    let job = kr.go("D-1");
    assert_eq!(
        numbers(&kr.of_kind(&job, "ai_cache")[0]),
        [2000, 0, 0, 0, 30]
    );
}

#[test]
fn kh31_no_keep_and_no_cache_numbers_means_no_event() {
    let off = json!({ "keep": null, "keep_key": null });
    let step = json!({ "text": "x", "tokens_in": 10, "tokens_out": 2 });
    let kr = rig(ModelKind::Anthropic, step, off.clone());
    let job = kr.go("D-1");
    assert!(!kr.kinds(&job).contains(&"ai_cache".to_owned()));

    let step = json!({ "text": "x", "tokens_in": 10, "tokens_out": 2, "cache_read": 500 });
    let kr = rig(ModelKind::Anthropic, step, off);
    let job = kr.go("D-1");
    assert_eq!(numbers(&kr.of_kind(&job, "ai_cache")[0])[3], 500);
}
