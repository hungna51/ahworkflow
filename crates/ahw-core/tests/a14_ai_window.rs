//! A-14 (docs/specs/G4-phong-ai-model/tests.md): when the input tokens a call reported are
//! over 95% of the model's `context_tokens`, the next call is not made: "vượt cửa sổ ngữ cảnh".

#[path = "support/ai_rig.rs"]
mod ai_rig;
#[path = "support/fake_model.rs"]
mod fake_model;

use ai_rig::{model, rig};
use fake_model::FakeModel;
use serde_json::json;

fn script(tokens_in: u64) -> serde_json::Value {
    json!({ "steps": [
        { "tool": { "name": "peek", "input": {} }, "tokens_in": tokens_in, "tokens_out": 1 },
        { "text": "xong", "tokens_in": 5, "tokens_out": 1 }
    ] })
}

#[test]
fn a14_01_over_95_percent_stops_before_the_next_call() {
    let fake = FakeModel::from_value(script(951));
    let r = rig(
        model(&format!("{}/v1", fake.url), 1000),
        json!({ "tools": ["peek"] }),
    );
    let job = r.start();

    let err = r.engine.step().unwrap_err().to_string();
    assert!(err.contains("vượt cửa sổ ngữ cảnh"), "{err}");
    assert_eq!(fake.requests().len(), 1, "no second call");
    // The first call is not checked (nothing was reported yet) and is logged.
    assert!(r.kinds(&job).contains(&"ai_call".to_owned()));
    assert!(!r.kinds(&job).contains(&"ai_final".to_owned()));
}

#[test]
fn a14_02_exactly_95_percent_goes_on() {
    let fake = FakeModel::from_value(script(950));
    let r = rig(
        model(&format!("{}/v1", fake.url), 1000),
        json!({ "tools": ["peek"] }),
    );
    let job = r.start();

    r.engine.step().unwrap();
    assert_eq!(fake.requests().len(), 2);
    assert_eq!(r.out(&job), json!("xong"));
}
