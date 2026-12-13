//! E-09 (docs/specs/G5-khung-plugin-tro-ly/g5a-tests.md): an `ai` block whose model's key
//! is only in the key store (no variable set) sends it in the right header and finishes.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/key_rig.rs"]
mod key_rig;

use ahw_core::ai::models::ModelKind;
use fake_model::FakeModel;
use key_rig::{key_rig, model};
use serde_json::json;

const KEY: &str = "sk-e09-stored-only";

#[test]
fn e09_01_openai_sends_the_stored_key_as_a_bearer_token() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "text": "xong" }] }));
    let rig = key_rig(model(ModelKind::OpenAi, &format!("{}/v1", fake.url)), KEY);
    rig.run().unwrap();
    let reqs = fake.requests();
    assert_eq!(reqs.len(), 1);
    assert_eq!(
        reqs[0].header("authorization"),
        Some(format!("Bearer {KEY}").as_str())
    );
}

#[test]
fn e09_02_anthropic_sends_the_stored_key_as_x_api_key() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "text": "xong" }] }));
    let rig = key_rig(model(ModelKind::Anthropic, &fake.url), KEY);
    rig.run().unwrap();
    let reqs = fake.requests();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].header("x-api-key"), Some(KEY));
}
