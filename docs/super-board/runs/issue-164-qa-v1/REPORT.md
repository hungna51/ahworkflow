# QA v1, issue #164 (thanh bên, nút Thu gọn)

Đầu: `e40d0d3`. Kết quả: **không đạt** (1 lỗi, AC4 và AC3 với danh sách dài).

## Đã chạy
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`: xanh trên `e40d0d3` (`verify.log`).
- App thật (bản debug, cửa sổ 1000 x 640, hồ sơ tách riêng), điều khiển bằng Windows UI Automation và chuột thật; log ở `app-run-dark.log`, `app-run-light.log`. Cổng gỡ lỗi của WebView2 không mở trên máy này nên không dùng được CDP.

## Theo AC (cả hai theme)
| AC | Kết quả | Bằng chứng |
|----|---------|------------|
| 1. Thanh bên chỉ có logo, Workflow, Cài đặt, Thu gọn | đạt | log: các nút trong thanh `Workflow ; Cài đặt ; Thu gọn`, không có Đơn hàng, Plugin, Hùng (0) |
| 2. Thu gọn 224 → 56 → 224, không đổi trang, không lưu | đạt | log: `nav width ~ 224`, `~ 56`, `~ 224`; thu gọn ở trang Cài đặt vẫn ở Cài đặt; `settings.json` không có khóa mới |
| 3. Tạo, nhập, đổi tên, xóa từ menu + và ⋯ | đạt với danh sách ngắn; **lỗi** với danh sách dài (dưới) | Tạo Alpha, Beta; Đổi tên và Xóa mở đúng hộp thoại; Esc và bấm ngoài đóng menu |
| 4. Đúng ở hai theme, 1000 x 640 | **không đạt** khi menu + dài | `light-1000x640-add-menu-25-workflows-FAIL.png` |

## Lỗi
**Menu + không cuộn khi có nhiều workflow.** Thanh bên cũ cuộn danh sách (`overflow-auto`); menu + (`tabs.rs`, `data-role: "add-menu"`) không có `max-h` hay `overflow-y-auto`. Với 25 workflow ở 1000 x 640, menu dài quá cửa sổ, đẩy cả trang lên (mất thanh tiêu đề và thanh tab), các workflow cuối không bấm tới được.
Sửa: giới hạn chiều cao menu theo cửa sổ và cho cuộn trong menu. Test đỏ: `tabs::tests::qa_the_add_menu_scrolls_inside_itself_when_the_catalog_is_long`.

## Test gaps (not written)
- Medium: không test bấm ra ngoài đóng menu bằng sự kiện thật (đã thử tay trong app: đóng).
- Low: logo và ô thanh bên còn lệch mẫu (builder đã ghi: nét SVG, không nền vuông); chủ dự án duyệt ở T9.
