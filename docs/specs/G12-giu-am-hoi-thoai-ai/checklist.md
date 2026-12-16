# Checklist G12 (bước 4)

Soát `spec.md` và `plan.md` đủ và rõ chưa. Soát bởi AI ngày 16/12/2026, PO duyệt cùng ngày. Mục ghi "thiếu, đã chốt" là chỗ soát ra và đã sửa vào spec (điều 50 đến 57, sửa điều 34 và 44).

- [x] Làm gì nói rõ được: module `ai` giữ hội thoại theo khóa trong một thời gian, job sau cùng khóa nối tiếp; xin đệm và tính đúng tiền đọc/ghi đệm; ping giữ ấm có trần; model `cli` nối tiếp phiên; một module dựng sẵn kết thúc hội thoại khi đơn xong.
- [x] Mọi câu hỏi của spec đã chốt (PO, 16/12/2026): chín quyết định, ba câu "Chốt thêm", bốn câu Q1 đến Q4 của plan.
- [x] Không có phần giả: không tự bật giữ ấm, không hộp cảnh báo, không mã hóa, không chia hội thoại giữa module; đều ở "Ngoài phạm vi".
- [x] Mỗi điều đo được bằng model giả và đồng hồ giả (N11): yêu cầu gửi model so nguyên văn, tệp trong `state/conversations`, dòng nhật ký, số tiền trong tab Chi phí.
- [x] Phần cũ không đổi: chưa bật thì yêu cầu gửi model y như trước (N2); các kiểu test đã khóa dựng trực tiếp không thêm trường (plan mục 1); `ai.ping` giữ nguyên (N5); trợ lý nổi không đổi (N10).
- [x] Bí mật không lộ: che trước khi ghi hội thoại (điều 22, K16); nhật ký ping không có nội dung lời nhắc (điều 39).
- [x] **Mâu thuẫn, đã sửa:** điều 34 ghi trần cố định 0,5 USD, plan Q1 (PO duyệt) đổi sang trần hòa vốn cộng trần tuyệt đối. Sửa điều 34, thêm điều 50, 51.
- [x] **Mâu thuẫn, đã sửa:** điều 44 bắt chờ đo trước khi ping CLI; PO đã bỏ đo. Sửa điều 44: ping theo K14, lưới an toàn là điều 34.
- [x] **Thiếu, đã chốt:** "Chốt thêm" 1 và Q2, Q3 của plan chưa có điều trong "Phạm vi". Thêm điều 52 đến 54 (module "Kết thúc hội thoại").
- [x] **Thiếu, đã chốt:** chạy lại một job mà lượt của nó đã được lưu (plan K3). Thêm điều 55.
- [x] **Thiếu, đã chốt:** điều 13 chưa nói đổi tùy chọn của model (mới có từ PR #466) có làm bắt đầu mới không. Thêm điều 56: không.
- [x] **Thiếu, đã chốt:** `max_tokens: 0` không nhận thinking, mà PR #466 thêm mức suy luận cho model. Thêm điều 57.
- [ ] **Chưa rõ, để lại cho bước 7:** câu chữ của các nhãn mới (Giữ hội thoại, Khóa hội thoại, Giữ trong, Giữ ấm, các lý do dừng, dòng gợi ý của điều 47).
- [ ] **Chưa kiểm được trước khi làm (PO bỏ đo):** `--resume` của CLI có cần cùng thư mục làm việc không (mỗi job một thư mục riêng; không nối được thì điều 41 cho chạy phiên mới); ping CLI bằng `--fork-session` có làm mới đệm không (không thì điều 34 dừng sau một ping); `max_tokens: 0` với `anthropic-version` đang dùng (không nhận thì lùi về `max_tokens: 1`, plan mục 5).
- [ ] **Chưa rõ, để lại cho PR 2:** model OpenAI cũ hơn GPT-5.6 và endpoint tương thích khác không có hệ số giá đệm chính thức cụ thể; để trống thì bằng giá nhập (điều 27).

## Lệch giữa spec và plan sau khi soát

Không còn. Điều 1 đến 57 đều có chỗ trong plan mục 4:
- PR 1: điều 1 đến 23, 55, 56.
- PR 2: điều 24 đến 29.
- PR 3: điều 30 đến 39, 50, 51, 57.
- PR 4: điều 40 đến 44.
- PR 5: điều 45 đến 49, 52 đến 54.
