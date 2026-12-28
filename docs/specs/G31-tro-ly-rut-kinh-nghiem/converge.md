# G31: so mã với spec

## Đợt 1: tìm lại chat cũ

Nhánh `feat/g31-tim-chat`.

| Điều trong spec | Chỗ làm | Chứng minh |
|---|---|---|
| 21, tìm trong mọi chat và phiên đơn | `assistant/search.rs`, công cụ `chat_search`, một câu dặn trong `claude_turn.rs` | `g31_21_…` |
| 22, lời người dùng, lời Trợ lý, tóm tắt; bỏ dấu; mã đơn; khoảng ngày | `search::search`, `Query` | `g31_22_…` (3 test), `g31_21_…` |
| 23, tên chat, mã đơn, ngày giờ, đoạn chữ | `Hit`, `around` | `g31_23_…`, `g31_24_the_tool_…` |
| 24, liên kết mở đúng chỗ; chat đã xóa không ra | `search::link`, `Target::Chat`, `OpenAt`, `find::jump` | `g31_24_…` (4 test), thử trên app |
| 25, ô tìm ở danh sách chat | `assistant/find.rs` | `g31_25_…`, thử trên app |
| 26, nói rõ ngày; số liệu đọc lại từ nguồn | Mô tả của `chat_search`, câu dặn | Lời dặn, chưa có cách kiểm tự động |
| 27, 1.000 chat trong 2 giây | Đọc song song, bỏ qua dòng không phải lời nói | `g31_27_…` |
| Bảng mục 6: tìm chat, mở đúng chỗ | `viec.rs`: `chat_search`, `chats` với `line` | `g22_38_…`, `g31_24_a_chat_opens_…` |
