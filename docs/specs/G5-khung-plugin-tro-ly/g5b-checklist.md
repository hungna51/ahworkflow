# Checklist G5b (bước 4)

Soát `spec.md` mục G5b (phạm vi 6 đến 11, tiêu chí 5 đến 8 và 17) và `g5b-plan.md` đủ và rõ chưa. Soát bởi AI ngày 2026-12-14; PO ủy quyền AI quyết các điểm mở ("hãy tự làm và đưa ra quyết định"). Mục chưa tick đã được chốt ở plan mục "Quyết định" và ghi ở `spec.md` mục "Bổ sung từ G5b".

- [x] Làm gì nói rõ được: trang Plugin, cài từ thư mục hoặc zip, gỡ, bật tắt, trang cài đặt tự vẽ, chỗ cắm tab thanh bên.
- [x] Q2, Q4, Q5, Q6, Q14 của spec đã có quyết định (Q2, Q4, Q5, Q6, Q14 áp dụng đề xuất; PO chốt Q2 trực tiếp).
- [x] Không có phần giả: không hook ngầm, không form tạo plugin (Q5, Q6); trang cài đặt chỉ hiện cho plugin có khai báo; mục thanh trái chỉ hiện khi có `[[tab]]`.
- [x] Mỗi tiêu chí đo được: số mục zip (1000), kích thước (50 MB, 1 MB), số hàng tab (500), hết giờ 30 giây, hai kết quả cho trùng tên.
- [x] Khóa không lộ: khóa plugin ở kho, không ở `settings.json`; che trong nhật ký; PL-14, PL-28.
- [x] Giữ hành vi cũ: plugin không khai báo `[plugin]`, `[[setting]]`, `[[tab]]` chạy y nguyên; `load_dir` cũ giữ cho test khóa.
- [x] Không test nào gọi mạng thật, không đụng Credential Manager hay Thùng rác thật (kho và `Remover` giả).
- [x] Test khóa bị ảnh hưởng đã rà: `shell.rs` (đếm `nav-item`), `plugin.rs` (`load_dir`), `settings.rs` (duyệt `Page::ALL`), `palette.rs` P-06, test form Inspector; plan nêu cách giữ xanh từng cái.
- [x] Hai theme, 1000 x 640, 375 x 700 và bàn phím nằm trong tiêu chí 17.
- [x] **Thiếu, đã chốt: spec nói "thanh trái có mục Plugin".** Quyết định D1: trang trong Cài đặt; thanh trái chỉ thêm mục khi plugin khai báo `[[tab]]` (giữ test khóa `shell.rs`, không nút giả).
- [x] **Thiếu, đã chốt: plugin chạy chương trình gì khi cài?** Quyết định: thẻ xác nhận cài nêu mọi lệnh sẽ chạy (PL-19).
- [x] **Thiếu, đã chốt: zip độc hại.** Quyết định D4: chống zip-slip, giới hạn 1000 mục và 50 MB, cài thử rồi mới giữ (PL-08).
- [x] **Thiếu, đã chốt: khối của plugin đã tắt trong workflow.** Quyết định D9: dùng đúng cách engine xử lý loại khối chưa đăng ký (khối tạm dừng, không mất job), chỉ đổi câu chữ (PL-05, PL-24).
- [x] **Thiếu, đã chốt: nơi chọn tệp cài.** Quyết định: ô nhập đường dẫn, không thêm hộp thoại hệ thống (không thêm crate; PL-18).
