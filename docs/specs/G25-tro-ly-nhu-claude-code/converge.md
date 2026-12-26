# G25: đối chiếu với spec

## Đợt 1

| Điểm trong spec | Chỗ làm | Test |
|---|---|---|
| Mục 5–7, 9–11. Khi nào hỏi | `claude/guard/danger.rs`, `plain.rs`, `folders.rs`, `assistant/auto.rs` | `g25_hoi.rs`, `g19_auto_doc.rs` |
| Mục 8. Bỏ tệp vào Thùng rác | `assistant/app/shell.rs` | `g25_hoi.rs` |
| Mục 12–19. Skill cho phép gửi | `claude/guard/sends.rs`, `assistant/agent/claude_turn.rs` | `g25_hoi.rs` |
| Mục 21–22. Công cụ của plugin báo đúng lý do | `plugin.rs` và plugin Teams | `g25_hoi.rs`, test của plugin |

Phát lại 1.611 lệnh và lượt gọi công cụ thật trong nhật ký của Trợ lý: trước đây hiện 565 thẻ, nay 48. Trong 48 thẻ có 16 lần xóa tệp ngoài thư mục tạm và 13 lần gửi hoặc sửa trên Teams. Bản đếm không tính skill đang mở, nên khi dùng thật số thẻ gửi còn ít hơn.

## Giới hạn đã biết

- 16 thẻ "chỗ chứa khóa" còn lại phần lớn là lệnh tìm tệp trên cả ổ đĩa hoặc cả thư mục người dùng. App hỏi vì thư mục đó có chỗ chứa khóa.
- Lệnh tải về rồi chạy ngay (`curl … | bash`) không hỏi, theo mục 6 của spec.
