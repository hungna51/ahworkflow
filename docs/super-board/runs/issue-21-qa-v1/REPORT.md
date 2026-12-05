# QA v1 · issue 21 · head 5aa454b

- T15-01 pass: `t15_job.rs` (2) + `t15_job_qa.rs` (3: numeric child order with 11 children, crash-cut log line, unknown job message)
- T15-02 pass: `t15_examples.rs`, 5 examples validate and match `expected/`
- CI trio green: fmt, clippy -D warnings, `cargo test --workspace`
- Sample `ahw job` output: `ahw-job-split.txt`
