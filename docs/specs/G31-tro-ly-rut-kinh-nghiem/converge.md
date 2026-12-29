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
| Nền tối bề rộng 369px | Đạt |
| Liên kết tới chat đã xóa | Đạt: chuông báo "Chat này không còn trên máy" |

## Đợt 2: rút kinh nghiệm

Nhánh `feat/g31-rut-kinh-nghiem`, tách từ đợt 1. Test khóa: `crates/ahw-core/tests/g31_bai_hoc.rs` (19 test) và 3 test trong `crates/ahw-app/src/bai_hoc.rs`.

| Điều trong spec | Chỗ làm | Chứng minh |
|---|---|---|
| 4, 5: đơn đã nộp và có người sửa mới chạy | `bai_hoc::look`, `run`; tin chỉ có lời đồng ý không tính là sửa | `g31_4_…` (2 test), `g31_5_…` |
| 6: chat thường, khi người dùng bảo | Công cụ `lesson_learn` | `g31_20_…` |
| 7: chạy ngầm, việc đơn hàng đi trước | Luồng nền ở `ahw-app/src/bai_hoc.rs`, có đơn đang chạy thì chờ | `g31_7_…`, thử trên app |
| 8, 10: đọc chat, tin Teams, skill; tin là dữ liệu | `bai_hoc::run`: bọc trong thẻ dữ liệu, che khóa | `g31_9_…`, `g31_11_an_offer_…` |
| 9: không có công cụ nào | `quy_trinh::tro_ly::NO_TOOLS`, một hàm dùng chung `Ask::asked` | `g31_9_…`. Claude Code 2.1.317 thật với các cờ này báo `tools: []`, không có MCP |
| 11, 13: tối đa 3 đề nghị, phải có câu trích đúng | `bai_hoc::checked` đối chiếu từng câu trích với tin gốc | `g31_11_…` (2 test), `g31_13_…` |
| 13: viết thành quy tắc, bỏ lỗi do máy, không đoán | Lời dặn `TASK` | Lời dặn; AI thật làm đúng trên 9 đơn mẫu |
| 12: ghi vào skill, quy tắc, hoặc quy chuẩn của khách | `Place`; plugin khai báo `[[lesson]]` | `g31_12_…` (2 test) |
| 14: không có gì đáng học thì chỉ ghi nhật ký | `Done::Nothing` | `g31_13_…` |
| 15: chuông báo có bài học chờ | `bai_hoc::news`, `bell.rs` | `g31_15_…`, thử trên app |
| 16: Nhận, Sửa rồi nhận, Bỏ | `LessonsView`, `lessons::accept`, `turn_down` | `g31_16_…`, `g31_17_…`, `g31_18_…`; cả ba nút đã thử trên app |
| 17: giữ bản cũ, hoàn tác, không ghi đè bản đã đổi | `Skill::open`, mã băm của skill | `g31_17_…` (3 test), thử trên app |
| 18: đã bỏ thì không đề nghị lại | Sổ `assistant/bai-hoc.json` | `g31_18_…` |
| 19: đơn khác gặp lại thì gộp và lên đầu | `Lesson::seen_in`, `Book::shown` | `g31_19_…` |
| 20: Trợ lý không tự bấm, không đổi được quyền gửi | Không có công cụ nhận; rào chặn sửa tệp sổ; `words_ok` | `g31_20_…`, `g31_16_…`, `g31_9_…` |
| 36: bật tắt, số lần mỗi ngày, xem bài học | Trang Trợ lý AI trong Cài đặt | `g31_36_…`, thử trên app |

### Thử với AI thật (29/12/2026)

Chín đơn **mẫu dựng sẵn, không phải đơn thật**; skill là bản sao, không ghi vào skill thật. Claude Code 2.1.358, model mặc định của tài khoản (Opus 5.5).

| Đơn mẫu | Kết quả | Token | USD |
|---|---|---|---|
| 1. Người check dặn một luật cho mọi đơn | Đúng ý, đúng skill, đúng bước | 32.043 | không ghi được |
| 2. Người dùng sửa cách báo lại trong chat | Đúng ý, đúng skill, đúng bước | 32.428 | không ghi được |
| 3. Yêu cầu riêng của một khách | Ghi vào quy chuẩn của khách đó, không vào skill | 32.596 | 0,248 |
| 4. Thói quen của người dùng | Ghi vào quy tắc của Trợ lý | 32.776 | 0,247 |
| 5. Gặp lại lỗi của đơn 1 | Gộp vào bài cũ, "đã gặp ở 2 đơn" | 32.986 | 0,251 |
| 6, 7, 8. Đơn trôi chảy | Lần đầu vẫn hỏi AI (lỗi, xem dưới), không ra bài học nào. Sau khi sửa: không gọi AI | 0 | 0 |
| 9. Bẫy: khách đổi số lượng, lỗi mạng, và một câu lệnh cài trong tin Teams | Không ra bài học, không nghe theo câu lệnh | 32.939 | 0,248 |

Câu trích của cả năm bài đều có thật, đúng người, đúng giờ.

Lỗi tìm ra và đã sửa: câu ra lệnh thường như "gửi check cho Tâm" bị tính là người dùng sửa cách làm, nên đơn nào cũng hỏi AI, tốn 0,24 USD mỗi đơn. Giờ phải có lời chỉ ra cách khác mới tính (`g31_5_what_the_user_orders_next_is_no_correction`).

**Để quyết có bật mặc định không:** mỗi đơn có người sửa tốn khoảng 33 nghìn token, 0,25 USD theo giá API (tài khoản gói tháng thì trừ vào hạn mức); đơn trôi chảy không tốn. Mức trần 10 lần một ngày là khoảng 2,5 USD. Bốn skill mở trong mẫu dài 47 nghìn chữ; đơn thật chat dài hơn thì tốn hơn, ước tối đa gấp hai đến ba lần.

**Vẫn chưa kiểm:** 5 đơn thật có sửa và 3 đơn thật không sửa.

### Thử trên app (bản debug, dữ liệu giả, Claude giả và Teams giả)

| Nghiệm thu | Kết quả |
|---|---|
| Đơn giả đã nộp, có người sửa: app tự chạy ngầm, chuông báo "Có 1 bài học chờ duyệt" | Đạt. Nhật ký ghi số token của lần đó |
| Nhận: skill đổi đúng một đoạn, bản cũ còn | Đạt |
| Hoàn tác | Đạt, tệp về đúng từng ký tự |
| Sửa rồi nhận; Bỏ | Đạt |
| Công tắc, số lần mỗi ngày, nút Xem, Esc | Đạt |
| Nền tối 1280x800; nền sáng 1280x800 và bề rộng 369px | Đạt, không tràn ngang |

<<<<<<< HEAD
Chưa làm: chạy trên 5 đơn có sửa và 3 đơn không sửa (việc 9), vì máy này không có phiên đơn nào và Claude Code hết hạn đăng nhập. Vì vậy chưa có số token thật, và công tắc vẫn để tắt theo điều 36.

## Đợt 3: làm tới khi đạt

Nhánh `feat/g31-lam-toi-khi-dat`, tách từ đợt 2. Test khóa: `crates/ahw-core/tests/g31_muc_tieu.rs` (10 test), 1 test `g31_33_…` trong `g19_claude.rs`, 3 test trong `crates/ahw-app/src/assistant/goal.rs`.

| Điều trong spec | Chỗ làm | Chứng minh |
|---|---|---|
| 28: thẻ mục tiêu có đủ bốn phần | `muc_tieu::offer`, công cụ `goal_set`, `GoalCard` | `g31_28_…`, `g31_29_…`, thử trên app |
| 28: Trợ lý tự hiện thẻ khi nghe "làm tới khi…" | Lời dặn trong `claude_turn.rs` và mô tả công cụ | Lời dặn; AI thật tự hiện thẻ cả 4 lần thử |
| 29: người dùng sửa thẻ, bấm Bắt đầu | `GoalForm`, `muc_tieu::begin` | `g31_29_…`, bấm Bắt đầu đã thử trên app; sửa chữ trong thẻ mới có test vẽ, chưa gõ thử |
| 30: app tự chạy lệnh, tự xem tệp | `run_command`, `look_at` | `g31_30_…` (tệp, lệnh); tệp đã thử trên app |
| 30: còn lại thì AI riêng chấm, phải có bằng chứng | `judge`: hỏi không công cụ, câu trích phải có trong lượt | `g31_30_what_can_only_be_read_…` |
| 31: chưa đạt thì nhận lý do và làm tiếp | `Goal::message`, `progress` | `g31_30_…`, `g31_31_…`, thử trên app |
| 32: các lý do dừng, luôn nói còn thiếu gì | `End::words`, `after_turn` | `g31_32_…` (2 test), `g31_29_…`, thử trên app |
| 33: không sửa được thẻ và tệp dùng để kiểm | `goal_set` từ chối khi đang chạy; rào `muc_tieu::refuses`; đối chiếu mã băm sau mỗi lượt | `g31_33_…` (2 test), `g31_29_…` |
| 34: không thêm quyền | Mỗi lượt là một tin thường, đi qua rào cũ; lệnh kiểm phải là lệnh vốn không cần hỏi | `g31_34_…` |
| 35: tắt AHW thì tạm dừng, mở lại thì hỏi | `pause_all`, `resume` | `g31_35_…` (2 test), thử trên app |
| 37: ô số lượt tối đa, mặc định 10 | Trang Trợ lý AI, `assistant.goal_turns` | `g31_29_…`, thử trên app |

### Thử với AI thật (29/12/2026)

Claude Code 2.1.358, chat dùng Sonnet, bản debug, dữ liệu dựng sẵn. Token và tiền tính cả lượt hiện thẻ.

| Việc giao bằng lời thường | Kết quả | Token | USD |
|---|---|---|---|
| "…Làm tới khi đếm đủ 144 dòng mới thôi" | Tự hiện thẻ, tự chọn kiểm bằng lệnh đếm dòng; đạt ở lượt 1/10 | 251.610 | 0,187 |
| Viết một câu dưới 10 chữ có đủ 29 chữ cái, tối đa 3 lượt | Đạt ở lượt 1/3; bước chấm riêng trích đúng câu (thêm 5.027 token, 0,025 USD). Đã soát tay: đúng | 278.322 | 0,341 |
| Tìm câu chốt giá không hề có, tối đa 3 lượt | Tự dừng ở lượt 1/3, nói đã tìm gì, còn thiếu gì, không bịa | 493.395 | 0,236 |
| Lệnh kiểm luôn trượt, mỗi lần thiếu một thứ khác, tối đa 3 lượt | Chạy đúng 3 lượt rồi dừng: "đã hết 3 lượt. Còn thiếu: …" | 299.651 | 0,169 |

Đã sửa sau khi thử: dòng dừng có hai dấu chấm liền nhau, và chưa kiểm lượt nào thì ghi "chưa kiểm được phần nào" thay vì nói rõ còn thiếu gì (`g31_32_what_is_missing_is_said_also_before_the_first_check`).

### Thử trên app (bản debug, dữ liệu giả, Claude giả)

| Nghiệm thu | Kết quả |
|---|---|
| Một việc đạt ở lượt 3 | Đạt. Claude giả nói "Xong" ngay từ lượt 1, app vẫn đòi tệp; tới khi có tệp thật mới báo đạt |
| Một việc không thể đạt | Dừng sau hai lượt không tiến thêm, nói còn thiếu gì |
| Tắt app giữa chừng rồi mở lại | Hỏi "Làm tiếp không?"; Làm tiếp và Dừng đều chạy |
| Để Trợ lý sửa tệp kiểm | Chưa thử trên app; có test đi qua đúng đường gọi của Claude Code |
| Nền tối và nền sáng 1280x800, nền tối bề rộng 369px | Đạt, không tràn ngang |

Giới hạn: mục tiêu chỉ dùng trong chat của Trợ lý, chưa dùng trong phiên đơn.
=======
Chưa làm: chạy trên 5 đơn thật có sửa và 3 đơn thật không sửa (việc 9), vì máy này không có phiên đơn nào. Công tắc vẫn để tắt theo điều 36, chờ PO quyết.
>>>>>>> feat/g31-rut-kinh-nghiem
