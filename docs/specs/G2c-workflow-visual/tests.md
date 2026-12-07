# Tests G2c, bước nhỏ 1: thanh bên (bước 7, QA duyệt rồi khóa)

Trạng thái: **đã duyệt và khóa (QA, 2026-12-07)**. Robot viết test code T-01…T-10 từ bảng này trước, rồi mới viết code; không sửa bảng này. Test viết ở `crates/ahw-app/src/shell.rs` và `tabs.rs`; `tools/check-ui.mjs` cho phần CSS.

| Mã | Test |
|----|------|
| T-01 | Thanh bên có logo, mục Workflow, mục Cài đặt, nút Thu gọn; không có danh sách workflow, không có "Tạo workflow", "Nhập từ thư mục", nút sửa, xóa. |
| T-02 | Không có mục Đơn hàng, Plugin, ô chọn dự án, tên người dùng (không có nút giả). |
| T-03 | Mục đang chọn có `aria-current="page"` và vạch chọn; mục Cài đặt nằm trên nút Thu gọn, dưới Workflow. |
| T-04 | Mọi mục là `button` hoặc có tên truy cập; mỗi biểu tượng SVG dùng `currentColor` (đúng ở hai theme), không màu cứng. |
| T-05 | Bấm Thu gọn: cột 56 px, chữ ẩn, mỗi mục còn `aria-label` và `title`; bấm lại: cột 224 px. Trạng thái không đổi trang đang mở. |
| T-06 | Thu gọn không ghi vào `settings.json` (mở lại app là mở rộng). |
| T-07 | Thanh tab có nút `+` có tên truy cập; bấm mở menu có danh sách workflow, Tạo workflow, Nhập từ thư mục; bấm một workflow thì mở tab; Esc hoặc bấm ngoài thì đóng menu. |
| T-08 | Tạo workflow và Nhập từ thư mục từ menu cho kết quả như nút cũ của thanh bên (V18 giữ nghĩa). |
| T-09 | Mỗi tab có nút `⋯` với Đổi tên và Xóa; Xóa vẫn hỏi xác nhận và chuyển vào Thùng rác. |
| T-10 | Ở 1000 x 640 thanh bên không đẩy vùng làm việc ra khỏi cửa sổ (không thanh cuộn ngang) ở hai theme. |
