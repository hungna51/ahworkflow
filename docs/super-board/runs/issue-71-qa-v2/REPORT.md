# QA v2 · issue #71 · PR #123 · head dfab05c

Local tests: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`

Gates: fmt ok · clippy `-D warnings` ok · 191 test qua, 0 lỗi.

| AC | Test (crates/ahw-app/src) | Kết quả |
|---|---|---|
| V18-01 | `dialogs.rs` v18_01_create_rejects_empty_and_forbidden_names_with_a_reason, v18_01_a_valid_name_creates_the_workflow_in_the_catalog, v18_01_rename_checks_the_name_and_changes_the_display_name | qua |
| V18-02 | `dialogs.rs` v18_02_delete_names_the_workflow_and_says_recycle_bin, v18_02_cancel_does_not_touch_the_catalog | qua |
| V18-03 | `dialogs.rs` v18_03_import_copies_the_chosen_folder_and_tells_a_numbered_name | qua |
| V18-04 | `dialogs.rs` v18_04_delete_is_refused_while_an_engine_holds_the_lock | qua |

Vòng 2 của builder (R1..R5), soát lại:
- R1 merge `staging` (c4e759b) vào nhánh: nhánh không còn đi sau `staging`, verify xanh.
- R2 icon nét mảnh: thêm assert vào `tabs.rs` v18_the_left_bar_offers_create_import_and_per_workflow_rename_delete (4 `<svg>`, không còn `✎` / `🗑`). Ảnh `sidebar-dark.png`, `sidebar-light.png` (dioxus-ssr + `app.css`, Edge headless 1000 x 640).
- R3 `Esc` đóng hộp như Hủy, focus vào Hủy ở hộp Xóa: đọc code `dialogs.rs:137,168-172`; dioxus-ssr không chạy sự kiện nên chưa có test.
- R4, R5: đọc code `dialogs.rs:115-122`, `main.rs` (`notice.set(None)` ở Tạo, Nhập, Đổi tên, Xóa).

Ảnh hộp thoại của v1 (`issue-71-qa-v1/`) vẫn đúng: markup hộp thoại chỉ thêm `onkeydown`, `onmounted`.

Test gaps (chưa viết):
- Medium: `Esc` và focus hộp Xóa chưa có test (cần WebView thật).
- Low: tên `CON` / `NUL` chưa bị chặn (đã có `shortcut:` trong `catalog.rs`).
- Chưa click trong cửa sổ WebView2 thật; để lại bước 9.
