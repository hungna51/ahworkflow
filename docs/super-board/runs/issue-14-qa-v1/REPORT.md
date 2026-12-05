# QA issue #14 · v1 · head `294c57e`

| AC | Test | Kết quả |
|---|---|---|
| T8-01 | `t8_pause.rs` t8_01 | ✅ 3 lần thử, nghỉ ≥ 1s rồi ≥ 2s |
| T8-02 | `t8_pause.rs` t8_02 | ✅ `paused_error`, `block_paused`, job lỗi đứng đầu |
| T8-03 | `t8_pause.rs` t8_03 | ✅ khối trước chạy, job mới xếp hàng, khối sau trống |
| T8-04 | `t8_pause.rs` t8_04, `t8_pause_qa.rs` qa_manual_pause_then_resume_under_step | ✅ |
| T8-05 | `t8_pause.rs` t8_05, `t8_pause_qa.rs` qa_resume_after_error_lets_step_work_the_queue_in_order, qa_concurrent_failures_keep_the_queue_order | ❌ concurrency 2: hai job lỗi cùng lúc thì hàng đợi đảo thành job 2, job 1, job 3 |

## Lỗi
`Queue::return_front` (`crates/ahw-core/src/store.rs:131-133`) đặt job trả về trước job đang đứng đầu.
Khi `concurrency > 1` và hai job đang chạy cùng lỗi, job lỗi sau chen lên trước job lỗi trước
(`crates/ahw-core/src/engine.rs:236`). Sau `ahw resume`, khối xử lý sai thứ tự đã xếp.

Đúng phải là: job trả về giữ seq gốc của nó (hoặc chèn theo seq gốc), nên hàng đợi vẫn là job 1, job 2, job 3.

## Khoảng trống chưa viết test (Medium)
- `finish` lỗi (ghi `done.json` hay giao hàng): khối tạm dừng nhưng job ở lại inflight, không về đầu hàng đợi (`engine.rs:233-243`). T9 (khôi phục sau kill) có thể nhặt lại; chưa có test.
- Thử lại dùng `std::thread::sleep` tới 60s: `stop` không cắt ngang lúc đang nghỉ.

Local tests: cargo test -p ahw-core --test t8_pause --test t8_pause_qa
root-cause-hash: edf793b458d1
