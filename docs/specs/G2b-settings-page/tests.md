# Tests G2b (bước 7, QA duyệt rồi khóa)

Trạng thái: **đã duyệt và khóa (PO duyệt 2026-12-07)**. Test code viết ở `crates/ahw-app/src/shell.rs` và `settings.rs`; robot viết test code S-01…S-10 từ bảng này trước, rồi mới viết code (thẻ #156), không sửa bảng này.

| Mã | Test |
|----|------|
| S-01 | Thanh bên có đúng hai mục: Workflow và Cài đặt; Cài đặt là `button` có tên truy cập (sửa V16-03, đã được PO cho phép). |
| S-02 | Bấm nút Cài đặt đổi trang sang `Settings`; vùng làm việc hiện nội dung Cài đặt, không hiện canvas. |
| S-03 | Trang Cài đặt có nút Quay lại; bấm hoặc Esc đổi trang về `Workflow`. |
| S-04 | Quay lại Workflow: tab đang mở, vùng nhìn và khối đang chọn giữ nguyên. |
| S-05 | Ctrl + `,` đổi sang `Settings`; khi đang kéo khối hoặc có hộp thoại mở thì không đổi. |
| S-06 | Đang ở `Settings`, bấm nút Cài đặt hoặc Ctrl + `,` không đổi gì. |
| S-07 | Đổi Sáng hoặc Tối trong trang Cài đặt: `data-theme` của khung chính đổi ngay. |
| S-08 | Không còn cửa sổ Cài đặt riêng: không có `settings_app`, `Windows`, `WindowHost` trong mã. |
| S-09 | Nội dung Cài đặt nhúng không dùng `h-screen` hay `w-screen`; không có chiều cao cố định bằng pixel (như V16-04). |
| S-10 | Mọi chuỗi mới có trong `strings.rs` bằng tiếng Việt. |
