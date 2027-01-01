//! AHWorkflow engine. Knows only generic concepts (workflow, block, wire,
//! port, job, queue, workspace); anything domain-specific is a plugin.
//! See `docs/decisions.md`.

pub mod actions;
pub mod ai;
pub mod assistant;
pub mod bai_hoc;
pub mod calendar;
pub mod catalog;
pub mod change;
pub mod claude;
pub mod command;
pub mod cong_ty;
pub mod context;
pub mod donai;
pub mod engine;
pub mod events;
pub mod files;
pub mod format;
mod guard;
pub mod history;
pub mod host;
mod listen;
pub mod model;
pub mod order_chat;
pub mod order_copy;
pub mod order_sync;
pub mod order_window;
pub mod phone;
pub mod plugin;
pub mod plugin_auto;
pub mod plugin_bang;
pub mod plugin_kho;
pub mod plugin_kho_bc;
pub mod plugin_kho_dl;
pub mod plugin_kho_du;
pub mod plugin_kho_kiem;
pub mod plugin_kho_loi;
pub mod plugin_kho_mt;
pub mod plugin_kho_skill;
pub mod plugin_limits;
pub mod plugin_mau;
pub mod plugin_settings;
pub mod plugin_tab;
pub mod plugin_tim;
pub mod plugins;
pub mod quy_trinh;
pub mod registry;
pub mod report;
pub mod retention;
pub mod secrets;
pub mod settings;
pub mod snapshot;
pub mod store;
pub mod types;
pub mod update;

/// Version of the on-disk `workflow.json` format.
pub const WORKFLOW_SCHEMA_VERSION: u32 = 1;

#[cfg(test)]
mod tests {
    #[test]
    fn schema_version_starts_at_one() {
        assert_eq!(super::WORKFLOW_SCHEMA_VERSION, 1);
    }
}
