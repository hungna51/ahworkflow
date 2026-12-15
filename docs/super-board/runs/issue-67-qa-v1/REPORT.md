# QA issue #67 (v1) — host: engine in the background

Command: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`
Result: fmt ok, clippy ok, 254 passed / 0 failed (before adding QA gap tests).
V14 suite (`tests/v14_host.rs`) + QA gap tests (`tests/v14_qa_host.rs`): 11 passed, 3 runs in a row.

| AC | Test | Result |
|---|---|---|
| V14-01 | v14_01_start_runs_a_triggered_job_to_the_end | pass |
| V14-02 | v14_02_stop_when_idle_takes_under_a_second | pass |
| V14-03 | v14_03_stop_waits_for_a_running_job_to_finish | pass |
| V14-04 | v14_04_stop_kills_a_hung_plugin_and_the_job_runs_again_when_reopened | pass |
| V14-05 | v14_05_step_only_when_stopped_and_never_hangs | pass |
| V14-06 | v14_06_pause_and_resume_set_the_same_block_state_as_ahw | pass |
| V14-07 | v14_07_lock_held_by_ahw_run_is_reported_and_noticed_again_when_it_exits | pass |
| V14-08 | v14_08_trigger_makes_jobs_by_files_per_job | pass |
| V14-09 | v14_09_other_calls_answer_while_a_job_runs_in_the_background | pass |
| gap | stop_takes_no_new_job_and_other_calls_say_stopping | pass |
| gap | start_twice_is_refused_not_a_second_engine | pass |
