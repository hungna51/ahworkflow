# Checklist G7 (bước 4)

Soát `spec.md` và `plan.md` đủ và rõ chưa. Soát bởi AI ngày 2026-12-15. Mục ghi "thiếu, đã chốt" là chỗ soát ra và đã sửa: spec thêm mục F (điều 36 đến 52), plan thêm K16 đến K19.

- [x] Làm gì nói rõ được: plugin khai `[listen]`; engine giữ một tiến trình nghe cho mỗi plugin mỗi workflow; plugin tạo job, giữ job đứng chờ, và bị giới hạn số job chạy cùng lúc; chín loại dòng JSON.
- [x] Sáu câu hỏi của spec đều đã chốt (PO duyệt 15/12/2026) và có chỗ ở plan.
- [x] Không có phần giả: không tự khởi chạy lại tiến trình, không hộp cát, không module chờ có thời hạn; cả ba ghi ở "Ngoài phạm vi".
- [x] Mỗi điều đo được: đếm tiến trình con, đếm job, đọc dòng plugin giả nhận được (`received.jsonl`), trạng thái module, số job đang chạy so với giới hạn.
- [x] Quyết định cũ bị đảo có ghi rõ: G5 `spec.md` mục 11 và Q5. Việc ghi vào `docs/decisions.md` nằm ở PR 6.
- [x] **Thiếu, đã chốt với PO:** module nguồn không có cổng vào mà plugin không khai được ô cấu hình, nên không có chỗ đặt tham số. Thêm điều 36, 37, K16; PO chọn áp cho mọi module của plugin.
- [x] **Thiếu, đã chốt:** job bị hủy lúc tiến trình nghe không chạy thì plugin không bao giờ biết. Thêm dòng `ready` và luật "danh sách `wait` lúc khởi chạy là đầy đủ" (điều 43, K17).
- [x] **Thiếu, đã chốt:** `done` mất khi tiến trình nghe không chạy lúc job kết thúc; plugin dựa vào `done` để biết khi nào được tạo job mới cho cùng một việc. Thêm gửi lại ít nhất một lần (điều 44, 52, K18).
- [x] **Mâu thuẫn, đã sửa:** điều 10 nói module nguồn không có cổng vào, điều 15 cũ nói nó nhận job từ `ahw trigger` (vốn ghi vào cổng `text` và `file`). Điều 15 mới: từ chối; đường vào từ workflow khác thuộc spec riêng.
- [x] **Thiếu, đã chốt:** module của plugin thêm hoặc xóa lúc engine đang chạy (điều 38); nhật ký ở đâu, to bao nhiêu (39); module tự chạy lại khi tiến trình nghe chạy lại (40); dạng của `key` và đường dẫn tệp (41); dùng lại `key` (42); `resume` sai cổng (45); phạm vi của mã thoát 75 (46); giá trị hợp lệ của giới hạn (47); thứ tự khi trần đầy (48); plugin gửi job vô hạn (49); tắt plugin khi có job chờ (50); `ahw run` và `ahw step` (51).
- [x] Bí mật không lộ: nhật ký của tiến trình nghe được che như nhật ký module (điều 5, N5); `config` gửi cho module không gồm `env`.
- [x] Phần cũ không đổi: plugin không có `[listen]` chạy như trước (N4); `folder_watch`, `approval` giữ nguyên.
- [ ] **Chưa rõ, để lại cho bước 7:** chữ chính xác của các trạng thái mới trên giao diện (điều 30 đến 33). Spec nêu nội dung phải có, chưa nêu câu chữ; test giao diện sẽ khóa câu chữ.
- [ ] **Chưa rõ, để lại cho PR 1:** ô `command` và `timeout_s` có hiện ở bảng thuộc tính của module nguồn và module chờ không (K16). Phải xem bảng hiện vẽ gì cho module plugin.
- [ ] **Chưa kiểm được trước khi làm:** bốn điều ở mục 7 của plan.

## Lệch giữa spec và plan sau khi soát

Không còn. Plan mục 4 đã gán các điều 36 đến 52 vào từng PR; mọi điều từ 1 đến 52 đều thuộc một PR, trừ điều 28 đến 35 (PR 5) và 34 (plugin giả, PR 1).
