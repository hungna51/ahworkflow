# QA issue #62 · v1 · head b9a8983

Local tests: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`

Result: fmt, clippy, test green (51 test binaries ok, 0 failed). `v9_reload` + `v9_reload_qa` run 8 times in a row, no flake.

| AC | Test | Result |
|---|---|---|
| V9-01 | `v9_reload::v9_01_*` | pass |
| V9-02 | `v9_reload::v9_02_*`, `v9_reload_qa::qa_an_inflight_job_ends_by_the_config_it_started_with` | pass |
| V9-03 | `v9_reload::v9_03_*` | pass |
| V9-04 | `v9_reload::v9_04_*`, `v9_reload_qa::qa_lowering_concurrency_applies_to_new_takes` | pass |
| V9-05 | `v9_reload::v9_05_*`, `v9_reload::v9_06_*`, `v9_reload_qa::qa_a_bad_workflow_file_keeps_the_running_one_and_a_good_edit_recovers` | pass |

Test gaps written (green, no app change needed): old config for a job in flight; concurrency lowered; bad `workflow.json` keeps the running one; block removed while running.

Test gaps not written: Medium: a removed block keeps its loop until stop (no AC). Low: reload poll is 50 ms, a very fast edit then trigger relies on the poll.
