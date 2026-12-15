# Tasks G2b (bước 5)

Trạng thái: **AI tự làm**. Spec, plan, checklist đã duyệt.

| # | Việc | Tệp chính | Phụ thuộc |
|---|------|-----------|-----------|
| S1 | Thêm trạng thái trang (`Workflow` hoặc `Settings`), mặc định `Workflow` | `state.rs` | |
| S2 | Tách nội dung Cài đặt khỏi `SettingsFrame` để nhúng được (cao theo vùng chứa, không `h-screen`) | `settings.rs` | |
| S3 | Nút Cài đặt cuối thanh bên; vùng làm việc đổi theo trang; nút Quay lại và Esc | `shell.rs`, `main.rs`, `strings.rs` | S1, S2 |
| S4 | Ctrl + `,` đổi trang, bỏ qua khi đang kéo khối hoặc có hộp thoại | `main.rs`, `window.rs` | S3 |
| S5 | Giữ trạng thái canvas khi quay lại | `main.rs`, `canvas/draw.rs` | S3 |
| S6 | Xóa cửa sổ Cài đặt riêng (`Windows`, `WindowHost`, `Desktop`, `settings_window`, `settings_app`) và test của chúng | `window.rs`, `main.rs`, `settings.rs` | S3, S4 |
| S7 | Sinh lại `app.css`, chạy fmt, clippy, test | `tools/app-css` | S6 |
