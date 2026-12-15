# QA v2, issue #164 (thanh bên, nút Thu gọn)

Đầu: `f0a3c23`. Kết quả: **đạt**. Lỗi v1 (menu + không cuộn) đã sửa.

## Đã chạy
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`: xanh (`verify.log`), gồm test đỏ của v1 `tabs::tests::qa_the_add_menu_scrolls_inside_itself_when_the_catalog_is_long` nay xanh.
- `node tools/app-css/build.mjs`: `app.css` không đổi, đã có `.max-h-96` và `.overflow-y-auto`.
- App thật (bản debug, cửa sổ 1000 x 640, hồ sơ tách riêng có 25 workflow), hai theme, bằng UI Automation và chuột thật (`qa-run.ps1`, log `app-run-dark.log`, `app-run-light.log`).

## Theo AC (cả hai theme)
| AC | Kết quả | Bằng chứng |
|----|---------|------------|
| 1. Thanh bên chỉ có logo, Workflow, Cài đặt, Thu gọn | đạt | ảnh `*-add-menu-25-workflows.png`; v1 đã kiểm, lần sửa chỉ đổi một class trong `tabs.rs` |
| 2. Thu gọn 224 / 56 / 224, không đổi trang, không lưu | đạt (v1) | v1 `app-run-*.log`; lần sửa không đụng `shell.rs` |
| 3. Tạo, nhập, đổi tên, xóa từ menu + và ⋯ | đạt, cả với 25 workflow | mở menu +, cuộn bằng bánh xe chuột tới `wf25`, bấm: tab `wf25` mở (`*-last-workflow-opened.png`) |
| 4. Đúng ở hai theme, 1000 x 640 | đạt | menu cao tối đa 384 px, cuộn bên trong; nút + vẫn ở y=141 trước và sau khi mở menu (trang không bị đẩy) |

Ghi chú: ô vàng ở góc phải trên các ảnh là cửa sổ của ứng dụng khác trên màn hình lúc chụp, không thuộc AHWorkflow.

## Test gaps (not written)
- Medium: chưa có test tự động bấm ra ngoài đóng menu bằng sự kiện thật (v1 đã thử tay: đóng).
- Low: logo và ô thanh bên còn lệch mẫu; chủ dự án duyệt ảnh ở T9.
