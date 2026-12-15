# QA issue #104 · v1 · head 2b8ca52

Lệnh (giống CI) trên nhánh `issue-104-dong-ung-dung-giua-luc-chay`:
- `cargo fmt --all --check`: qua
- `cargo clippy --workspace --all-targets -- -D warnings`: qua (`clippy.log`)
- `cargo test --workspace`: qua, 0 suite lỗi (`cargo-test.log`)

| AC | Test | Kết quả |
|---|---|---|
| V38-01 | `crates/ahw-core/tests/v38_close.rs` `v38_01_closing_while_running_stops_and_exits_when_done_or_after_5_seconds` · `crates/ahw-app/src/run.rs` `v38_01_closing_shows_stopping_and_finds_the_running_host` | qua |
| V38-02 | `v38_close.rs` `v38_02_closing_when_idle_exits_now` | qua |
| V38-03 | `v38_close.rs` `v38_03_the_job_running_at_close_runs_on_at_the_same_block_when_reopened` | qua |

Test QA thêm (`crates/ahw-core/tests/v38_close_qa.rs`):
- `closing_after_the_stop_button_waits_for_that_stop`: đóng khi nút Dừng đang dừng dở thì chờ đúng lần dừng đó: qua
- `closing_waits_only_for_the_running_hosts`: nhiều host, chỉ chờ host đang chạy: qua

Đã soát mã: `use_wry_event_handler` chạy trước `handle_close_requested` của dioxus-desktop 0.7.10 (`launch.rs`: `app.tick` trước `match`), nên đổi sang `WindowCloses` lúc rảnh có tác dụng ngay; `main.close()` gửi `CloseWindow`, không quay lại handler.

Khoảng trống test (chưa viết):
- Medium: chưa bấm đóng trên cửa sổ thật (cần điều khiển desktop); phần nối trong `main.rs` chỉ được soát bằng mắt.
- Low: cửa sổ chớp ẩn một lần trước khi hiện "Đang dừng..." (giới hạn dioxus 0.7, builder đã ghi).
