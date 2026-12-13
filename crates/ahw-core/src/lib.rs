//! AHWorkflow engine. Knows only generic concepts (workflow, block, wire,
//! port, job, queue, workspace); anything domain-specific is a plugin.
//! See `docs/decisions.md`.

// shortcut: declared inline because `ai/mod.rs` (the agent loop) is written elsewhere;
// when it lands, delete this block and put `pub mod models;` in that file.
pub mod ai {
    pub mod limits;
    pub mod models;
    pub mod provider;
    pub mod skill;
    pub mod tool;
}
pub mod catalog;
pub mod change;
pub mod command;
pub mod context;
pub mod engine;
pub mod events;
mod guard;
pub mod history;
pub mod host;
pub mod model;
pub mod plugin;
pub mod registry;
pub mod report;
pub mod settings;
pub mod snapshot;
pub mod store;
pub mod types;

/// Version of the on-disk `workflow.json` format.
pub const WORKFLOW_SCHEMA_VERSION: u32 = 1;

#[cfg(test)]
mod tests {
    #[test]
    fn schema_version_starts_at_one() {
        assert_eq!(super::WORKFLOW_SCHEMA_VERSION, 1);
    }
}
