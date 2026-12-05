# QA issue #13 v1

Head under test: a322e4c. Command: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` (all green).

| AC | Test | Result |
|---|---|---|
| T7-01 | `t7_01_run_processes_a_job_triggered_by_another_process` | pass |
| T7-02 | `t7_02_a_failing_branch_does_not_stop_the_other` | pass |
| T7-03 | `t7_03_concurrency_caps_parallel_jobs` (peak = 3) | pass |

Test-gap tests added (`crates/ahw-core/tests/t7_run_qa.rs`), both pass:
- a block without `concurrency` runs one job at a time (peak = 1)
- a second `ahw run` on the same workflow is refused (engine lock)

Flake check: `t7_run` and `t7_run_qa` run 5 times, 5/5 green.

Test gaps not written (Medium/Low): stop flag drains in-flight jobs; two failing jobs at `concurrency > 1` both emit `block_paused`; `concurrency` set to 0 or a non-number falls back to 1.
