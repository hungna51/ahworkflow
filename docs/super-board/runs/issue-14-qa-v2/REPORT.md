# QA issue #14 · v2 · head `4f22a63`

| AC | Test | Kết quả |
|---|---|---|
| T8-01 | `t8_pause.rs` t8_01 | ✅ 3 lần thử, nghỉ ≥ 1s rồi ≥ 2s, khối vẫn `running` |
| T8-02 | `t8_pause.rs` t8_02 | ✅ `paused_error`, `block_paused`, job lỗi đứng đầu hàng đợi |
| T8-03 | `t8_pause.rs` t8_03 | ✅ khối trước chạy, job mới xếp hàng, khối sau trống |
| T8-04 | `t8_pause.rs` t8_04, `t8_pause_qa.rs` qa_manual_pause_then_resume_under_step | ✅ |
| T8-05 | `t8_pause.rs` t8_05, `t8_pause_qa.rs` qa_concurrent_failures_keep_the_queue_order | ✅ lỗi v1 (concurrency 2 đảo hàng đợi) đã sửa |

## Kiểm
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`: xanh (`fmt.log`, `clippy.log`, `cargo-test.log`).
- Đột biến: đưa `Queue::return_front` về cách cũ (đặt trước job đầu hàng đợi) thì `qa_concurrent_failures_keep_the_queue_order` đỏ ở `t8_pause_qa.rs:201`; khôi phục thì xanh. Đột biến không được commit.
- `t8_pause` và `t8_pause_qa` chạy thêm 3 lần liên tiếp: 10/10 xanh mỗi lần (test có chờ thời gian thật, không thấy flaky).
- `docs/specs/G1-engine/tests.md` không đổi trong PR.

## Khoảng trống chưa viết test (Medium, không chặn)
- `finish` lỗi (ghi `done.json` hay giao hàng): khối tạm dừng nhưng job ở lại inflight, không về đầu hàng đợi (`engine.rs` `run_taken`). T9 (khôi phục sau kill) có thể nhặt lại.
- Thử lại dùng `std::thread::sleep` tới 60s: `stop` không cắt ngang lúc đang nghỉ.

Local tests: cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
