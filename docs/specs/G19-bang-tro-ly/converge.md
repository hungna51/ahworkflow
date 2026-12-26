# G19 bước 9: converge

So `spec.md` với code và test trên `main` sau khi gộp ba đợt, kèm phần bù ở nhánh này.

## Cách đọc

- Mã `G19-xx` là tên test `g19_xx_…`. Test chạy bằng tiến trình Claude Code giả và plugin Teams giả.
- **Chỉ test** nghĩa là chưa thử trên app thật.
- **Claude thật** nghĩa là đã thử, ghi trong `chay-thu-dot-2.md`.
- **Teams thật**: đã thử một phần trên đơn thử, ghi ở mục "Chạy thật trên đơn thử". Dòng nào trong bảng đợt 3 không được nhắc ở đó thì vẫn chỉ có test.
- Đường dẫn viết tắt: `core/` là `crates/ahw-core/src/`, `app/` là `crates/ahw-app/src/`.

## Đợt 1

| Mục spec | Chỗ code/test chứng minh | Còn thiếu gì |
|---|---|---|
| 1. Nút ✦ giữa Tệp và chuông, có tên đọc được | `app/shell.rs`, `app/main.rs`; G19-11 | Chỉ test |
| 2. Bấm để ẩn/hiện, sáng khi hiện | G19-11 | Chỉ test |
| 3. Chấm kèm số cuộc chạy, dấu `!` khi chờ | G19-11, G19-14 | Chỉ test |
| 4. Bỏ bong bóng, đổi tên công tắc | G19-19, G19-01 | Không |
| 5, 6. Cột phải đẩy nội dung, bảng Tệp bên trái | `app/shell.rs`; G19-12 (shell) | Chỉ test cấu trúc, chưa chụp app thật |
| 7. Kéo mép hoặc phím mũi tên, tối thiểu 320, đầu 420 | `app/shell.rs`; G19-12, G19-01 | Kéo bằng chuột chỉ kiểm phần tính độ rộng |
| 8. Nhớ ẩn/hiện và độ rộng | G19-01, G19-12 | Không |
| 9. Dưới 640px chiếm chỗ trang, không tràn ở 375px | G19-13 | Chỉ kiểm lớp CSS, chưa xem cửa sổ 375px thật |
| 10. Bảng ẩn: `!` và dòng ở chuông, không tự bật | G19-14 | Chỉ test |
| 11. Đầu bảng: tên, lịch sử, chat mới, đóng | `app/assistant.rs` | Không |
| 12. Dòng thời gian, mục thu gọn | `app/assistant/timeline.rs`; test trợ lý cũ, G19-44 | Chưa so với ảnh mẫu |
| 13. Thẻ câu hỏi | `app/assistant/question.rs`, `core/assistant/ask.rs`; G19-02 đến 05, G19-15 | Claude thật: đạt |
| 13a. Hình trong câu hỏi | `core/assistant`, `app/assistant/picture.rs`; G19-51 đến 58, 65, 66, 98 | Claude thật: ảnh PNG đạt. Trang PDF và hình SVG mới chỉ test. Việc "câu về bản vẽ phải có hình" là lời dặn model, app không ép được |
| 14. Thẻ xin phép | G19-24, G19-9b | Claude thật: đạt |
| 15. Ô nhập, Enter, hàng nút | `app/assistant/composer.rs`; G19-17 | Dán ảnh bằng Ctrl+V chạy JavaScript, chưa có test và chưa thử tay |
| 16. Gửi khi đang chạy, xếp hàng, bỏ được | G19-16 | Chỉ test |
| 17. Màu AHW, hai theme, không logo Claude | `app.css`, biến theme | Chưa xem app thật ở theme sáng và tối |
| 18. Giữ mọi việc trợ lý cũ | test `as*`, `ad*` trong `app/assistant.rs` và `ahw-core` | Không |
| 19. Câu hỏi, hàng đợi, đính kèm, `@`, `/`, chi phí | G19-06, 16, 17, 18 | Chỉ test |
| 20. Model AHW không có chế độ quyền và diff | `app/assistant/claude_ui.rs` (chỉ hiện khi là Claude); G19-41, 42 | Không |

## Đợt 2

| Mục spec | Chỗ code/test chứng minh | Còn thiếu gì |
|---|---|---|
| 21. Hai nhóm model | G19-41 | Không |
| 22. Dùng Claude Code đã cài, không đụng đăng nhập | `core/claude/cli.rs`; G19-46 | Bản cài qua npm (`claude.cmd`) chưa thử |
| 23. Claude Code có công cụ AHW | `core/claude`; G19-26 | Claude thật: đạt |
| 24. Bản nháp, việc không hoàn tác luôn hỏi | `core/claude/guard.rs`; G19-27, 29 | Gộp bản nháp do Claude tạo chưa thử trên app thật |
| 25. Danh sách thư mục, ra ngoài thì hỏi | G19-43, 29, 30; Auto chỉ đọc: `g19_auto_doc.rs`, G19-236 đến 239 | Chat ở bảng chính tự có thư mục workflow đang mở, **chưa** tự thêm thư mục "đơn đang làm" (đơn chỉ có phiên riêng với thư mục của nó). Đường dẫn trong lệnh shell chỉ bắt được dạng rõ |
| 26. Bốn chế độ quyền, đầu là Auto, nhớ lựa chọn | G19-42, 37 | Claude thật: đạt |
| 27. Chọn model và mức suy nghĩ | G19-21, 42 | Không |
| 28. Đính kèm, `@`, `/`, diff, chi phí, hạn mức | G19-30, 32, 33, 44, 47, 49 | Cảnh báo hạn mức thật chưa gặp |
| 29. Hộp nhắc khi đổi bộ máy | G19-34, 45 | Chỉ test |
| 30. Lịch sử chung, có nhãn, mở lại chat tiếp | G19-22, 49; chờ việc chạy nền: G19-241, 242 | Không |
| Chạy thử trước đợt 2 | `chay-thu-dot-2.md` điểm 1 đến 11 đạt | Điểm 12 chưa thử. agy mới thử bằng dòng lệnh |

## Đợt 3

Kết quả chạy thật ở mục dưới. Phiên đơn chạy skill `ohta-lamdon` thật thì **chưa xong đơn nào**.

| Mục spec | Chỗ code/test chứng minh | Còn thiếu gì |
|---|---|---|
| 31. Thẻ AI là khung chat của phiên, giao diện như bảng chính | `app/order_ai/`; G19-100, 103 | Theo mẫu PO duyệt (`DonHang`): ô nhập chỉ có chữ và nút Gửi, app làm đúng vậy. Không có đính kèm, dán ảnh, `@`, `/`, chọn model, chi phí như bảng chính; muốn thêm thì cần PO chốt |
| 32. Bỏ phần chạy workflow khỏi thẻ AI | G19-100 | Không |
| 33. Nút Làm đơn, PO gõ thêm được | G19-100, 106 | Không |
| 34. Chat Điều phối ghim | `core/donai/coordinator.rs`; G19-136, 144 | Chỉ test |
| 35. Giao đơn, hiểu tin, xem tình trạng, bấm mở đơn | G19-125, 126, 135 | Bấm dòng để mở cửa sổ đơn chỉ kiểm phần gọi, chưa bấm thật |
| 36. Phiên đơn tự gửi | G19-92 | Không |
| 37. Ba đường nhận đơn | G19-100, 115, 119, 126, 130 | Chỉ plugin giả |
| 38. Tin tag không có lệnh | G19-80, 121 | Không |
| 39. Tin không tag không chạy AI | G19-79; phiên đọc bằng `doc_chuoi` | Không |
| 40. Danh sách người được phép | `app/donai_settings.rs`; G19-114, 129 | Tìm người trong kênh chưa thử Teams thật |
| 41. Người ngoài danh sách | G19-117, 134 | Không |
| 42. Lệnh nhanh, bảng trong Cài đặt | `core/donai/intake.rs`; G19-80, 129, 133 | Không |
| 43. Tin nhắn là dữ liệu | G19-80, 139 | Việc "không làm và báo PO" là lời dặn model, app chỉ chặn lần gửi qua cổng |
| 44. Vòng làm, gửi check, sửa, nộp | G19-92, 121, 130 | Tải tệp đính kèm trong tin mới (`fetch_message_file`) chưa có test riêng. CAP do skill lo, chưa chạy thật |
| 45. Quyền theo độ khó, sửa được | `core/donai` (`gate`); G19-71, 72, 76, 133 | Không |
| 46. Hỏi PO, gửi người phụ trách | G19-97, 99, 105 | Không |
| 46a–46d. Phiên gửi câu hỏi, tag người phụ trách, thêm trạng thái | G19-228 đến 234 | Không |
| 47. Chỗ tự quyết ghi vào tin check | lời dặn trong `core/donai/tools.rs`; G19-97 | Chỉ là lời dặn model, app không kiểm tin |
| 48. Thẻ duyệt không hết hạn | `core/donai/outbox.rs`; G19-74, 101 | Không |
| 49. Một cổng gửi | `Permit`; G19-84, 92, 109, 127 | Là lớp chặn lỗi: phiên chạy được lệnh trên máy nên mã cố ý vẫn đi vòng được (`plan-dot-3.md`) |
| 50. Ghi mỗi lần gửi, không gửi lần hai | G19-73, 77, 78, 91, 125 | Chưa thử lỗi mạng thật |
| 51. Tối đa 5 phiên | `core/donai/board.rs`; G19-82, 104 | Không |
| 52. Quá 3 vòng thì dừng, báo PO | G19-83, 96, 110, 151 | App ghi dòng ở chuông (bù ở bước này) |
| 53. Hết hạn mức thì chờ rồi làm tiếp | G19-128, 132, 143 | Chưa gặp hạn mức thật |
| 54. Công tắc mặc định tắt, nói rõ một máy | G19-86, 133 | Không |
| 55. Tắt: không tự nhận, mọi lần gửi chờ duyệt | G19-75, 113, 122 | Khi đang giữ ấm đơn chờ check, app vẫn **đọc** chuỗi tin của đơn đó dù công tắc tắt (điều 65). Không ghi, không nhận việc |
| 56. Bật: chỉ tính từ lúc bật, xử lý bù một lần | G19-116, 123, 124 | Không |
| 57. Chạy khi mở hoặc ở khay | luồng nền `app/order_ai/service.rs`; nút X chỉ ẩn cửa sổ (`app/main.rs`) | Chưa thử ở khay |
| 58. Chỉ gửi thật ở đơn thử | chưa gửi thật lần nào | **Chưa làm**: cần PO chỉ đơn thử |

## Chạy thật trên đơn thử

Người phụ trách chạy với Teams thật và Claude Code thật, trên một đơn thử, công tắc tắt.

| Việc đã thử | Kết quả |
|---|---|
| `gui_check` | Ra thẻ duyệt đúng người nhận, nội dung, tệp và cột |
| Trước khi bấm Gửi | Không có gì lên Teams |
| Bấm Gửi (điều 48, 50, 58) | Đúng một tin, đứng tên tài khoản AI; cột trạng thái đổi một lần |
| Đóng rồi mở lại app | Không gửi lại |
| Đơn chờ sau khi gửi check (điều 65) | Thẻ AI và Điều phối hiện giữ ấm |
| Bảng tình trạng | Đúng |
| Hai theme | Đạt |
| `tab nhan-viec` | Đọc 3 ngày dữ liệu thật, có tin tag và người giao, không lỗi |
| Chạy skill thật | **Kẹt**: đọc thư mục skill cũng hiện thẻ xin phép, không ai bấm thì đơn không xong |

### Sửa sau lần chạy này

| Việc | Chỗ code/test chứng minh | Còn thiếu gì |
|---|---|---|
| Cài đặt có **Thư mục phiên đơn được dùng**: chỉ đọc hoặc đọc và ghi, mặc định trống | `core/claude/guard/folders.rs`, `app/donai_settings.rs`; G19-152 đến 164, 166 | **Chưa chạy lại skill thật**. Hộp chọn thư mục chưa bấm thử. Chạy script nằm trong thư mục chỉ đọc vẫn hỏi |
| Phiên đơn được dặn: đơn đã nhận, tệp đã tải, không `--nhan-don`, chép gói check vào thư mục đơn | G19-163, G19-167 | Script nhận đơn bằng cách khác, không qua tham số `--nhan-don`, thì luật không thấy |
| Bấm Dừng khi thẻ xin phép đang mở không còn để lại "Đang chờ bạn" | G19-165 | Chỉ test |
| Bấm Làm đơn có đổi Người triển khai không | spec điều 37 chỉ yêu cầu mở phiên | Không đổi, không thêm đường ghi nào |

### Lần chạy skill thật sau khi có danh sách thư mục

Máy người phụ trách, Claude Code thật, công tắc tắt.

| Việc đã thử | Kết quả |
|---|---|
| Đọc thư mục skill và thư mục công cụ có tên chứa dấu cách | Không hỏi |
| `mkdir` và Write trong thư mục "đọc và ghi" có dấu cách | Không hỏi |
| Ghi vào thư mục "chỉ đọc" bằng Write và bằng `cp` | Cả hai hiện thẻ; từ chối thì không có tệp nào được ghi |
| Danh sách trong Cài đặt | Hiện và nạp được |
| Chạy skill thật | **Chưa xong**: 9 thẻ trong 4,5 phút, không script nào chạy vì `python` là lối tắt Store hỏng |

### Sửa sau lần chạy này

| Việc | Chỗ code/test chứng minh | Còn thiếu gì |
|---|---|---|
| Tìm Python chạy được, đặt đầu `PATH`, dặn phiên | `core/claude/python.rs`, `app/order_ai/hub.rs`; G19-191 đến 193, 196, 204 | **Chưa chạy lại skill thật**. Máy không cài Python thì phiên chỉ được báo là không có |
| Gọi `python.exe` đó bằng đường dẫn đầy đủ xét như `python` | `core/claude/guard/words.rs`; G19-194, 195 | Gọi qua `cmd /c`, khối `( )`/`{ }` thì xét như đường dẫn thường |
| Thẻ xin phép không ai trả lời thì tự từ chối sau 3 phút, gửi lý do cho Claude (spec 48a) | `core/assistant/agent/claude_turn.rs`; G19-198 đến 203 | Chỉ test |
| Lệnh tra chương trình không hỏi | `core/claude/guard/folders.rs`; G19-197, 205 | Chỉ test |

## Nóng, nguội và giữ ấm

| Mục spec | Chỗ code/test chứng minh | Còn thiếu gì |
|---|---|---|
| 59. Lửa hoặc băng kèm chữ, nét mảnh | `app/assistant/claude_ui.rs`; G19-47, 145, 150 | Bảng tình trạng được thêm icon ở bước này. Claude thật: "còn 60 phút" đạt |
| 60. Hiện ở bốn chỗ | G19-47 (đầu bảng, lịch sử), 145, 146 (thẻ AI), 150 (Điều phối) | Thẻ AI được bù ở bước này, chỉ test |
| 61. Thời hạn theo lượt cuối, đổi model thì nguội | `core/claude/warm.rs`; G19-35 | Không |
| 62. Dòng nhắc khi nguội | G19-47, 145 | Không |
| 63. Bấm icon để giải thích và bật Giữ ấm | G19-48, 145, 146 | Thẻ AI được bù ở bước này, chỉ test |
| 64. 8 giờ, 5 chat, điều kiện dừng | G19-36, 37, 48, 138 | Claude thật: tin giữ ấm sau 50 phút đạt. Đơn đang chạy một lượt rất dài vẫn có thể bị gửi tin giữ ấm |
| 65. Đơn chờ phản hồi tự giữ ấm, tắt được, có phản hồi hoặc xong thì dừng | `core/donai/status.rs`, `teams.rs` (`replied_since`), `app/order_ai/intake.rs`; G19-137, 147, 148, 149 | Trả lời không tag được bù ở bước này bằng `doc-chuoi` và `nhan-viec tai-khoan` có sẵn, không đổi plugin. Người gửi so theo **tên** tài khoản AI. Đọc mỗi 60 giây cho mỗi đơn đang chờ. Chỉ test |

## Nghiệm thu (mục 7)

| Dòng nghiệm thu | Trạng thái |
|---|---|
| Đợt 1: không bong bóng, ẩn/hiện, nhớ trạng thái | Có test |
| Đợt 1: bảng Tệp và trợ lý không che nhau | Có test cấu trúc |
| Đợt 1: thẻ 4 câu bằng chuột và phím | Có test |
| Đợt 1: hình trong câu hỏi, hình hỏng vẫn trả lời | Có test, Claude thật đạt với PNG |
| Đợt 1: bảng ẩn, chuông mở đúng chat | Có test |
| Đợt 1: mọi việc trợ lý cũ vẫn chạy | Có test |
| Đợt 1: **chụp app thật hai theme và 375px, so ảnh mẫu** | **Chưa làm** |
| Đợt 2: sửa tệp hiện diff, ra ngoài thì xin phép | Có test; xin phép đã thử Claude thật, diff chưa |
| Đợt 2: thêm khối vào workflow, Gộp xong mới đổi | Có test, chưa thử Claude thật |
| Đợt 2: xóa workflow ở Auto vẫn hỏi | Có test |
| Đợt 2: hộp đổi bộ máy; không có Claude Code vẫn dùng Model AHW | Có test |
| Đợt 3: `/lamdon` mở phiên, người lạ chỉ có dòng chuông | Plugin giả, **chưa thử đơn thử** |
| Đợt 3: độ khó 1, 2, 4 và trống dừng đúng chỗ | Test cổng, **chưa thử đơn thử** |
| Đợt 3: tag kèm yêu cầu sửa thì sửa và gửi lại | Test đưa tin vào phiên, **chưa thử đơn thử** |
| Đợt 3: công tắc tắt không gửi, mở lại không gửi trùng | Có test, **chưa thử đơn thử** |
| Lửa đếm ngược rồi đổi sang băng | Có test |
| Giữ ấm sau 50 phút, chat không thêm dòng | Có test, Claude thật đạt |
| Đơn đã gửi check tự giữ ấm, có phản hồi thì dừng | Có test, chưa thử đơn thử |

## Bước 9 còn phải làm

AGENTS.md yêu cầu chạy app thật, bấm đủ điều khiển ở cả hai theme và cửa sổ hẹp nhất. Bước này **chưa làm**.

## Chạy thật sau đợt 3d (máy PO, Claude Code thật, không ai bấm thẻ)

- Skill làm đơn, khối đọc, chạy tới cuối trong khoảng 17 phút: ghi được tệp chi tiết, script kiểm chạy được, dùng đúng Python đã dò.
- 4 thẻ, thẻ nào cũng tự từ chối sau khoảng 3 phút và phiên tự tìm cách khác (một lệnh sed chỉ đọc, ba lệnh PowerShell dùng biến).

## Hạn chế đã biết

- Phiên có thể kết thúc khi việc chưa xong vì bị từ chối; chuông không báo thêm.
