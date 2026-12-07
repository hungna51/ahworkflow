# Tasks G2c, bước nhỏ 1: thanh bên (bước 5, AI tự làm)

Mỗi việc nhỏ, làm theo thứ tự; việc nào xong thì chạy `cargo test` phần liên quan.

- **T1.** `state.rs`: thêm trạng thái `sidebar_collapsed` (chỉ trong lúc chạy). Test T-05.
- **T2.** `shell.rs`: bỏ tham số `sidebar` của `Shell`; vẽ logo, mục Workflow, mục Cài đặt cuối thanh, nút Thu gọn; biểu tượng SVG. Test T-01 đến T-04.
- **T3.** `shell.rs`: cột 224 px mở rộng, 56 px thu gọn, `aria-label` và `title` cho mỗi mục khi thu gọn. Test T-05, T-06.
- **T4.** `tabs.rs`: nút `+` cuối thanh tab và menu (danh sách workflow, Tạo workflow, Nhập từ thư mục); đóng khi bấm ngoài hoặc Esc. Test T-07, T-08.
- **T5.** `tabs.rs`: nút `⋯` mỗi tab mở menu Đổi tên, Xóa, dùng lại hộp thoại của G2. Test T-09.
- **T6.** `main.rs`, `strings.rs`: bỏ `WorkflowList` khỏi thanh bên, thêm chuỗi tiếng Việt.
- **T7.** Sửa ba test khóa được PO cho phép (`v17_01_the_left_bar_lists_every_catalog_workflow`, `v18_the_left_bar_offers_create_import_and_per_workflow_rename_delete`, test khung `v16_03`/S-01), không sửa test khác.
- **T8.** `node tools/app-css/build.mjs`; `cargo fmt`, `clippy`, `test`.
- **T9.** Chụp app thật (tối, sáng, 1000 x 640), so với `docs/prototype/screens/thanh-ben.png`, làm lại nếu lệch, rồi báo PO (xem `spec.md`, mục "Ảnh chuẩn và cách tự kiểm").

## Soát lệch (bước 6)
Spec, plan, tasks khớp nhau: Q4 (Thu gọn, không lưu), Q5 (menu +) đều có việc. Không có việc nào ngoài spec. Chưa đo được chiều cao ô ảnh mẫu bằng số nên T9 so bằng mắt với ảnh.
