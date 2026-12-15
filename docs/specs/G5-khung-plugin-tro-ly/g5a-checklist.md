# Checklist G5a (bước 4)

Soát `spec.md` mục G5a (phạm vi 1 đến 5, tiêu chí 1 đến 4 và 17) và `g5a-plan.md` đủ và rõ chưa. Mục chưa tick quay lại bước 2. Soát bởi AI ngày 2026-12-13; QA (PO) đã duyệt cả sáu đề xuất cùng ngày.

- [x] Làm gì nói rõ được: trang Cài đặt mới, kho khóa bí mật, nhật ký thao tác, lưu giữ và dọn, múi giờ và định dạng ngày.
- [x] Câu hỏi Q3, Q8, Q9, Q11, Q13 liên quan G5a đã có quyết định; hai câu của plan (múi giờ theo máy, dọn vào Thùng rác) PO đã chốt.
- [x] Không có phần giả: ô ngôn ngữ (Q9), ô đơn vị đo (plan mục 2) và trang Trợ lý AI (Q11) cố ý chưa vẽ; ghi trong spec và plan.
- [x] Mỗi tiêu chí đo được: tiêu chí 1 quét thư mục dữ liệu tìm giá trị khóa; tiêu chí 2 có số loại lệnh (5) và số dòng (một dòng mỗi lệnh); tiêu chí 3 có ngưỡng 30 ngày và 3 trạng thái job; tiêu chí 4 có hai múi giờ.
- [x] Khóa không lộ: `Secret` không `Debug`, `redact` ở mọi lỗi, nhật ký thao tác không ghi giá trị, ô khóa trong test luôn che.
- [x] Giữ hành vi cũ: biến môi trường của G4 vẫn thắng kho; hàm `clock` UTC giữ; test khóa G1 đến G4 giữ xanh; plugin và workflow cũ không đổi.
- [x] Không test nào gọi mạng thật; kho khóa có bản bộ nhớ cho test, bản Windows thật đánh `#[ignore]` (plan mục 3).
- [x] Test khóa bị ảnh hưởng đã rà: `status.rs::v28_03` (`clock`), `settings.rs` s03, s09, `narrow_window...` (duyệt `Page::ALL`), A-23 (chi phí "hôm nay"); plan nêu cách giữ xanh từng cái.
- [x] Hai theme, 1000 x 640, 375 x 700 và bàn phím nằm trong tiêu chí 17 (bài học G2c bước 9).
- [ ] **Thiếu, hỏi QA/PO: "đổi thư mục dữ liệu".** Spec mục 1 liệt kê "thư mục dữ liệu" ở trang Lưu trữ và mục 5 nói mục này "hỏi xác nhận", nhưng plan mục 7 chỉ hiện đường dẫn, không cho đổi. Spec và plan lệch nhau. Đề xuất: **không làm đổi thư mục ở G5a** (đổi thư mục dữ liệu kéo theo chép hay di chuyển workflow, khóa, `actions.jsonl` và khởi động lại; là một việc riêng, rủi ro mất dữ liệu); sửa spec: trang chỉ hiện đường dẫn và nút "Mở thư mục"; chuyển "đổi thư mục dữ liệu" sang thẻ sau G5a.
- [ ] **Thiếu, hỏi QA/PO: xóa model có khóa đã lưu thì sao?** Khóa nằm ở Credential Manager theo `model:<mã>`. Xóa model mà không xóa khóa để lại khóa mồ côi; xóa khóa cùng lúc thì hoàn tác xóa model mất khóa. Đề xuất: **xóa model xóa luôn khóa đã lưu** (không để bí mật mồ côi trong máy); hoàn tác khôi phục model nhưng báo "Chưa có khóa, nhập lại"; hộp xác nhận xóa model nói rõ "khóa đã lưu cũng bị xóa". Mã model không đổi được (`update_model` khớp theo mã), nên tên khóa ổn định.
- [ ] **Thiếu, hỏi QA/PO: danh sách múi giờ ở trang.** Spec chỉ ghi "múi giờ". Đề xuất: ô chọn gồm "Theo máy" (mặc định), "UTC", "UTC+07:00 (Việt Nam)", "UTC+09:00 (Nhật Bản)", và một ô nhập lệch tay dạng `+HH:MM` hợp lệ từ −12:00 đến +14:00 cho nơi khác; nhập sai thì báo lỗi và không lưu.
- [ ] **Thiếu, hỏi QA/PO: "cũ hơn N ngày" tính từ lúc nào?** Spec nói "dữ liệu job xong cũ hơn 30 ngày". Đề xuất: tính từ **sự kiện cuối của job** trong `runs/<job>/events.jsonl` (không dùng ngày sửa file, vì sao chép hay đồng bộ làm đổi ngày); job không còn trong hàng đợi nào và có sự kiện cuối cũ hơn ngưỡng thì dọn; job không có `events.jsonl` thì không dọn (không biết tuổi).
- [ ] **Thiếu, hỏi QA/PO: dọn khi engine đang chạy.** Spec chưa nói workflow đang chạy có bị dọn không. Đề xuất: **cho dọn nhưng chỉ job đã xong và quá hạn** (job còn trong hàng đợi hay đang chạy luôn được giữ, kiểm lại ngay trước khi xóa); hộp xác nhận ghi số workflow đang chạy bị quét để người dùng biết.
- [ ] **Thiếu, hỏi QA/PO: máy không có Credential Manager hoặc bị chặn.** Plan nói báo lỗi và không lưu đâu khác. Đề xuất: giữ nguyên (không có đường thoái ra file), ghi vào spec để QA không kỳ vọng lưu khóa ra file; khi đó người dùng dùng biến môi trường như G4.

Sáu mục chưa tick **không chặn bước 5**; nếu PO không có ý khác thì áp dụng đề xuất và ghi vào `spec.md` mục "Bổ sung từ checklist" (đã làm ở cùng PR).
