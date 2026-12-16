//! KH-13 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1; items 13, 56): a changed model or set
//! of tools starts the next job fresh; nothing else does.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::collections::BTreeMap;

use ahw_core::ai::models::{ModelKind, ModelOptions, Models, RetryPolicy};
use ahw_core::command::add_model;
use keep_rig::{Kr, model_def, texts};
use serde_json::json;

fn rig() -> Kr {
    let kr = Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [{ "text": "xong", "tokens_in": 5, "tokens_out": 2 }] }),
        &[("ai1", json!({}))],
    );
    let mut m2 = model_def(ModelKind::OpenAi, &kr.fake.url, 100_000);
    m2.id = "m2".into();
    add_model(&Models::open(kr.data().join("models.json")), m2).unwrap();
    kr
}

#[test]
fn kh13_a_new_model_starts_fresh_and_replaces_the_old_conversation() {
    let mut kr = rig();
    kr.go("D-1");
    kr.set_config("ai1", &json!({ "model": "m2" }));
    let j2 = kr.go("D-1");
    assert_eq!(kr.keep_event(&j2), ("fresh".into(), "model_changed".into()));
    let conv = kr.conv("ai1", "D-1").unwrap();
    assert_eq!(conv["model"], "m2");
    assert_eq!(conv["turns"].as_array().unwrap().len(), 2, "only J2's turn");
}

#[test]
fn kh13_a_new_set_of_tools_starts_fresh() {
    let mut kr = rig();
    kr.go("D-1");
    kr.set_config("ai1", &json!({ "tools": ["read", "write"] }));
    let j2 = kr.go("D-1");
    assert_eq!(kr.keep_event(&j2), ("fresh".into(), "tools_changed".into()));
    assert_eq!(
        kr.conv("ai1", "D-1").unwrap()["turns"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn kh13_other_changes_keep_the_conversation() {
    let mut kr = rig();
    kr.set_config("ai1", &json!({ "tools": ["read", "write"] }));
    kr.go("D-1");
    let changes = [
        json!({ "prompt": "câu khác: {{in.ma}}" }),
        json!({ "skills": [] }),
        json!({ "max_steps": 5 }),
        json!({ "timeout_s": 300 }),
        json!({ "retry": 2 }),
        // The same set of tools in another order.
        json!({ "tools": ["write", "read"] }),
    ];
    for (i, change) in changes.iter().enumerate() {
        kr.set_config("ai1", change);
        let job = kr.go("D-1");
        assert_eq!(kr.keep_event(&job).0, "resume", "{change}");
        let turns = kr.conv("ai1", "D-1").unwrap()["turns"]
            .as_array()
            .unwrap()
            .len();
        assert_eq!(turns, (i + 2) * 2, "{change}");
    }
}

#[test]
fn kh13_model_options_do_not_start_a_new_conversation() {
    let kr = rig();
    kr.go("D-1");
    let models = Models::open(kr.data().join("models.json"));
    let mut options = ModelOptions {
        max_output_tokens: Some(1000),
        reasoning_enabled: true,
        retry_policy: RetryPolicy::AllErrors,
        ..ModelOptions::default()
    };
    options.reasoning_levels[0].api_value = "minimal".into();
    models
        .save_options(&BTreeMap::from([("m1".to_owned(), options)]))
        .unwrap();
    let job = kr.go("D-1");
    assert_eq!(kr.keep_event(&job).0, "resume");
    let body = kr.bodies().pop().unwrap();
    assert_eq!(body["max_tokens"], 1000);
    assert_eq!(texts(&body).len(), 3, "J1's turn and J2's prompt");
}
