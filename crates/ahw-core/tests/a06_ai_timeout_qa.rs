//! QA gap test for T10 (A-06 family, docs/specs/G4-phong-ai-model/tests.md): `timeout_s` bounds
//! the whole block, not one call. A slow model ends the block with an error well before the
//! model would have answered, and no `ai_final` is written.

#[path = "support/ai_rig.rs"]
mod ai_rig;
#[path = "support/fake_model.rs"]
mod fake_model;

use std::time::{Duration, Instant};

use ai_rig::{model, rig};
use fake_model::FakeModel;
use serde_json::json;

#[test]
fn a06_qa_01_timeout_s_ends_a_slow_model_call_as_an_error() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "delay_ms": 6000, "text": "muộn" }] }));
    let r = rig(
        model(&format!("{}/v1", fake.url), 100_000),
        json!({ "timeout_s": 1 }),
    );
    let job = r.start();

    let at = Instant::now();
    let err = r.engine.step().unwrap_err().to_string();
    assert!(at.elapsed() < Duration::from_secs(4), "{:?}", at.elapsed());
    assert!(!err.is_empty());
    let kinds = r.kinds(&job);
    assert!(!kinds.contains(&"ai_final".to_owned()), "{kinds:?}");
}

#[test]
fn a06_qa_02_timeout_s_counts_the_whole_loop_not_each_call() {
    // Two calls of 700 ms each: every call is under 1 s, the loop is over it.
    let fake = FakeModel::from_value(json!({ "steps": [
        { "delay_ms": 700, "tool": { "name": "peek", "input": {} }, "tokens_in": 5, "tokens_out": 1 },
        { "delay_ms": 700, "tool": { "name": "peek", "input": {} }, "tokens_in": 5, "tokens_out": 1 },
        { "text": "xong", "tokens_in": 5, "tokens_out": 1 }
    ] }));
    let r = rig(
        model(&format!("{}/v1", fake.url), 100_000),
        json!({ "timeout_s": 1, "tools": ["peek"] }),
    );
    let job = r.start();

    let err = r.engine.step().unwrap_err().to_string();
    assert!(!err.is_empty());
    assert!(!r.kinds(&job).contains(&"ai_final".to_owned()));
}
