# Checklist G5d1 (bước 4)

Soát `spec.md` mục G5d (phạm vi 15 đến 18 và 20, tiêu chí 11 đến 14 và 17) và `g5d1-plan.md` đủ và rõ chưa. Soát bởi AI ngày 2026-12-14; PO ủy quyền AI quyết các điểm mở. Mục chưa tick đã chốt ở plan mục "Quyết định" và ghi ở `spec.md` mục "Bổ sung từ G5d1".

- [x] Làm gì nói rõ được: bong bóng nổi, hộp chat, vòng tác nhân với công cụ lệnh và công cụ plugin, ba mức quyền với thẻ xác nhận, nhật ký chat phát lại được, che khóa.
- [x] Q10, Q11, Q12 của spec đã có quyết định (d1 một cuộc chat; d2 nhiều chat, bản nháp, gộp, nén).
- [x] Không có phần giả: không công tắc "tự gợi ý khi lỗi" (H12), trang "Trợ lý AI" chỉ dựng cùng lúc có Trợ lý (Q11), không danh sách model riêng (Q10).
- [x] Mỗi tiêu chí đo được: 2 giây dừng, 95% cửa sổ, 15 bước, 10 phút hết giờ xác nhận, 10 khối lỗi trong ngữ cảnh, 20 KB mỗi skill.
- [x] Khóa không lộ: `Redactor` ở mọi đường ra (H8); `set_key` do người dùng nhập, model không thấy (AS-20).
- [x] Giữ hành vi cũ: vòng của khối `ai` và test khóa A-01 đến A-26 không bị sửa (H1); Phòng AI vẫn không sửa workflow.
- [x] Không test nào gọi mạng thật.
- [x] Test khóa bị ảnh hưởng đã rà (`ai/`, `command.rs`, `settings.rs`, `shell.rs`, `a11y.rs`, `model_cost.rs`).
- [x] Hai theme, 1000 x 640, 375 x 700 và bàn phím nằm trong tiêu chí 17.
- [x] **Thiếu, đã chốt: Trợ lý sửa luồng thế nào, hoàn tác ở đâu.** H3: qua `Editor` đang mở của giao diện với `as_actor(Assistant)`; một lịch sử chung, nút Hoàn tác của giao diện hoàn tác được việc của Trợ lý.
- [x] **Thiếu, đã chốt: việc nào "tốn tiền" thì hỏi trước.** H4: tạo job cho workflow có khối `ai`, công cụ plugin `irreversible`, khóa API.
- [x] **Thiếu, đã chốt: chờ xác nhận bao lâu.** H5: 10 phút rồi tự từ chối.
- [x] **Thiếu, đã chốt: chat quá dài.** H9: d1 báo lỗi và mở chat mới; nén ở d2.
- [x] **Thiếu, đã chốt: hạn mức chi phí ngày.** Chưa làm ở d1; hiện token và chi phí cuối lượt; ghi ở "Chỗ chưa chắc".
