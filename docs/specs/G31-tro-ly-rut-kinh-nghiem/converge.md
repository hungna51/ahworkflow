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
| 26, nói rõ ngày; số liệu đọc lại từ nguồn | Mô tả của `chat_search`, câu dặn | Lời dặn; AI thật có nói ngày và kèm liên kết |
| 27, 1.000 chat trong 2 giây | Đọc song song, bỏ qua dòng không phải lời nói | `g31_27_…` |
| Bảng mục 6: tìm chat, mở đúng chỗ | `viec.rs`: `chat_search`, `chats` với `line` | `g22_38_…`, `g31_24_a_chat_opens_…` |

### Thử với AI thật (29/12/2026)

Claude Code 2.1.358, chat dùng Sonnet, bản debug, dữ liệu dựng sẵn. Token gồm cả phần đọc lại từ bộ đệm.

| Câu hỏi | Kết quả | Token | USD |
|---|---|---|---|
| Hỏi việc đã chốt trong một chat 20 ngày trước, bằng lời thường | Tự gọi `chat_search`, trả lời đúng, nói ngày và kèm liên kết; bấm thì mở đúng dòng | 250.571 | 0,168 |
| Hỏi lời dặn trong phiên của một đơn | Tìm theo mã đơn, trích đúng lời người dùng | 144.424 | 0,143 |
| Hỏi chuyện chưa từng bàn | Nói thẳng là không tìm thấy, đã tìm chữ gì, không bịa | 204.504 | 0,146 |
| Hỏi lại câu đầu sau khi sửa | Đúng, chỉ tìm một lần | 128.359 | 0,104 |

Lỗi tìm ra và đã sửa: kết quả tìm chỉ có câu hỏi cũ, không kèm câu trả lời, nên AI phải tìm vòng thêm hai lần. Giờ có thêm `reply` (`g31_23_a_question_comes_with_what_was_answered`).

### Thử trên app (bản debug, dữ liệu giả, Claude giả và Teams giả)

| Nghiệm thu | Kết quả |
|---|---|
| Gõ không dấu | Đạt. Ra cả chat của Trợ lý lẫn phiên đơn, mỗi dòng có tên, ngày giờ, ai nói, đoạn chữ |
| Tìm theo mã đơn, theo ngày | Đạt |
| Bấm mở đúng chỗ | Đạt, cả chat của Trợ lý lẫn cửa sổ đơn ở thẻ AI |
| Trợ lý gọi `chat_search` qua giao thức của Claude Code, lọc theo mã đơn | Đạt với cả Claude giả và AI thật |
| Bấm liên kết trong câu trả lời | Đạt |
| Không tìm thấy, Esc, mở lại ô tìm | Đạt |
| Nền tối 1280x800, nền sáng 1280x800, nền sáng 375x700 | Đạt, không tràn ngang |
| Nền tối 375x700 | Chưa chụp |
| Liên kết tới chat đã xóa | Đạt: chuông báo "Chat này không còn trên máy" |
