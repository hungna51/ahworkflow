//! Every integration test of the crate, linked once. A new `tests/<name>.rs` needs its `mod` line here.

#[path = "support/agent_rig.rs"]
mod agent_rig;
#[path = "support/ai_rig.rs"]
mod ai_rig;
#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;
#[path = "support/key_rig.rs"]
mod key_rig;
#[path = "support/plugin_rig.rs"]
mod plugin_rig;
#[path = "support/retention.rs"]
mod retention;
#[path = "support/rw_rig.rs"]
mod rw_rig;
#[path = "support/tool_rig.rs"]
mod tool_rig;
#[path = "support/update_rig.rs"]
mod update_rig;

mod a00_fake_model;
mod a01_ai_plain;
mod a02_ai_tool;
mod a03_ai_cli;
mod a04_ai_levels;
mod a05_ai_prompt;
mod a06_ai_steps;
mod a06_ai_timeout_qa;
mod a07_ai_retry;
mod a08_ai_parallel;
mod a09_ai_secret;
mod a10_models_cmd;
mod a11_model_remove;
mod a12_ai_register;
mod a13_ai_cancel;
mod a14_ai_window;
mod a15_cost_report;
mod a16_cost_estimate;
mod a17_assign;
mod a18_cli_bin;
mod a20_connect;
mod a20_ping_real;
mod ad01_detached;
mod ad04_merge;
mod ad13_draft;
mod ad18_compact;
mod ad24_flow_tools;
mod ad28_pool;
mod ad32_actions;
mod ad38_cli;
mod ad38_cli_name_cut;
mod aj01_ma_don;
mod aj10_tab_ai;
mod as01_session;
mod as04_redact;
mod as05_settings;
mod as06_tools;
mod as08_run_tools;
mod as11_agent;
mod as15_stop;
mod as16_prompt;
mod as17_confirm;
mod as21_edit_tools;
mod as21_qa_gaps;
mod as23_plugin_tools;
mod as30_cli;
mod as31_cost;
mod e01_format;
mod e04_settings;
mod e07_secrets;
mod e09_key_use;
mod e10_key_hygiene;
mod e11_key_cli;
mod e11_key_cmd;
mod e13_actions;
mod e14_actions_cmd;
mod e17_actions_qa;
mod e19_retention;
mod e21_purge;
mod e23_cli;
mod e30_wincred;
mod f2_retry_config;
mod f4_endpoint;
mod fl01_tree;
mod fl03_safe_path;
mod fl05_preview;
mod fl11_view;
mod fl_g10_settings;
mod fl_g10_tools;
mod g13_form;
mod g14_rich_table;
mod g14v2_a4_gia_tri_cot;
mod g14v2_bang_don;
mod g14v2_lo_chon;
mod g14v2_tim_tag;
mod g16_cua_so_don;
mod g16_tro_chuyen;
mod g18c_kho_tri_thuc;
mod g18d_bang_vat_lieu;
mod g18e_cong_ty_hai_ten;
mod g18f_nhom_cong_ty;
mod g18h_kho_don;
mod g19_auto_doc;
mod g19_bang_tro_ly;
mod g19_claude;
mod g19_don;
mod g19_don_engine;
mod g19_hinh;
mod g19_ket;
mod g19_khoanh;
mod g19_nhan;
mod g19_nhan_sua;
mod g19_phien;
mod g19_python;
mod g19_python_review;
mod g19_rao_cach;
mod g19_rao_doc_lai;
mod g19_rao_doi_khang;
mod g19_rao_gui;
mod g19_rao_ho_so;
mod g19_rao_soat;
mod g19_sed;
mod g19_the_hoi;
mod g19_the_hoi_2;
mod g19_thu_muc;
mod g19_thu_muc_soat;
mod g21_kho_du_lieu;
mod g22_cai_dat;
mod g22_don;
mod g22_workflow;
mod g23_dieu_phoi;
mod g24_bo_don;
mod g6b_state;
mod i155_unconfigured_block;
mod kh01_keep_off;
mod kh03_keep_key;
mod kh05_keep_scope;
mod kh06_keep_resume;
mod kh10_keep_expiry;
mod kh11_keep_failed;
mod kh13_keep_change;
mod kh14_keep_lock;
mod kh16_keep_compact;
mod kh19_keep_broken;
mod kh21_keep_reasons;
mod kh22_keep_secret;
mod kh23_keep_kill;
mod kh26_cache_request;
mod kh29_cache_usage;
mod kh32_cache_price;
mod kh34_cache_cost;
mod kh37_cache_cold;
mod kh39_cache_assistant;
mod kh40_keepwarm_start;
mod kh42_keepwarm_ping;
mod kh46_keepwarm_stop;
mod kh51_keepwarm_turn;
mod kh53_keepwarm_fail;
mod kh56_keepwarm_limit;
mod kh58_keepwarm_cli_cmd;
mod kh59_keepwarm_log;
mod kh64_keepwarm_jobs;
mod kh67_cli_resume;
mod kh70_cli_keep;
mod kh73_cli_cost;
mod kh76_end_conversation;
mod kh79_conversations_cmd;
mod kh86_cli_keepwarm;
mod kh89_g12_words;
mod kh91_g12_flow;
mod ln01_manifest;
mod ln02_lifecycle;
mod ln04_blocks;
mod ln05_log;
mod ln06_bad_lines;
mod ln07_stop;
mod ln08_exit;
mod ln09_config_stdin;
mod ln10_test_plugin;
mod ln11_cli;
mod ln13_job;
mod ln15_nack;
mod ln16_done;
mod ln18_crash;
mod ln21_wait;
mod ln23_exit75;
mod ln24_replay;
mod ln27_limit;
mod ln30_ceiling;
mod ln40_sample;
mod order_copy;
mod order_sync;
mod pl01_manifest;
mod pl03_manager;
mod pl05_disabled_block;
mod pl06_install;
mod pl08_zip;
mod pl10_remove;
mod pl11_settings;
mod pl13_env;
mod pl15_tab;
mod pl25_cli;
mod pl27_sample;
mod pl28_actions;
mod pl28_replace;
mod pl29_replace_cli;
mod pl29_script_arg;
mod qa212_openai_edges;
mod quy_trinh;
mod registry_qa;
mod registry_test_plugin;
mod rw_calling;
mod rw_command;
mod rw_depth;
mod rw_examples;
mod rw_source;
mod store_queue;
mod store_queue_qa;
mod t10_process;
mod t10_process_qa;
mod t11_if;
mod t11_if_qa;
mod t12_merge_branch;
mod t12_merge_branch_qa;
mod t13_split_gather;
mod t14_folder_watch;
mod t15_examples;
mod t15_job;
mod t15_job_qa;
mod t2_model;
mod t2_model_qa;
mod t4_events_context;
mod t6_engine;
mod t7_run;
mod t7_run_qa;
mod t8_pause;
mod t8_pause_qa;
mod t9_recover;
mod tb01_env;
mod tb04_stdin;
mod tb05_inputs;
mod tb09_timeout;
mod tb13_rows;
mod tb16_thread;
mod tb20_sections;
mod tb42_sample;
mod types_can_connect;
mod u02_version;
mod u03_manifest;
mod u04_check;
mod u05_verify;
mod u06_download;
mod u07_install_cmd;
mod u08_settings;
mod u22_workspace;
mod v10_guard;
mod v11_catalog;
mod v12_settings;
mod v13_snapshot;
mod v14_host;
mod v14_qa_host;
mod v1_model_fields;
mod v1_qa_gaps;
mod v28_block_status;
mod v2_config_field;
mod v38_close;
mod v38_close_qa;
mod v3_labels_files_per_job;
mod v4_change;
mod v5_command;
mod v5_command_qa;
mod v6_history;
mod v6_history_qa;
mod v7_revision;
mod v8_job_revision;
mod v8_job_revision_qa;
mod v9_reload;
mod v9_reload_qa;
mod w01_args;
mod w02_run_log;
mod w04_cancel;
mod w05_approval;
mod w05_host;
mod w07_cli;
mod w08_job_object;

/// A file without its `mod` line would never run.
#[test]
fn every_test_file_is_listed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let listed = include_str!("all.rs");
    let missing: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| {
            Some(
                e.unwrap()
                    .file_name()
                    .to_str()?
                    .strip_suffix(".rs")?
                    .to_owned(),
            )
        })
        .filter(|name| name != "all" && !listed.contains(&format!("\nmod {name};\n")))
        .collect();
    assert!(missing.is_empty(), "add to tests/all.rs: {missing:?}");
}
