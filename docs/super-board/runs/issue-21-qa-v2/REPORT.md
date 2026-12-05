# QA issue #21 · v2 · head `a3da358`

- `cargo fmt --all --check`: xanh (`fmt.log`)
- `cargo clippy --workspace --all-targets -- -D warnings`: xanh (`clippy.log`)
- `cargo test --workspace`: 100 test xanh (`test.log`), gồm 7 test T15
- T15-01: chạy `ahw job` thật trên 5 mẫu, giữa chừng (`1-chain` sau 1 bước: `at \`a\``), job con (`4-split-gather`), job dừng (`5-broken`), ca rẽ nhánh R1 (`passed src, y; at \`c\`, paused: ...`), job không có: `ahw-job-manual.txt`
- T15-02: 5 mẫu `validate` ok; `t15_examples.rs` khớp `expected/`
- Test khóa `t15_job.rs`, `t15_examples.rs` không đổi ở vòng rebuild (`git diff ac16111 a3da358` chỉ đụng `report.rs` và `t15_job_qa.rs`)
