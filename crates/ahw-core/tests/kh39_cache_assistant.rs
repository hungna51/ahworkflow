//! KH-39 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B2; N10): the floating assistant asks for no
//! cache and costs what it did, even when the model reports cache numbers.

use std::sync::atomic::AtomicBool;

use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::session::SessionEvent as E;
use serde_json::json;

#[path = "support/agent_rig.rs"]
mod agent_rig;
#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/tool_rig.rs"]
mod tool_rig;
use agent_rig::{bodies, chat};
use fake_model::FakeModel;
use tool_rig::rig;

static NO: AtomicBool = AtomicBool::new(false);

#[test]
fn kh39_the_assistant_is_as_before() {
    let r = rig();
    let fake = FakeModel::from_value(json!({"steps": [
        {"text": "chào", "tokens_in": 1000, "tokens_out": 500, "cache_read": 400}]}));
    let c = chat(&r, &fake, 100_000, AssistantSettings::default());
    c.agent.run_turn("xin chào", None, &NO).unwrap();
    assert_eq!(c.kinds(), ["user", "assistant"]);
    assert!(bodies(&fake).iter().all(|b| !b.contains("cache_control")));
    let E::Assistant { cost, .. } = &c.events()[1] else {
        panic!()
    };
    assert!((cost - 0.006).abs() < 1e-9, "{cost}");
}
