//! The floating assistant's base (G5d1 D1): its settings, the key redactor and the chat
//! log. The agent loop and the tools come in later cards. See
//! `docs/specs/G5-khung-plugin-tro-ly/g5d1-plan.md`.

pub mod agent;
pub mod app;
pub mod ask;
pub(crate) mod auto;
pub mod compact;
pub mod confirm;
pub mod draft;
pub mod engines;
pub mod hub;
pub mod inbox;
pub mod merge;
pub mod muc_tieu;
pub mod picture;
pub mod pool;
pub mod prompt;
mod redact;
pub mod rest;
pub mod rules;
pub mod schedule;
pub mod search;
pub mod session;
mod settings;
mod textcall;
pub mod tools;

pub use redact::Redactor;
pub use settings::{
    ALWAYS_ASK, AssistantSettings, Level, MAX_LEARN, MAX_STEPS, MAX_WARM_CHATS, MAX_WARM_HOURS,
    PANEL_MIN_WIDTH, SettingsError,
};
