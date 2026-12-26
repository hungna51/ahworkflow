# G25: đối chiếu với spec

## Đợt 1

| Điểm trong spec | Chỗ làm | Test |
|---|---|---|
| Mục 5–7, 9–11. Khi nào hỏi | `claude/guard/danger.rs`, `gate.rs`, `server.rs`, `plain.rs`, `folders.rs`, `assistant/auto.rs` | `g25_hoi.rs`, `g19_auto_doc.rs` |
| Mục 8. Bỏ tệp vào Thùng rác | `assistant/app/shell.rs` | `g25_hoi.rs` |
| Mục 12–19. Skill cho phép gửi | `claude/guard/sends.rs`, `assistant/agent/claude_turn.rs` | `g25_hoi.rs` |
| Mục 21–22. Công cụ của plugin báo đúng lý do | `plugin.rs` và plugin Teams | `g25_hoi.rs`, test của plugin |

Phát lại 1.611 lệnh và lượt gọi công cụ thật trong nhật ký của Trợ lý: trước đây hiện 565 thẻ, nay 63. Trong 63 thẻ có 19 lần xóa tệp ngoài thư mục tạm và 25 lần gửi hoặc sửa trên Teams, SharePoint. Bản đếm không tính skill đang mở, nên khi dùng thật số thẻ gửi còn ít hơn.

## Đợt 2 và đợt 3

Hai đợt giao chung một PR vì cùng sửa chỗ giữ Claude Code chạy và hàng đợi tin nhắn.

| Điểm trong spec | Chỗ làm | Test |
|---|---|---|
| Mục 23. Tin nhắn chen giữa lượt | `assistant/inbox.rs`, `agent/claude_turn.rs`, `queue.rs` của app | `g25_chen.rs`, `g25_23_…` của app |
| Mục 24–25. Việc nền và nút dừng | `assistant/rest.rs`, `agent/claude_turn.rs`, `later.rs` của app | `g25_nen.rs`, `g25_24_…`, `g25_25_…` của app |
| Mục 26–27. Lịch hẹn | `assistant/schedule.rs`, công cụ `schedule`, `later.rs` của app | `g25_hen.rs`, `g25_26_…` của app |
| Mục 28. Việc nền và lịch theo cùng luật hỏi | cùng đường duyệt với lượt thường | `g25_hoi.rs` |
| Mục 29. Tắt Claude Code khi rảnh | tắt ngay khi hết lượt và hết việc nền, sớm hơn mốc 30 phút của spec | `g25_nen.rs` |
| Mục 30. Thoát AHW còn việc nền | `tray.rs`, `main.rs` | `g25_30_…` của app |
| Mục 31–34. Nhớ điều đã dạy | `assistant/rules.rs`, công cụ `rules` | `g25_nho.rs` |

Đã đo với Claude Code 2.1.358: bấm Dừng một câu trả lời thì việc nền vẫn chạy, nên app cũng giữ việc nền; muốn dừng việc nền thì bấm nút ở dòng của nó.

## Giới hạn đã biết

- 19 thẻ "chỗ chứa khóa" còn lại phần lớn là lệnh tìm tệp trên cả ổ đĩa hoặc cả thư mục người dùng. App hỏi vì thư mục đó có chỗ chứa khóa.
- Lệnh tải về rồi chạy ngay (`curl … | bash`) không hỏi, theo mục 6 của spec.
- App đọc chữ của lệnh và của tệp mã mà lệnh chạy, không theo dõi việc lệnh thật sự làm. Đường dẫn hoặc lệnh ghép lúc chạy thì không thấy. Đây là rào tránh làm nhầm, không phải rào chống phá.
- Việc nền đang chờ người dùng trả lời thẻ thì tin nhắn mới của chat đó cũng chờ theo. Nút dừng việc nền vẫn bấm được.
- Đổi model, chế độ hoặc thư mục lúc còn việc nền thì tin nhắn chờ việc nền xong, và app nói rõ lý do.
- Lịch hẹn tới giờ mà chat đang bận thì chờ tới khi chat rảnh; lỡ nhiều lần thì chạy một lần.
