# Checklist G10 (bước 4)

Soát `spec.md` (điều 1 đến 42, N1 đến N6, Q1 đến Q7, P1 đến P6) và `plan.md` đủ và rõ chưa. Soát bởi AI ngày 2026-12-16 (chờ QA/PO duyệt bước 4 trước khi qua bước 5/7). Mục này thuần soát tài liệu, không sửa mã hay test.

- [x] Làm gì nói rõ được: thêm, đổi, xóa luật theo đuôi tệp ở trang Cài đặt `"Files"`; nút mở theo luật trên tab xem nhanh (cả khi có xem nhanh); giữ nút mặc định cho 3 loại không xem nhanh; mục menu chuột phải thứ 3 `"Mở bằng ứng dụng"` chỉ cho tệp; bấm đúp và `Ctrl+Enter` trong cây; thông báo lỗi rõ khi thiếu/lỗi `.exe` hay mất tệp.
- [x] Bảy câu hỏi `Q1`–`Q7` và sáu điểm `P1`–`P6` đều đã được xác định trong `spec.md` và có thiết kế tương ứng trong `plan.md` (`P4` giữ nguyên bấm đúp ngoài dòng tệp; `P6` đặt `Page::Files` ngoài `Page::ALL` như `Page::Plugins`).
- [x] Ba test đã khóa được PO cho phép sửa có phạm vi rõ: chỉ sửa phần đếm/so các mục menu của tệp (từ 2 thành 3) ở `g6c_c1`, `g6c_c2`, `g6c_c8` tại bước 7; mọi test đã khóa khác (`FL-15`, `FL-19`, `FL-20`, các test `G6b`/`G6c`, và các test 7 trang của `Page::ALL`) giữ nguyên.
- [x] Không có phần giả: không xem DXF/PDF nội tuyến, không chạy chương trình khi bấm 1 lần hay Enter, không hỗ trợ `.bat`/`.cmd`/`.ps1`/Store app làm chương trình mở, không nhiều chương trình một đuôi, không tham số dòng lệnh riêng, không tự mở thay bằng app khác khi thiếu `.exe` (đều ghi rõ ở "Ngoài phạm vi").
- [x] Mỗi điều đo được: chuẩn hóa và từ chối đuôi tệp bằng hàm thuần (`normalize_ext`, `ext_of_filename`); kiểm `.exe` và đường dẫn đầy đủ; fake `ProgramRunner` và `PickProgram` kiểm đúng tham số đường dẫn đơn, không qua shell, không chạy khi bấm 1 lần/Enter/thiếu `.exe`; kiểm HTML trang Cài đặt, nút xem nhanh, 3 mục menu, bấm đúp/`Ctrl+Enter` và `a11y`.
- [x] An toàn đường dẫn và tiến trình: truyền tệp qua đúng 1 `OsStr` argument của `Command::new(exe).arg(file)` (không `cmd /c`, N2); `.spawn()` không `.wait()` để không đơ UI (N3); kiểm `plain(rel)` và tồn tại tệp để liên kết ngoài gốc (`Kind::OutsideLink`) không bao giờ chạy chương trình (điều 27); luật hỏng trong `settings.json` bỏ qua từng mục lỗi, giữ các luật khác và trường cài đặt khác (điều 25, N6).
- [x] Ranh giới quyền hạn rõ: chỉ người dùng thêm/đổi/xóa luật qua trang Cài đặt `"Files"`; trợ lý AI, Phòng AI, công cụ và plugin không đọc/sửa `file_open_rules` (điều 28).
- [x] Không dùng chữ cấm và đủ trợ năng: mọi chuỗi giao diện nằm trong `strings.rs`, tiếng Việt, dùng `"module"` (không dùng `"khối"`); điều khiển mới tới được bằng Tab, có nhãn truy cập, theme sáng/tối và cửa sổ 375 px không cuộn ngang.
- [x] **Ghi nhận điểm cần giữ khớp giữa spec và plan (chốt cùng bước 3/4):**
  - Chuẩn hóa dấu chấm đầu (điều 3–4): plan dùng cắt tối đa 1 dấu chấm đầu (`strip_prefix('.')`) rồi từ chối mọi `.` còn lại để `..dxf` báo lỗi "có dấu chấm ở giữa" như điều 4.
  - Vùng báo lỗi ở khung Files khi mở qua luật hỏng: phối hợp `role="alert"` và `files-notice` sao cho không đụng test `g6c`.
- [ ] **Chưa rõ, để lại cho bước 7:** câu chữ chính xác của thông báo lỗi từng trường hợp (điều 4, 6, 22, 23), hộp xác nhận ghi đè đuôi trùng (điều 5), nhãn nút `"Đổi chương trình"` / `"Xóa"`, trạng thái rỗng (điều 9). Spec đã nêu nội dung bắt buộc; test bước 7 sẽ khóa câu chữ và `data-role`.
- [ ] **Chưa kiểm được trước khi làm:** ba điểm đã liệt kê ở mục "Chưa biết, phải tìm ra khi làm" của `plan.md` (`FilesDock` nhận `Settings` qua `watch` hay prop; cách `SettingsFrame` vẽ nút `Files` ngoài `Page::ALL` cạnh `Plugins`; selector các test `g6c` với vùng `role="alert"`).

## Lệch giữa spec và plan sau khi soát

- Chỉ còn 1 điểm kỹ thuật nhỏ đã ghi rõ trong mục `"Lệch với spec"` của `plan.md` (cắt đúng 1 dấu chấm đầu để `..dxf` báo lỗi theo điều 4); nếu PO duyệt giữ hướng này ở bước 3/4 thì không còn mâu thuẫn nào, và toàn bộ điều 1–42, N1–N6 đã có chỗ nằm trong thứ tự PR dự kiến.
