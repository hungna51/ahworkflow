# G31: Kế hoạch

Spec: `spec.md`, PO duyệt ngày 28/12/2026. Mã xem ở `C:\dev\ahworkflow`, commit `0995005`.

G28 đã gộp vào `main` lúc 18:37 ngày 28/12/2026, commit `7b96bd9`. Kế hoạch dưới đây đã soát lại trên commit đó, chỗ khác bản đầu ghi ở mục 6.

## 1. Cách làm

### Đợt 1: tìm lại chat cũ

| Chỗ | Làm gì |
|---|---|
| `ahw-core/src/assistant/search.rs` (mới) | Đọc các tệp `events.jsonl`, trả kết quả. Dùng lại `plugin_kho::loose` để bỏ dấu và hoa thường |
| Nguồn đọc | Chat Trợ lý: `assistant/sessions/`. Phiên đơn: `donai/chats/<plugin>/<nguồn>/<id>/assistant/sessions/` |
| Dòng được tìm | `User`, `Assistant`, `Summary`. Không tìm `ToolResult`: dài và phần lớn là dữ liệu máy |
| `assistant/tools.rs` | Công cụ `chat_search`, mức `Read`, đối số `query`, `order`, `from`, `to`; tối đa 20 kết quả |
| `ahw-app/src/assistant/panel.rs` | Ô tìm ở danh sách chat; mở chat rồi cuộn tới dòng khớp. Phiên đơn thì mở thẻ AI của đơn |
| Lời dặn của Trợ lý | Một câu: người dùng nhắc việc cũ thì gọi `chat_search`; số liệu đọc lại từ nguồn |

- Đọc thẳng tệp mỗi lần tìm, không lập chỉ mục. Test 1.000 chat phải dưới 2 giây; không đạt mới thêm chỉ mục.
- Dòng hỏng trong một tệp thì bỏ dòng đó, không bỏ cả chat. `SessionLog::events` hiện bỏ cả tệp, nên phần tìm đọc từng dòng riêng.

### Đợt 2: tự rút kinh nghiệm

| Chỗ | Làm gì |
|---|---|
| `ahw-core/src/bai_hoc/` (mới) | Gom bằng chứng, gọi Claude, kiểm đề nghị, lưu hàng chờ `assistant/bai-hoc.json` |
| Lúc chạy | `Outbox` ghi `Submit` thành công thì xếp hàng. Có người sửa hay không: có lần gửi check thứ hai, hoặc có tin của người check sau lần gửi check đầu |
| `ahw-app/src/bai_hoc.rs` (mới) | Danh sách chờ duyệt, ba nút |
| Ghi skill | `Skill::save` đang có: giữ bản cũ, chặn khi skill đã đổi |
| Ghi quy tắc | `assistant/rules.rs` đang có |
| Ghi quy chuẩn của khách | Công cụ kho đang có. Người dùng bấm Nhận thì app gọi, kèm bằng chứng |

- **Phiên rút kinh nghiệm không có công cụ nào.** App gom sẵn chat, tin Teams và nội dung skill vào một lời nhắn, Claude chỉ trả về JSON. Chặt hơn "phiên chỉ đọc" trong spec điều 9 và ít mã hơn: không có công cụ thì tin Teams có cài lệnh cũng không làm được gì.
- Cờ dòng lệnh, đã thấy trong `claude --help` bản 2.1.317: `--tools ""`, `--strict-mcp-config`, `--json-schema`, `--no-session-persistence`. Test phải xác nhận phiên thật không có công cụ.
- App tự kiểm từng đề nghị trước khi đưa vào hàng chờ:
  - Đoạn trích phải có thật trong chat hoặc tin Teams.
  - Đoạn cũ phải khớp đúng một chỗ trong skill (`skill::apply`).
  - Không đụng khối đầu của `SKILL.md`, nơi có `gui-khong-hoi`.
  - Không trùng bài đã bỏ.
- Bằng chứng dài thì cắt: giữ mọi tin Teams sau lần gửi check đầu, rồi tới lời người dùng, rồi phần còn lại của chat.

### Đợt 3: làm tới khi đạt

| Chỗ | Làm gì |
|---|---|
| `ahw-core/src/assistant/muc_tieu.rs` (mới) | Mục tiêu của một chat, đếm lượt, điều kiện dừng; lưu cạnh chat |
| Hết lượt | Nơi chat kết thúc một lượt thì gọi bước kiểm, chưa đạt thì gửi lượt tiếp như việc hẹn giờ của G25 |
| Kiểm bằng lệnh | Chạy qua đúng lớp rào lệnh hiện có, có thời hạn |
| Kiểm bằng AI | Lời gọi không công cụ như đợt 2, trả `dat`, `thieu`, `bang_chung` |
| Tệp dùng để kiểm | Lấy mã băm lúc Bắt đầu. Khác mã băm thì dừng và báo |

## 2. Quyết định nhỏ

| Câu hỏi | Chọn |
|---|---|
| Người check là ai | Người trong cột Người check của đơn; trống thì mọi người trừ tài khoản AI |
| Đơn mở lại sau khi nộp | Lần nộp sau tính là một lần rút kinh nghiệm mới |
| Hết hạn mức Claude lúc rút kinh nghiệm | Để lại hàng chờ, chạy khi có hạn mức. Quá 7 ngày thì bỏ |
| Hai lượt không tiến thêm | Bước kiểm trả đúng cùng danh sách còn thiếu hai lần liền |
| Bài học bị bỏ | Nhớ bằng skill và đoạn cũ, không nhớ bằng câu chữ của bài học |

Không có câu nào phải hỏi lại PO.

## 3. Việc

Mỗi đợt một nhánh, một PR, theo đúng thứ tự.

**Đợt 1**
1. Test tìm chat: bỏ dấu, mã đơn, ngày, dòng hỏng, chat đã xóa, 1.000 chat. Khóa lại.
2. `search.rs` và công cụ `chat_search`, thêm vào bảng việc của G22.
3. Ô tìm, mở đúng chỗ.
4. Thử trong app: hai nền, 375px.

**Đợt 2**

5. Test: khi nào chạy và không chạy, kiểm đề nghị, trích dẫn giả bị loại, tin Teams có cài lệnh, khối đầu skill, nhận, hoàn tác, bỏ. Khóa lại.
6. Gom bằng chứng và hàng chờ.
7. Lời gọi không công cụ, lời dặn, đo token.
8. Trang duyệt, chuông, phần Cài đặt.
9. Chạy trên 5 đơn có sửa và 3 đơn không sửa, gửi PO chấm.

**Đợt 3**

10. Test: đạt ở lượt 3, không thể đạt, sửa tệp kiểm, cần người dùng, tắt mở lại. Khóa lại.
11. `muc_tieu.rs` và thẻ mục tiêu.
12. Nối vào cuối lượt chat, dòng "Lượt 3/10".
13. Thử trong app.

## 4. Soát khớp spec

| Điều | Việc |
|---|---|
| 4 tới 7 | 5, 6 |
| 8 tới 10 | 6, 7. Điều 9 làm chặt hơn: không có công cụ nào |
| 11 tới 14 | 5, 7 |
| 15 tới 20 | 5, 8 |
| 21 tới 24, 26, 27 | 1, 2, 3 |
| 25 | 3 |
| 28, 29 | 11 |
| 30 tới 35 | 10, 11, 12 |
| 36, 37 | 8, 11 |
| Bảng mục 6 | 2, 8, 11 |
| Mục 9 | 4, 9, 13 |

Mọi điều đều có việc và có cách kiểm.

## 5. Rủi ro

- **Trùng chỗ với Lịch.** Cả hai sửa bảng công cụ của Trợ lý, `strings.rs`, `main.rs`. Vì vậy phải chờ G28 gộp.
- **Trang Cài đặt (G29) chưa duyệt.** Phần Cài đặt của G31 làm trên trang hiện có trước; G29 làm xong thì chuyển theo.
- **Người check không ghi lý do.** Khi đó phiên chỉ thấy bản vẽ đổi mà không biết vì sao, nên phải trả về không có đề nghị.

## 6. Khớp với `main` mới (28/12/2026, commit `7b96bd9`)

| Bản đầu viết | Trên `main` thấy | Làm thế nào |
|---|---|---|
| Viết mới lời gọi Claude không công cụ, dùng `--json-schema` | `quy_trinh::tro_ly::ClaudeOnce` đã là "một câu hỏi, một câu trả lời JSON, không công cụ" | Dùng lại. Thêm `Ask::asked` trả kèm số token, và hằng `NO_TOOLS` để test soi cờ. Không cần `--json-schema` |
| Mở chat rồi cuộn tới dòng khớp | Trả lời của Trợ lý đã vẽ liên kết bấm được | Liên kết dạng `ahw:chat/<mã chat>/<dòng>`, dùng cho cả chat và phiên đơn |
| Mã đơn của phiên đơn | Thư mục phiên đơn có thể đã đổi tên cho hợp lệ | Tra ngược qua sổ nhận đơn và bảng đơn; không có thì lấy mã trong lệnh `/skill <mã>` |
| `Outbox` ghi `Submit` thành công thì xếp hàng | Có hai chỗ nộp đi qua `Outbox` | Không sửa `Outbox`: luồng nền đọc sổ gửi, lần nộp nào chưa xét thì xếp hàng |
| Có tin của người check sau lần gửi check đầu | Người check nào cũng nhắn "OK" | Tin chỉ có chữ đồng ý, cảm ơn thì không tính là sửa |
| Ghi quy chuẩn của khách bằng công cụ kho | AHW là khung chung, phần riêng của một nghề nằm ở plugin | Plugin khai báo bảng `[[lesson]]` trong `plugin.toml`: chỗ ghi tên gì, nhận loại nào, gọi công cụ nào, điền những gì. AHW chỉ điền và gọi. Chưa có tên người dùng máy thì báo, chưa ghi |
| Mục tiêu lưu cạnh chat | Lịch hẹn G25 lưu một tệp cho mọi chat | Một tệp `assistant/muc-tieu.json` |
| Tệp kiểm khác mã băm thì dừng | Có rào trước mỗi công cụ của Claude Code | Vừa chặn sửa ngay ở rào, vừa đối chiếu mã băm sau mỗi lượt |

**Việc 9 thiếu dữ liệu trên máy này.** Ngày 28/12/2026, thư mục dữ liệu AHW không có phiên đơn nào (`donai/chats`) và không có chat nào của Trợ lý. Cần bản sao thư mục dữ liệu từ máy đã làm đơn thật.
