//! An agent on a fake model over the tool rig (AS-11 to AS-16). Include after `tool_rig`
//! with `#[path = "support/agent_rig.rs"] mod agent_rig;`.

#![allow(dead_code)]

use std::sync::Arc;

use ahw_core::ai::models::{ModelDef, ModelKind};
use ahw_core::ai::provider::OpenAi;
use ahw_core::assistant::agent::Agent;
use ahw_core::assistant::session::{SessionEvent, SessionLog};
use ahw_core::assistant::{AssistantSettings, Redactor};
use serde_json::Value;

use super::fake_model::FakeModel;
use super::tool_rig::ToolRig;

pub fn def(url: &str, window: u64) -> ModelDef {
    ModelDef {
        id: "fm".into(),
        name: "Fake".into(),
        kind: ModelKind::OpenAi,
        model_id: "fake".into(),
        endpoint: format!("{url}/v1"),
        key_env: String::new(),
        price_in: 2.0,
        price_out: 8.0,
        context_tokens: window,
        max_parallel: 4,
    }
}

pub struct Chat {
    pub agent: Agent,
    pub log: SessionLog,
}

pub fn chat(r: &ToolRig, fake: &FakeModel, window: u64, settings: AssistantSettings) -> Chat {
    chat_with(r, fake, window, settings, Arc::default())
}

/// The log and the agent both mask with `redactor`.
pub fn chat_with(
    r: &ToolRig,
    fake: &FakeModel,
    window: u64,
    settings: AssistantSettings,
    redactor: Arc<Redactor>,
) -> Chat {
    let d = def(&fake.url, window);
    let provider = Arc::new(OpenAi::from_def(&d, |_| None).unwrap());
    let log = SessionLog::open(r.dir.path().join("assistant/sessions/s1"))
        .unwrap()
        .with_redactor(Arc::clone(&redactor));
    let agent = Agent::new(
        r.ctx.clone(),
        r.dir.path(),
        Arc::clone(&r.tools),
        d,
        provider,
        settings,
        log.clone(),
    )
    .with_redactor(redactor);
    Chat { agent, log }
}

impl Chat {
    /// The `kind` tags in the log, in order.
    pub fn kinds(&self) -> Vec<String> {
        self.log
            .events()
            .unwrap()
            .iter()
            .map(|l| {
                serde_json::to_value(&l.event).unwrap()["kind"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect()
    }

    pub fn events(&self) -> Vec<SessionEvent> {
        self.log
            .events()
            .unwrap()
            .into_iter()
            .map(|l| l.event)
            .collect()
    }
}

/// The request bodies as text, one per call.
pub fn bodies(fake: &FakeModel) -> Vec<String> {
    fake.requests()
        .iter()
        .map(|r| Value::to_string(&r.body))
        .collect()
}
