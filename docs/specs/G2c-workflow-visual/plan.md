# Plan G2c, bước nhỏ 1: thanh bên

Trạng thái: **đã duyệt** (Tech lead, 2026-12-07). Làm theo `spec.md` mục "Cách làm", bước 1 và Q4, Q5. Không đổi engine, không đổi cấu trúc settings.

## Cách làm
1. **Thanh bên** (`shell.rs`): bỏ phần `sidebar` (danh sách workflow) khỏi `Shell`; thanh bên chỉ còn logo ở đầu, mục Workflow (biểu tượng, vạch xanh khi đang chọn), mục Cài đặt ở cuối, nút Thu gọn dưới cùng. Màu và khoảng cách theo biến của mẫu (`--sidebar`, `--border-c`, `--text`); nền thanh bên khác nền vùng làm việc như mẫu.
2. **Thu gọn** (`state.rs`, `shell.rs`): thêm `sidebar_collapsed: Signal<bool>` trong lúc chạy, không lưu. Thu gọn: thanh rộng cỡ cột biểu tượng, chữ ẩn, mỗi mục có `aria-label` và `title`; mở rộng khôi phục. Đổi trạng thái không đổi `view`.
3. **Biểu tượng** (`shell.rs`): vẽ bằng SVG nội tuyến (không thêm thư viện), dùng `currentColor` để theo theme.
4. **Menu nút +** (`tabs.rs`): ở cuối thanh tab thêm nút `+` có tên truy cập, mở menu nhỏ gồm danh sách workflow trong catalog (bấm để mở tab), "Tạo workflow", "Nhập từ thư mục". Đổi tên và xóa: nút `⋯` của mỗi tab mở menu có Đổi tên, Xóa; dùng lại hộp thoại đổi tên và xác nhận xóa của G2. Menu đóng khi bấm ra ngoài hoặc Esc.
5. **Dọn** (`main.rs`, `tabs.rs`): bỏ `WorkflowList` khỏi thanh bên, chuyển logic của nó vào menu mới; sửa chuỗi trong `strings.rs`.
6. **CSS:** chạy `node tools/app-css/build.mjs` để sinh `app.css`.

## Ảnh hưởng test khóa
Hai test của `tabs.rs` và test thanh bên của `shell.rs` (đã được PO cho phép sửa trong `spec.md`). Test khác giữ nguyên.

## Rủi ro
Thấp đến vừa: menu mới chạm luồng tạo, nhập, đổi tên, xóa của G2; phải giữ test của các luồng đó xanh.
