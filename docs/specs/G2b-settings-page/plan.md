# Plan G2b: Cài đặt thành trang trong app

Trạng thái: **NHÁP, chờ tech lead duyệt (bước 3)**. Spec: `spec.md`. Thẻ: #156.

## Cách làm
1. **Trạng thái trang.** Thêm một giá trị "đang xem trang nào" (`Workflow` hoặc `Settings`) vào trạng thái giao diện (`crates/ahw-app/src/state.rs`). Mặc định `Workflow`.
2. **Nút Cài đặt.** `shell.rs`: thêm một mục `Cài đặt` ở cuối thanh bên trái, dưới danh sách workflow, là `button` có tên truy cập. Bấm thì đặt trang là `Settings`.
3. **Vùng làm việc.** Khi trang là `Settings`, vùng `main` hiện nội dung Cài đặt thay cho canvas; có nút `Quay lại` đặt trang về `Workflow`. Trạng thái canvas (tab, vùng nhìn) giữ nguyên khi quay lại.
4. **Dùng lại khung Cài đặt.** `SettingsFrame` hiện cao bằng cả cửa sổ (`h-screen w-screen`) và tự bọc theme. Tách thành phần nội dung để nhúng được trong `main` (cao theo vùng chứa), giữ nguyên các mục Giao diện, Lưu trữ, Hoàn tác.
5. **Phím tắt.** `Ctrl + ,` đặt trang là `Settings` thay vì mở cửa sổ.
6. **Bỏ cửa sổ riêng.** Xóa `Windows`, `WindowHost`, `Desktop`, `settings_window`, `settings_app` khỏi `window.rs`, `main.rs`, `settings.rs` và các test dùng chúng.
7. **CSS.** Chạy `node tools/app-css/build.mjs`; không viết CSS tay.

## Test khóa bị ảnh hưởng (cần QA duyệt trước khi đổi, bước 7)
- **V16-03** ("thanh bên chỉ có Workflow"): thêm mục Cài đặt làm test này sai. Đề xuất sửa thành "thanh bên có Workflow và Cài đặt".
- Các test của `Windows` và cửa sổ Cài đặt riêng (`window.rs`): bỏ cùng code. Đề xuất thay bằng test cho chuyển trang.
- Không đụng V15-04 (cỡ cửa sổ tối thiểu) và V16-04, V16-05.
Robot không tự sửa test khóa; phải có duyệt bằng chữ của chủ dự án.

## Rủi ro
- Bỏ cửa sổ riêng là xóa code đang chạy (G1 và G2 đã duyệt); đổi lại sẽ khó. Giảm bằng cách làm trên một thẻ, test đủ trước khi gộp.
- Ctrl + `,` bấm khi đang kéo khối: chỉ đổi trang khi không có thao tác dở trên canvas.

## Ngoài kế hoạch
Mục cài đặt mới và các màn khác (G5).
