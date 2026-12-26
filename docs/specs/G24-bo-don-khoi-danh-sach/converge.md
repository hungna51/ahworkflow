# G24: đối chiếu với spec

| Điểm trong spec | Chỗ làm | Test |
|---|---|---|
| Mục 4–6. Dòng nào có ⋯ và mục nào trong menu | `quy_trinh/bo.rs` | G24-06 |
| Mục 6a–6c. Thứ tự chữ, cụm nút, dòng báo kết quả | `quy_trinh/don.rs`, `bo.rs`, `quy_trinh.css` | G24-06, xem app |
| Mục 7–11. Bỏ đơn, hỏi khi có thứ mất, việc mới thì hiện lại | `order_ai/hub.rs`, `now.rs`, `donai/board.rs` | G24-03, 05, 06 |
| Mục 12–15. Ghi Đã hoàn thành lên Lists | `donai/teams.rs`, `order_sync.rs`, `order_ai/service.rs` | G24-01, 02, 06 |
| Mục 16–19. Tự bỏ đơn đã xong | `order_ai/service.rs`, `now.rs` | G24-04 |
| Mục 6 của spec. Công cụ của trợ lý | `assistant/app/`, `order_ai/mod.rs`, `quy_trinh/nho.rs` | G24-07 |

## Đã thử ngoài test

- App thật trên AI-OFT với đơn giả và plugin Teams giả: bỏ từng loại dòng, đánh dấu hoàn thành, Lists báo lỗi, Lists không đọc được, trạng thái bị người khác đổi khi hộp hỏi đang mở, tắt mở lại app, bàn phím trong menu và hộp hỏi. Lần thử này tìm ra lỗi việc bỏ đơn bị hủy theo hộp hỏi; đã sửa.
- Giao diện tối, sáng và bề rộng 375px: xem trên trang do app thật vẽ ra, mở bằng trình duyệt. AI-OFT lúc thử không có ai đăng nhập nên không chụp được cửa sổ.
- Ghi thật lên Lists ở đơn 132307 bằng đúng lệnh plugin mà AHW gọi, đọc lại đúng, rồi trả về trạng thái cũ.

## Giới hạn đã biết

- Đơn được bỏ mang tình trạng "Đã dừng". AHW thôi nhắc và thôi chờ trả lời cho đơn đó tới khi có việc mới.
- Dòng "Khớp điều kiện" của đơn đã xong trên Lists không tự mất, vì điều kiện có thể nhắm vào đúng các đơn đó.
- Người khác thêm trạng thái trong khoảnh khắc giữa lúc AHW đọc lại và lúc ghi thì trạng thái đó bị mất.
- Lỗi "việc bị hủy theo hộp hỏi" không có test tự động: phần test giao diện không chạy được việc nền.
