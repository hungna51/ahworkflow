//! G5d1 D3: Stop (AS-15).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::agent::AgentError;
use serde_json::json;

#[path = "support/agent_rig.rs"]
mod agent_rig;
#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/tool_rig.rs"]
mod tool_rig;
use agent_rig::chat;
use fake_model::FakeModel;
use tool_rig::rig;

#[test]
fn as15_stop_ends_a_slow_turn_within_two_seconds_and_the_chat_goes_on() {
    let r = rig();
    let fake = FakeModel::from_value(
        json!({"steps": [{"text": "muộn", "delay_ms": 5000}, {"text": "ok"}]}),
    );
    let c = Arc::new(chat(&r, &fake, 100_000, AssistantSettings::default()));
    let cancel = Arc::new(AtomicBool::new(false));
    let (c2, flag) = (Arc::clone(&c), Arc::clone(&cancel));
    let started = Instant::now();
    let worker = std::thread::spawn(move || c2.agent.run_turn("chậm", None, &flag));
    std::thread::sleep(Duration::from_millis(300));
    cancel.store(true, Ordering::SeqCst);
    let err = worker.join().unwrap().unwrap_err();
    assert!(matches!(err, AgentError::Cancelled));
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(
        c.kinds(),
        ["user", "cancelled"],
        "a cancel event and no error"
    );

    let fresh = AtomicBool::new(false);
    assert_eq!(c.agent.run_turn("lại", None, &fresh).unwrap().text, "ok");
}
