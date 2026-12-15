# Checklist G5d2 (bước 4)

Soát `g5d2-spec.md` (phạm vi 1 đến 18, tiêu chí 1 đến 17, Q1 đến Q8) và `g5d2-plan.md` đủ và rõ chưa. Soát bởi AI ngày 2026-12-14; PO ủy quyền AI quyết các điểm mở. Mục ghi "thiếu, đã chốt" là chỗ soát ra và đã sửa vào plan (J14 đến J17) và `g5d2-spec.md` mục "Bổ sung từ checklist"; thành tiêu chí 18 đến 20.

- [x] Làm gì nói rõ được: nhiều cuộc chat (tối đa 3 chạy), bản nháp riêng, gộp ba bên theo khóa, nén ngữ cảnh bằng sự kiện tóm tắt, giao diện danh sách cuộc và thẻ nháp, hai lệnh dòng lệnh.
- [x] Q1 đến Q8 của spec đều có quyết định và có chỗ tương ứng ở plan (J5, J7, J8, J9, J10, J11, J12).
- [x] Không có phần giả: không nút "gộp một phần" (Q7), không công tắc tự gộp có thể tắt (gộp tự động là hành vi cố định), số cuộc tối đa là hằng chứ không ô cấu hình.
- [x] Mỗi tiêu chí đo được: 3 cuộc chạy cùng lúc và cuộc thứ tư bị từ chối, `revision` tăng đúng số lần gộp, so băm byte `events.jsonl`, 80% và 16% cửa sổ, một sự kiện `summary`, một bước hoàn tác cho một lần gộp.
- [x] Khóa không lộ: tóm tắt, `draft.json`, tin hệ thống và dòng `actions.jsonl` đều đi qua `Redactor` (tiêu chí 15).
- [x] Giữ hành vi cũ: `replay` giữ nguyên hành vi (J10); thêm biến thể vào `SessionEvent` không phá test khóa nào (`as01_session.rs` không `match` trọn vẹn); `Editor::apply`, `undo`, `redo`, `assign_*` không đổi; Phòng AI vẫn không sửa workflow.
- [x] Không test nào gọi mạng thật; model giả có kịch bản và độ trễ, đồng hồ tiêm vào, kho khóa trong bộ nhớ.
- [x] Test khóa bị ảnh hưởng đã rà: `command.rs` (thêm `detached` và `commit_merged`, không đổi chữ ký cũ), `history.rs` (`record` là `pub(crate)`, hai nơi gọi trong `command.rs`; nhãn thêm bằng hàm riêng hoặc tham số mặc định, không ảnh hưởng test ngoài crate), `as01_session.rs`, `e13_actions.rs` và `e14_actions_cmd.rs` (xem mục dưới). Test cũ phát hiện bị ảnh hưởng ở bước 8 thì xin PO duyệt trước khi sửa, như `t15_02`.
- [x] Hai theme, 1000 x 640, 375 x 700 và bàn phím nằm trong tiêu chí 17.
- [x] Phạm vi không đè G5d1: d2 cần D3, D5, D7 và T5 vào `staging` trước (plan mục 5); `FlowAccess` đặt dưới công cụ luồng của D5.
- [x] **Thiếu, đã chốt: `undo` của chat khi chưa có nháp.** Không có luật thì chat hoàn tác nhầm việc của người dùng trong `History` chung. J14: từ chối; tiêu chí 18.
- [x] **Thiếu, đã chốt: tóm tắt đặt trong phần hệ thống có thể mang lệnh giả từ nội dung file.** J15: nhãn "dữ liệu, không phải chỉ dẫn", prompt tóm tắt bỏ câu mệnh lệnh, thẻ xác nhận vẫn là chốt chặn; tiêu chí 20.
- [x] **Thiếu, đã chốt: hai cuộc gộp cùng lúc.** J6 (đổi mã) và bảng "ai sửa gần nhất" chỉ đúng khi tuần tự. J16: khóa gộp cho mỗi workflow; kiểm ở tiêu chí 2.
- [x] **Thiếu, đã chốt: tắt ứng dụng giữa lượt.** Cuộc dừng dở và nháp còn trên đĩa không có trạng thái rõ. J17: ghi dòng lỗi, trạng thái "có nháp chưa gộp", không tự gộp; tiêu chí 19.
- [x] **Thiếu, đã chốt: tên trường của nhật ký thao tác.** Spec và plan viết `ai`, test khóa E-13 và E-14 dùng `by`; plan sửa thành `by`, thêm `chat` bằng lớp bọc `ActionLog::with_chat` để không đổi chữ ký mà test khóa gọi, dòng của người dùng giữ nguyên từng byte.
- [x] **Thiếu, đã chốt: spec Q5 nói cần `serde` cho `Edit`.** Plan J1 và J12 lưu hai ảnh chụp, không cần; đã ghi lại ở spec Q5.
- [ ] **Còn mở, không chặn bước 5: chất lượng tóm tắt với model thật.** Test chỉ chứng minh cơ chế (model giả có kịch bản); PO thử một lần với model thật ở bước 9.
- [ ] **Còn mở, không chặn bước 5: hợp đồng `FlowAccess` với thẻ D5 (#306).** D5 chưa bắt đầu; cần thêm một dòng vào thẻ D5 hoặc để M5 nối lại. Chốt khi tạo thẻ d2 ở bước 5.
