# QA v1 · issue #78 · head 90dae52

Lệnh: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` (cả ba xanh, 344 test qua, 0 lỗi, xem `cargo-test.log`).

| AC | Test | Ảnh |
|---|---|---|
| V25-01 | `canvas/draw.rs` `v25_01_tidy_is_one_undo_step_and_undo_puts_every_block_back` | `before-tidy-dark-1000x640.png`, `after-tidy-dark-1000x640.png`, `after-tidy-light-1920x1080.png`, `after-undo-light-1000x640.png` |
| V25-02 | `canvas/draw.rs` `v25_02_hiding_the_inspector_flips_the_button_and_is_kept_per_workflow` | `inspector-hidden-light-1000x640.png`, `inspector-hidden-dark-1920x1080.png` |

Soát thêm ngoài test:
- Gộp bước hoàn tác: `History::record` (`ahw-core/src/history.rs`) chỉ gộp khi bước trên cùng có cùng số `drag`; trong app chỉ `tidy_step` gọi `apply_drag`, mỗi lần bấm một số mới (`static PRESS`), nên hai lần Xếp gọn là hai bước, không lẫn với kéo chuột.
- Ẩn hoạt động ghi `state/panels.json`, không tạo `state/revisions` (test V25-02 kiểm).

Ảnh: HTML do `dioxus_ssr` dựng từ `WorkflowCanvas` (qua test tạm, không commit) với `assets/app.css`, chụp bằng Edge headless; cỡ 1000×640 là cửa sổ nhỏ nhất (`window.rs` `MIN_WIDTH`/`MIN_HEIGHT`). Mỗi ảnh là một lần dựng mới, nên nút Hoàn tác trong ảnh sau Xếp gọn hiện mờ (editor của lần dựng mới chưa có lịch sử), không phải lỗi.

Chưa bấm được trên cửa sổ thật: UI Automation vào WebView2 treo quá 2 phút ở bước đầu, cổng `--remote-debugging-port` của WebView2 không mở.

## Test gaps (not written)
- Medium: chưa có test Làm lại sau khi hoàn tác Xếp gọn đưa khối về vị trí đã xếp trong một bước.
- Low: `aria-pressed` của nút là `true` khi Inspector đang hiện (nhãn "Ẩn hoạt động"); đọc bằng trình đọc màn hình hơi ngược, test khóa V25-02 lại khóa đúng giá trị này nên giữ nguyên.
- Low: trạng thái ẩn nạp một lần lúc dựng `WorkflowCanvas` (`use_signal`), giống `view` và `loaded`; đúng khi mỗi workflow là một lần dựng component.
