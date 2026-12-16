# Tests G12, Giữ hội thoại AI và giữ ấm bộ nhớ đệm (bước 7)

Trạng thái: **chờ QA/PO duyệt và khóa (bước 7).** Sau khi khóa: viết test từ bảng này trước, thấy đỏ, rồi mới viết code; **không sửa bảng này và không sửa test để cho code qua**. Mọi test đã khóa trước G12 giữ nguyên (N1). Ngoại lệ duy nhất xin PO cho phép khi khóa: thêm trường đệm, mặc định 0, vào `Step` của `crates/ahw-core/tests/support/fake_model.rs` (xem Quy ước chung; `tasks.md` Analyze mục 5).

## Quy ước chung

- **Model giả của G4 cho mọi test.** Model `anthropic` và `openai` trỏ tới `FakeModel` (`tests/support/fake_model.rs`), địa chỉ `127.0.0.1`. `Step` có thêm `cache_read`, `cache_write`, `cache_write_1h` (AI đề xuất), mặc định 0, trả trong `usage` đúng tên trường từng kiểu: `anthropic` là `cache_read_input_tokens`, `cache_creation_input_tokens`, `cache_creation.ephemeral_1h_input_tokens`; `openai` là `prompt_tokens_details.cached_tokens`, `prompt_tokens_details.cache_write_tokens`. Model `cli` là `ahw-test-plugin cli <chế độ>`; chế độ mới (AI đề xuất): `session` (in JSON có `session_id`, `result`, `usage`, `total_cost_usd`, ghi tham số và stdin nhận được vào một tệp trong thư mục tạm, tạo thư mục phiên giả `<tmp>/cli-sessions/<id>`), `session-gone` (thoát lỗi khi có `--resume`), `no-session` (không in `session_id`), `plain` (không báo số đệm).
- **Đồng hồ giả cho 8 giờ và chu kỳ ping.** Lõi đọc giờ qua `ahw_core::ai::keep::Clock`; test dùng `FakeClock` và đặt giờ bằng tay (AI đề xuất). Ping được kiểm bằng cách gọi `Keepwarm::tick(now)` với giờ giả, không chờ thật. Không test nào `sleep` quá 5 giây.
- **Không gọi API thật (N11).** Mọi endpoint là địa chỉ của `FakeModel`. Khóa API trong test là chuỗi giả dạng `sk-khNN-API`.
- **So nguyên văn thân yêu cầu gửi nhà cung cấp.** `FakeModel::requests()` trả `body` dạng `serde_json::Value`; so bằng `assert_eq!` trên `Value` (thứ tự khóa của đối tượng không tính, thứ tự phần tử mảng có tính). "Như trước G12" nghĩa là bằng tệp mẫu `crates/ahw-core/tests/data/kh01_*.json`, ghi trên `origin/staging` trước khi viết mã B1 (AI đề xuất).
- **Tệp và sự kiện (AI đề xuất, theo plan K1, K2, K9, K13):** hội thoại ở `state/conversations/<module>/<băm FNV-1a của khóa>.json`; nhật ký ping ở `state/conversations/<module>/keepwarm.jsonl`. Sự kiện mới của job: `ai_keep {action, key, turns, reason}` (`action` là `resume`, `fresh`, `off`, `end`) và `ai_cache {input, cache_write, cache_write_1h, cache_read, output}`. Lý do là mã tiếng Anh; chữ tiếng Việt ở mục "Câu chữ".
- **Giá dùng trong ví dụ:** model `anthropic` giá nhập 3, giá xuất 15 USD mỗi triệu token; giá đệm điền sẵn: đọc 0,3, ghi 5 phút 3,75, ghi 1 giờ 6. "J1", "J2" là hai job khác nhau cùng khóa `D-1` tới module `ai1`.
- Cột "Điều" là số điều trong `spec.md` (1 đến 57), N1 đến N12, hoặc K của `plan.md`. Test lõi ở `crates/ahw-core/tests/kh<NN>_<tên>.rs`. Test giao diện là `mod g12_tests` trong tệp `crates/ahw-app/src/*.rs` nêu ở cột "Ở đâu", dựng HTML rồi so.

## B1: giữ và nối tiếp hội thoại (lõi)

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| KH-01 | 1, N2 | `kh01_keep_off.rs` | Module `ai` không có ô `keep`, model `anthropic` rồi `openai`: hai job liên tiếp; thân mỗi yêu cầu bằng nguyên văn tệp mẫu trước G12; số yêu cầu tới model giả bằng số trước G12; không có thư mục `state/conversations`; job không có sự kiện `ai_keep`. |
| KH-02 | 2, 30, 34, 50, N2 | `kh01_keep_off.rs` | `keep` true, `keep_key` `""`: kết quả y như KH-01. Module `ai` mới tạo bằng `Command::AddBlock`: `keep` false, `keep_hours` 8, `keepwarm` false, `keepwarm_cap_usd` 0,5, `keepwarm_breakeven` true; `keep_key` không nằm trong `BlockType::config` (plan mục 1); `a12_ai_register.rs` qua không sửa. |
| KH-03 | 3, 20 | `kh03_keep_key.rs` | `keep_key` `"{{in.ma}}"`. Job có `ma` `""`: không tệp hội thoại, job xong, một sự kiện `ai_keep` `off` lý do `bad_key`. `ma` dài 201 ký tự (gồm chữ có dấu, đếm theo ký tự): như vậy. `ma` dài đúng 200 ký tự: tệp được tạo, trường `key` trong tệp bằng nguyên chuỗi. |
| KH-04 | 4 | `kh03_keep_key.rs` | Đặt `keep_hours` qua `Command`: 1 và 72 lưu được; 0, 73, 1.5, -1, `"8"` bị từ chối, lỗi nêu `keep_hours`, cấu hình cũ giữ nguyên. |
| KH-05 | 5, 21, K1 | `kh05_keep_scope.rs` | Hai module `ai1`, `ai2` cùng workflow, cùng khóa `D-1`, mỗi module chạy một job: có hai tệp `state/conversations/ai1/<băm>.json` và `state/conversations/ai2/<băm>.json`; job tới `ai2` lần hai không có tin nào của `ai1` trong thân yêu cầu. Hai workflow cùng tên module, cùng khóa: không dùng chung. `<băm>` đặt tên như `engine/sourcing.rs`. Danh sách tệp của thư mục dữ liệu trước và sau chỉ khác trong thư mục của workflow. |
| KH-06 | 6 | `kh06_keep_resume.rs` | J1: model giả xin công cụ `read` một tệp 10 KB, rồi trả `"xong"`. Tệp hội thoại có `turns` đúng bốn tin theo thứ tự: tin người dùng là lời nhắc đã thay `{{in.*}}`; tin model có lần xin `read`; kết quả công cụ đủ 10 KB (không cắt 4 KB như `AiToolResult`); tin model `"xong"`. `last_job` là mã J1, `model` là model id, `keep_hours` 8. |
| KH-07 | 7, 20 | `kh06_keep_resume.rs` | J2 (mã khác J1): thân yêu cầu đầu tiên có `messages` bằng bốn tin của KH-06 đúng thứ tự, rồi một tin người dùng là lời nhắc của J2. J3 sau đó: có đủ hai lượt cũ rồi lời nhắc của J3. Sự kiện của J2: `ai_keep` `resume`, `key` `"D-1"`, `turns` 1. |
| KH-08 | 8, 20 | `kh06_keep_resume.rs` | Chưa có tệp: thân yêu cầu chỉ có lời nhắc của job (bằng thân của KH-01 cùng dữ liệu); `ai_keep` `fresh` lý do `none`. |
| KH-09 | 9 | `kh06_keep_resume.rs` | Giữa J1 và J2 đổi văn bản skill và thêm công cụ cùng tên đã có (không đổi tập): `system` trong thân yêu cầu của J2 là skill mới; `tools` là danh sách hiện tại; các lượt cũ vẫn có. |
| KH-10 | 10, 12 | `kh10_keep_expiry.rs` | Đồng hồ giả. J1 xong lúc T. J2 lúc T+7 giờ 59 phút: `resume`; sau J2 `updated_ms` là giờ J2 xong. J3 lúc (giờ J2 xong)+8 giờ+1 ms: `fresh` `expired`, thân yêu cầu không có lượt cũ. Lần khác: sau J1 đổi `keep_hours` từ 8 thành 2; J2 lúc T+2 giờ+1 ms: `expired`. Đóng engine, đặt đồng hồ T+9 giờ, mở lại engine: tệp đã bị xóa ngay lúc `Engine::open`. |
| KH-11 | 11 | `kh11_keep_failed.rs` | Sau J1, J2 hỏng theo năm cách: model giả trả 500 hết số lần thử; hết `timeout_s`; quá `max_steps`; hủy J2; drop engine khi model giả đang `delay_ms`. Mỗi cách: tệp hội thoại giống từng byte bản trước J2. Sau đó `retry` J2: thân yêu cầu bằng lượt của J1 cộng lời nhắc của J2, không có lần xin công cụ nào của lượt hỏng. |
| KH-12 | 12 | `kh10_keep_expiry.rs` | `keep::sweep` với đồng hồ giả: tệp hết hạn bị xóa, tệp còn hạn còn. Vòng của `run_forever` (`bin/ahw.rs`) với đồng hồ giả qua 1 giờ: tệp hết hạn biến mất. Tệp hết hạn chưa bị dọn (`updated_ms` đặt cũ bằng tay): J2 vẫn `fresh` `expired`, thân yêu cầu không có lượt cũ. |
| KH-13 | 13, 20, 56 | `kh13_keep_change.rs` | Đổi model id: J2 `fresh` `model_changed`; khi J2 xong tệp chỉ có lượt của J2 và `model` mới. Thêm công cụ `write` vào tập: `tools_changed`. Đổi riêng mỗi thứ sau thì J2 vẫn `resume`: `prompt`, `skills`, `max_steps`, `timeout_s`, `retry`, thứ tự công cụ (cùng tập), `ModelOptions.max_output_tokens`, `reasoning_enabled` và mức suy luận, `retry_policy`. |
| KH-14 | 14 | `kh14_keep_lock.rs` | Hai job cùng khóa, model giả `delay_ms` 1500, `max_parallel` 2: `peak_in_flight` là 1; thân yêu cầu đầu của job sau có lượt của job trước. Job sau có `timeout_s` 1 vẫn xong (thời gian chờ không tính). Hai job khác khóa: `peak_in_flight` là 2. |
| KH-15 | 14, K6 | `kh14_keep_lock.rs` | Hủy job đang chờ khóa: nó dừng trong 2 giây (đo bằng `Instant`); job đang chạy vẫn xong và lượt của nó được lưu. Tệp `<băm>.lock` còn trên đĩa sau khi nhả; job thứ ba cùng khóa lấy được khóa và chạy. |
| KH-16 | 15 | `kh16_keep_compact.rs` | Model `context_tokens` 1000; tệp hội thoại có lượt cũ ước tính 900 token (ước tính như `assistant/compact.rs`). J2: yêu cầu thứ nhất là lần tóm tắt (có lời nhắc tóm tắt của `keep_compact.rs`); yêu cầu thứ hai có tin tóm tắt rồi phần gần nhất nguyên văn; mọi `tool_use` trong yêu cầu thứ hai có `tool_result` cùng id ngay sau. J2 có thêm đúng một `ai_call` cho lần tóm tắt. Lời nhắc tóm tắt không chứa "trợ lý". |
| KH-17 | 16, 20 | `kh16_keep_compact.rs` | Lần tóm tắt nhận 500: J2 `fresh` `too_long`, yêu cầu chính chỉ có lời nhắc của J2, J2 xong. Lần tóm tắt trả văn bản dài làm vẫn vượt 80%: cùng kết quả. Một lượt tự vượt 95% cửa sổ: lỗi như G4 (`check_window`), không đổi. |
| KH-18 | 17 | `kh16_keep_compact.rs` | Mỗi lượt có một kết quả công cụ 6 MB. Sau J1 tệp khoảng 6 MB. J2 làm vượt 10 MB: có một lần tóm tắt trước khi lưu, tệp sau đó nhỏ hơn hoặc bằng 10 MB. Lần tóm tắt đó nhận 500: tệp bị xóa, J2 vẫn xong, `ai_keep` lý do `too_big`. |
| KH-19 | 18, 20 | `kh19_keep_broken.rs` | Tệp hội thoại là `{`; là JSON đúng nhưng `turns` là chuỗi; là thư mục thay vì tệp. Mỗi trường hợp: J2 `fresh` `unreadable`, J2 xong; sau J2 tệp là JSON đúng, chỉ có lượt của J2. |
| KH-20 | 19 | `kh19_keep_broken.rs` | Xóa `ai1` khỏi workflow rồi `keep::sweep`: thư mục `state/conversations/ai1` không còn. Sao chép và nhập workflow (`catalog.rs`): bản mới không có `state/conversations`. `keep_hours` 72, lượt cuối 2 ngày trước, dọn dữ liệu chạy 7 ngày với đồng hồ đặt sau 8 ngày: tệp hội thoại còn. |
| KH-21 | 20 | `kh21_keep_reasons.rs` | Mỗi lý do một job, mỗi job có đúng một `ai_keep` với `action` và `reason` đúng: `resume` (kèm `key`, `turns`); `fresh` với `none`, `expired`, `model_changed`, `tools_changed`, `unreadable`, `too_long`; `off` với `bad_key`. Chữ hiện cho người dùng bằng đúng câu ở mục "Câu chữ". |
| KH-22 | 22, N8 | `kh22_keep_secret.rs` | Khóa API `sk-kh22-API`, cài đặt bí mật của plugin `bi-mat-kh22`. Dữ liệu job có cả hai trong `{{in.x}}`; công cụ `read` đọc tệp chứa cả hai. Sau J1: quét mọi tệp dưới thư mục dữ liệu (gồm `state/conversations`, sự kiện, `run.log`), không thấy hai chuỗi; tệp hội thoại có `***` ở đúng hai chỗ. J2: thân yêu cầu có `***` ở lượt cũ. |
| KH-23 | 23 | `kh23_keep_kill.rs` | `ahw run` là tiến trình thật, model giả `delay_ms` 300. Giết tiến trình ở 20 thời điểm (hạt ngẫu nhiên cố định) quanh một lượt: trước gọi, giữa lúc model giả trả, ngay sau khi lưu. Sau mỗi lần giết: tệp hội thoại (nếu có) đọc được và `turns` bằng bản trước lượt hoặc bản đủ lượt, không bao giờ khác. |
| KH-24 | 55, K3 | `kh23_keep_kill.rs` | Dựng sẵn: tệp có hai lượt, `last_job` là J2, J2 chưa có `done.json`. Chạy lại J2: thân yêu cầu chỉ có lượt 1 cộng lời nhắc của J2; khi xong tệp có đúng hai lượt, lượt 2 là câu trả lời mới của model giả. |
| KH-25 | N1 | cả bộ test | `cargo test --workspace` trên commit cuối của việc: mọi test có trước G12 qua. `git diff origin/staging -- crates/ahw-core/tests crates/ahw-app/src` không đổi dòng test cũ nào; trong `tests/support` chỉ có phần thêm trường đệm của `fake_model.rs`. Chạy lại ở cuối B2, B3, B4, B5. |

## B2: đệm và chi phí

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| KH-26 | 24, N7 | `kh26_cache_request.rs` | `anthropic`, `keep` bật, `keepwarm` tắt. Thân yêu cầu của J1: `system` là mảng một phần nội dung `{"type":"text","text":<skill>,"cache_control":{"type":"ephemeral","ttl":"5m"}}`. J2: tin cuối của các lượt đã giữ có `cache_control` cùng dạng. Tổng số `cache_control` trong thân không quá 4. `keepwarm` bật: `ttl` là `"1h"`. Bỏ mọi `cache_control` và nối chữ của `system`: còn đúng chuỗi skill, và `messages`, `tools` bằng nguyên văn yêu cầu khi chưa xin đệm. |
| KH-27 | 24 | `kh26_cache_request.rs` | Model giả trả `cache_write` 2000 cho J1 và `cache_read` 2000 cho J2 (J2 cách J1 1 phút): `ai_cache` của lần gọi đầu J2 có `cache_read` 2000. |
| KH-28 | 24, N2 | `kh26_cache_request.rs` | `anthropic`, `keep` tắt: thân không có `cache_control`, `system` là chuỗi như trước G12. `openai`, `keep` bật: thân không có trường nào ngoài `model`, `messages`, `tools` như trước G12 (không xin đệm vì `openai` tự đệm; AI đề xuất). |
| KH-29 | 25 | `kh29_cache_usage.rs` | Model giả không trả trường đệm nào, lời nhắc 10 token: job xong; không `block_paused`, không sự kiện lỗi; `ai_cache` có `cache_read` 0 và `cache_write` 0. |
| KH-30 | 26 | `kh29_cache_usage.rs` | `anthropic` trả `usage` `{input_tokens:100, cache_creation_input_tokens:2000, cache_read_input_tokens:500, cache_creation:{ephemeral_1h_input_tokens:2000}, output_tokens:40}`: `ai_call` có `tokens_in` 2600 như trước G12; ngay sau là `ai_cache` `{input:100, cache_write:2000, cache_write_1h:2000, cache_read:500, output:40}`. `openai` trả `{prompt_tokens:2000, completion_tokens:30, prompt_tokens_details:{cached_tokens:1500, cache_write_tokens:300}}`: `ai_cache` `{input:200, cache_write:300, cache_write_1h:0, cache_read:1500, output:30}`. `openai` không có `prompt_tokens_details`: hai số đệm là 0. |
| KH-31 | 26, N1 | `kh29_cache_usage.rs` | Module chưa bật `keep`, model giả không trả số đệm: dãy loại sự kiện của job y như trước G12 (không có `ai_cache`); `a06_ai_steps.rs` qua không sửa. Chưa bật `keep` mà model giả trả `cache_read` 500: có `ai_cache` (AI đề xuất, `tasks.md` Analyze mục 2). |
| KH-32 | 27, K10 | `kh32_cache_price.rs` | `models-options.json` có model `anthropic` giá nhập 3 không khai giá đệm: giá dùng khi tính là đọc 3, ghi 5 phút 3, ghi 1 giờ 3 (ô trống bằng giá nhập). Khai `price_cache_read` 0,2: dùng 0,2; mở lại `Models` từ đĩa còn 0,2. `ModelDef` không thêm trường: mọi test đã khóa dựng `ModelDef {}` biên dịch. |
| KH-33 | 27 | `ahw-app/src/models_page.rs` | Tạo model `anthropic` giá nhập 3: ba ô "Giá đọc đệm", "Giá ghi đệm 5 phút", "Giá ghi đệm 1 giờ" hiện 0,3, 3,75, 6. Model id `claude-opus-5-5` giá nhập 5: ô đọc hiện 0,25 (0,05 lần). Tạo model `openai` hoặc `cli`: ba ô trống. Ô "Thời hạn đệm (phút)" hiện 30 cho model `openai` id `gpt-5.6`, trống cho id khác (AI đề xuất). Sửa ô rồi lưu: `models-options.json` có giá mới. |
| KH-34 | 28 | `kh34_cache_cost.rs` | Một run có `ai_call` rồi `ai_cache` `{input:100, cache_write:2000, cache_write_1h:2000, cache_read:500, output:40}` với giá ở Quy ước: `cost_report` cho (100×3 + 500×0,3 + 2000×6 + 40×15) / 1 000 000 = 0,01305 USD. Cùng số mà `cache_write_1h` 0: (300 + 150 + 2000×3,75 + 600) / 1 000 000 = 0,00855 USD. |
| KH-35 | 28, N4 | `kh34_cache_cost.rs` | Run cũ (sự kiện chép từ `a15_cost_report.rs`, chỉ có `ai_call`): `cost_report` cho đúng số của `a15`. `ai_call` không có `ai_cache` theo sau: tiền bằng `tokens_in × price_in + tokens_out × price_out`. `a15_cost_report.rs`, `a16_cost_estimate.rs` qua không sửa. |
| KH-36 | 28 | `ahw-app/src/model_cost.rs` | Tab Chi phí của run ở KH-34 có cột "Đọc đệm" 500 và "Ghi đệm" 2000, tổng tiền 0,01305 USD. Run cũ của KH-35: hai cột hiện 0, tổng tiền như trước G12. |
| KH-37 | 29, 47 | `kh37_cache_cold.rs` | Đồng hồ giả: J1 lúc T, J2 lúc T+2 giờ; model giả trả `cache_write` 2000, `cache_read` 0 cho J2. J2 vẫn `resume` và xong; không `awaiting_approval`, không `block_paused`; `ai_cache` đầu của J2 có `cache_write` 2000; tiền J2 trong `cost_report` gồm 2000 × 3,75 / 1 000 000 = 0,0075 USD. Tệp hội thoại có `cold_write_usd` 0,0075 (AI đề xuất). |
| KH-38 | 15, 26 | `kh37_cache_cold.rs` | Lần gọi tóm tắt của KH-16 có `ai_call` và `ai_cache` riêng, và tiền của nó nằm trong tiền của J2 trong `cost_report`. |
| KH-39 | N10 | `kh39_cache_assistant.rs` | Trợ lý nổi (dựng bằng `tests/support/agent_rig.rs`): thân yêu cầu không có `cache_control`; không có `ai_cache`; tiền của trợ lý bằng số trước G12. Các test `ad*`, `as*` qua không sửa. |

## B3: giữ ấm cho model API

Trong bảng này, "giữ ấm sẵn" nghĩa là: `keep` bật, `keepwarm` bật, J1 xong lúc T, lần gọi cuối của J1 báo `cache_write_1h` 100 000, mỗi ping model giả trả `cache_read` 100 000 (tiền một ping 0,03 USD), trừ khi dòng ghi khác.

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| KH-40 | 30, N3, N5 | `kh40_keepwarm_start.rs` | `keepwarm` tắt, `keep` bật: `tick` mỗi phút từ T tới T+8 giờ, model giả không nhận yêu cầu nào thêm, không có `keepwarm.jsonl`. `keepwarm` bật, `keep` tắt: như vậy. `ai.ping` ("Thử kết nối") gửi đúng một yêu cầu như trước G12, không ghi `keepwarm.jsonl`, không vào mục giữ ấm của `cost_report`. |
| KH-41 | 31 | `kh40_keepwarm_start.rs` | Giữ ấm sẵn: `keepwarm.jsonl` có dòng `start`. Lần gọi cuối của J1 báo hai số đệm 0: không ping, `keepwarm.reason` trong tệp hội thoại là `no_cache`, J2 vẫn `resume`. |
| KH-42 | 32 | `kh42_keepwarm_ping.rs` | Thân ping so với thân yêu cầu đầu của J2 (cùng hội thoại, cùng cấu hình): `tools`, `system`, các tin của lượt đã giữ giống nguyên văn, gồm `cache_control`; không có tin người dùng mới; `max_tokens` 0. Sau 5 ping: `turns`, `updated_ms`, `last_job` không đổi; không có job mới; không `ai_tool_call`. |
| KH-43 | 33 | `kh42_keepwarm_ping.rs` | Giữ ấm sẵn: `tick` lúc T+49 phút 59 giây không ping; T+50 phút ping 1; T+99 phút không; T+100 phút ping 2 (tính từ ping 1). |
| KH-44 | 33, 31 | `kh42_keepwarm_ping.rs` | Model `openai` có `cache_ttl_min` 30, lần gọi cuối báo `cached_tokens` > 0: ping lúc T+25 phút; thân ping có `max_completion_tokens` 1 và `messages`, `tools` bằng phần đầu của lượt nối tiếp. Model `openai` không có `cache_ttl_min`: không ping, `keepwarm.reason` `unknown_ttl`. |
| KH-45 | 33, N6 | `kh42_keepwarm_ping.rs` | Model `max_parallel` 1, job khóa khác đang gọi (`delay_ms` 3000) đúng lúc tới giờ ping: `tick` đó không gửi ping và không chờ; `tick` kế sau khi chỗ trống thì gửi; `peak_in_flight` là 1; job khác xong trong `timeout_s` như khi không có giữ ấm (AI đề xuất, `tasks.md` Analyze mục 18). |
| KH-46 | 34 | `kh46_keepwarm_stop.rs` | Lý do `expired`: giữ ấm sẵn, `keep_hours` 2. Ping lúc T+50 và T+100 phút; `tick` lúc T+2 giờ+1 phút ghi dòng `stop` `expired`; không ping nào tới T+8 giờ. |
| KH-47 | 34, 50 | `kh46_keepwarm_stop.rs` | Lý do `breakeven`: giữ ấm sẵn. Trần hòa vốn = 100 000 × 3,75 / 1 000 000 − 100 000 × (6 − 3,75) / 1 000 000 = 0,375 − 0,225 = 0,15 USD. Có đúng 5 ping (tổng 0,15); trước ping 6 ghi `stop` `breakeven`. So tiền có sai số 1e-9. **PO chọn khi khóa:** nếu trừ thêm lần đọc 0,03 USD của lượt sửa (bảng plan mục 0) thì trần 0,12 và 4 ping (`tasks.md` Analyze mục 11). |
| KH-48 | 34, 50 | `kh46_keepwarm_stop.rs` | Lý do `cap`: giữ ấm sẵn, tắt `keepwarm_breakeven`, `keepwarm_cap_usd` 0,1: đúng 3 ping (0,09), trước ping 4 ghi `stop` `cap`. Bật lại trần hòa vốn (0,15) với trần tuyệt đối 0,1: vẫn dừng `cap` sau 3 ping. |
| KH-49 | 34, 36 | `kh46_keepwarm_stop.rs` | Lý do `app_exit`: giữ ấm sẵn, `keepwarm::spawn` đang chạy; báo `Shutdown`: luồng dừng trong 2 giây, `keepwarm.jsonl` có `stop` `app_exit`, model giả không nhận ping nào sau đó. |
| KH-50 | 34, 46 | `kh46_keepwarm_stop.rs` | Ba ca, mỗi ca giữ ấm sẵn, đổi lúc T+60 phút, rồi `tick` tới T+8 giờ: tắt `keepwarm` thì `stop` `keepwarm_off`; tắt `keep` thì `stop` `keep_off`; `keep::delete` thì `stop` `deleted`. Không ping nào sau dòng `stop`. |
| KH-51 | 34 | `kh51_keepwarm_turn.rs` | Lý do `new_turn`: giữ ấm sẵn; J2 bắt đầu lượt lúc T+60 phút, model giả `delay_ms` 2000: `stop` `new_turn` ghi trước yêu cầu đầu của J2; không ping trong lúc J2 chạy. J2 xong: có `start` mới; tiền ping của lần mới bắt đầu từ 0 và trần hòa vốn tính theo số đệm của J2. |
| KH-52 | 34 | `kh51_keepwarm_turn.rs` | Lý do `config_changed`: giữ ấm sẵn, đổi model id của module; lần khác thêm công cụ `write`. `tick` kế ghi `stop` `config_changed`, không ping. |
| KH-53 | 34 | `kh53_keepwarm_fail.rs` | Lý do `miss`: ping 1 nhận `cache_read` 0, `cache_write` 100 000: dòng ping `result` `miss`, rồi `stop` `miss`; không ping 2. |
| KH-54 | 34 | `kh53_keepwarm_fail.rs` | Lý do `errors`: ping 1 nhận 500: dòng `error`; không có yêu cầu nào khác trong cùng `tick` hay tới T+99 phút; ping 2 lúc T+100 phút nhận 500: `stop` `errors`. Ca khác: ping 1 lỗi, ping 2 thành công, ping 3 lỗi: không dừng. |
| KH-55 | 34, 36 | `kh53_keepwarm_fail.rs` | Lý do `cold`: giữ ấm sẵn, `tick` lúc T+40 phút rồi lúc T+130 phút (máy ngủ): không gửi ping, ghi `stop` `cold`. |
| KH-56 | 35 | `kh56_keepwarm_limit.rs` | `settings.json` không có `keepwarm_max`: `Settings` cho 3. Bốn hội thoại đủ điều kiện (bốn khóa): ba có `start`, thứ tư có `keepwarm.reason` `full` và không ping. Một lần giữ ấm dừng: thứ tư vẫn không ping qua 10 `tick`; lượt kế của khóa thứ tư xong thì có `start`. `keepwarm_max` 1: chỉ một hội thoại được ping. |
| KH-57 | 36 | `kh56_keepwarm_limit.rs` | Dựng `Keepwarm` mới từ đĩa (như mở lại ứng dụng). Hội thoại có lần gọi cuối 30 phút trước, `keepwarm` bật: ping lúc lần gọi cuối + 50 phút. Lần gọi cuối 70 phút trước: không ping, `stop` `cold`. Module đã tắt `keepwarm`: không ping. |
| KH-58 | 37 | `kh58_keepwarm_cli_cmd.rs` | Context dựng như `ahw run` (`bin/ahw.rs`) không có dịch vụ `ai.keepwarm`. Hai job cùng khóa chạy bằng `ahw run` (tiến trình thật, model giả): job 2 `resume`; không có `keepwarm.jsonl`; model giả nhận đúng số yêu cầu của hai job. |
| KH-59 | 38 | `kh59_keepwarm_log.rs` | Mỗi dòng ping trong `keepwarm.jsonl` có đúng các trường `ts`, `module`, `key`, `model`, `input`, `cache_write`, `cache_read`, `output`, `usd`, `result` (`hit`, `miss`, `error`); dòng `start` và `stop` có `event` và `stop` có `reason`. Sau 3 ping của giữ ấm sẵn: `cost_report` có mục giữ ấm 0,09 USD; tiền của `ai1` và của J1 không đổi so với trước khi ping. |
| KH-60 | 38 | `ahw-app/src/model_cost.rs` | Tab Chi phí với dữ liệu của KH-59 có dòng "Giữ ấm" 0,09 USD, tách khỏi dòng của module `ai1`. |
| KH-61 | 39, N8 | `kh59_keepwarm_log.rs` | Khóa API `sk-kh61-API`; ping nhận 401 với thân lỗi chứa khóa. Dòng ping `error` có `***`, không có khóa. Lời nhắc của J1 có chuỗi `LOI-NHAC-KH61`: chuỗi này và khóa không có trong `keepwarm.jsonl`, `run.log`, sự kiện. |
| KH-62 | 51 | `kh40_keepwarm_start.rs` | `keepwarm_cap_usd` 0: không có `start`, `keepwarm.reason` `cap_zero`, model giả không nhận ping nào tới T+8 giờ. |
| KH-63 | 57 | `kh53_keepwarm_fail.rs` | `ModelOptions.reasoning_enabled` true: yêu cầu của J1 có `thinking`; thân ping không có `thinking`, `stream`, `tool_choice` và có `max_tokens` 0. Model giả trả 400 cho `max_tokens` 0: dòng `error`, không gửi lại ngay; ping ở chu kỳ sau có `max_tokens` 1 (plan mục 5; AI đề xuất, `tasks.md` Analyze mục 17). |
| KH-64 | N6, N9 | `kh64_keepwarm_jobs.rs` | Trong lúc giữ ấm sẵn có ping lỗi 500: một job khóa khác chạy đúng như test G4 về hủy, `timeout_s`, `retry`, `max_steps`; không job nào đổi trạng thái vì ping. Job đứng chờ plugin (`ahw-test-plugin wait75`): tệp `state/parked/<module>/<job>.json` giống từng byte trước và sau 10 `tick`; dòng `resume` của plugin cho job chạy tiếp như hôm nay. |
| KH-65 | 12 | `kh40_keepwarm_start.rs` | `keepwarm::spawn` với đồng hồ giả, không job nào chạy: hội thoại hết hạn lúc H; tới H+1 giờ tệp đã bị xóa. |
| KH-66 | 35 | `ahw-app/src/settings.rs` | Trang Cài đặt có ô số "Số hội thoại giữ ấm cùng lúc" giá trị 3; nhập 1 thì `settings.json` có `keepwarm_max` 1; nhập 0 hoặc chữ thì báo lỗi `role="alert"`, không lưu (AI đề xuất). |

## B4: model `cli`

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| KH-67 | 40 | `kh67_cli_resume.rs` | Model `cli` là `ahw-test-plugin cli session`, `resume_args` `["--resume","{session}","--fork-session"]`. J1 trả `session_id` `s-1`: tệp hội thoại có danh sách `[{job: J1, session: "s-1"}]` và không có chữ nào của lời nhắc. J2: tham số CLI giả nhận có `--resume s-1 --fork-session`; stdin chỉ có lời nhắc của J2, không có lời nhắc hệ thống hay lời nhắc của J1. J2 trả `s-2`: danh sách thêm `{job: J2, session: "s-2"}`. |
| KH-68 | 40 | `ahw-app/src/models_page.rs` | Tạo model `cli` cho Claude Code (lệnh bắt đầu bằng `claude`): `resume_args` điền sẵn `["--resume","{session}","--fork-session"]`, trường mã phiên là `session_id`. Model `cli` khác: để trống. |
| KH-69 | 41 | `kh67_cli_resume.rs` | Ba ca, J2 xong không lỗi ở mỗi ca. `cli no-session`: J2 không có `--resume`, `ai_keep` `fresh` `no_session`. Model không có `resume_args`: `fresh` `no_resume`. `cli session-gone`: CLI chạy hai lần trong lượt (lần đầu có `--resume`, lần sau không), `fresh` `session_missing`. |
| KH-70 | 42, 10, 13 | `kh70_cli_keep.rs` | Model `cli`, `context_tokens` 100, lời nhắc 5 000 ký tự có `LOI-NHAC-KH70`: không có lần gọi tóm tắt; tệp hội thoại không chứa `LOI-NHAC-KH70`. `keep::delete`: tệp bị xóa, `<tmp>/cli-sessions/s-1` còn. Đồng hồ giả +8 giờ+1 ms: J2 `expired`, không `--resume`. Đổi model id: `model_changed`. Thêm công cụ: `tools_changed`. |
| KH-71 | 42, 11, 55 | `kh70_cli_keep.rs` | J2 lỗi (CLI giả thoát lỗi sau khi in `s-2`): danh sách vẫn chỉ có `s-1`; `retry` J2 có `--resume s-1`. Dựng sẵn tình huống điều 55 (mục cuối mang mã J2, J2 chưa xong): chạy lại J2 có `--resume` với phiên của J1; khi xong danh sách có đúng một mục J2. |
| KH-72 | 14, 42 | `kh70_cli_keep.rs` | Hai job cùng khóa, CLI giả chờ 1 giây mỗi lần: không lúc nào có hai tiến trình CLI của khóa đó cùng chạy (tệp ghi giờ vào, ra của CLI giả không chồng nhau); job sau có `--resume` với phiên job trước trả. |
| KH-73 | 43 | `kh73_cli_cost.rs` | J1: CLI báo `usage` `{input_tokens:50, cache_creation_input_tokens:3000, cache_read_input_tokens:0, output_tokens:20}`, `total_cost_usd` 0,10. J2: `cache_read_input_tokens` 3000, `total_cost_usd` 0,25 (cộng dồn phiên). `ai_cache` J1 `{input:50, cache_write:3000, cache_read:0, output:20}`, J2 có `cache_read` 3000. `cost_report`: J1 0,10 USD, J2 0,15 USD. CLI không báo `total_cost_usd`: tiền tính theo giá như KH-34. |
| KH-74 | N1, N2 | `kh73_cli_cost.rs` | `a03_ai_cli.rs` qua không sửa. Model `cli` chưa bật `keep`: tham số và stdin CLI giả nhận y như trước G12 (tệp mẫu). |
| KH-75 | 44 | `kh73_cli_cost.rs` | `Cli::keepwarm_invocation` cho phiên `s-1`: tham số có `--resume s-1 --fork-session --no-session-persistence -p .` và đúng các cờ công cụ như dòng lệnh của lượt; không có lời nhắc của job. |

## B5: module "Kết thúc hội thoại", giao diện, lệnh `ahw`

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| KH-76 | 52, K17 | `kh76_end_conversation.rs` | `register_ai` đăng ký kiểu `end_conversation`; `registry::register_builtins` trả đúng số như trước G12 (test đếm qua không sửa). Module có một cổng vào, một cổng ra, cấu hình `target`, `key`. Job vào `{"a":1,"b":"x"}` thì ra đúng `{"a":1,"b":"x"}`. |
| KH-77 | 53 | `kh76_end_conversation.rs` | Hội thoại (`ai1`, `D-1`) đang giữ ấm; job có `ma` `D-1` qua `end_conversation` (`target` `ai1`, `key` `{{in.ma}}`): tệp hội thoại bị xóa; `keepwarm.jsonl` có `stop` `ended`; không ping sau đó; job có `ai_keep` `end`. Không có hội thoại khớp: job đi tiếp, `ai_keep` lý do `none`. Khóa rỗng sau khi thay: lý do `bad_key`. Không job nào lỗi. |
| KH-78 | 54 | `kh76_end_conversation.rs`, `ahw-app/src/inspector.rs` | `target` là module đã xóa, hoặc là module `script`: job đi tiếp, `ai_keep` lý do `bad_target`, hội thoại của `ai1` còn. Bảng thuộc tính của `end_conversation` có thông báo `role="alert"` với câu ở mục "Câu chữ"; ô chọn `target` chỉ liệt kê module `ai` của workflow. |
| KH-79 | 48, 46, K19 | `kh79_conversations_cmd.rs` | `Command::ListConversations` trả với mỗi hội thoại: module, khóa, ms còn lại, số lượt, đang giữ ấm hay lý do, số ping, tiền ping. `Command::DeleteConversation` với một khóa xóa đúng một tệp; với tất cả thì xóa mọi tệp của module; xóa làm giữ ấm dừng `deleted`. |
| KH-80 | 48 | `kh79_conversations_cmd.rs` | `ahw conversations <wf> list` (tiến trình thật): một dòng mỗi hội thoại, có module, khóa, số lượt. `delete ai1 D-1` xóa tệp và in câu xác nhận. `delete ai1 --all` xóa cả module. Khóa không có: mã thoát khác 0, thông báo tiếng Việt. |
| KH-81 | 45, 1, 2, 4, 30 | `ahw-app/src/inspector.rs` | Bảng thuộc tính của module `ai` có: ô chọn "Giữ hội thoại"; ô "Khóa hội thoại" và dòng giải thích; ô số "Giữ trong (giờ)" có `min="1"` `max="72"`; ô chọn "Giữ ấm"; ô số "Trần chi phí ping (USD)"; ô chọn trần hòa vốn. Đổi từng ô thì cấu hình có đúng khóa `keep`, `keep_key`, `keep_hours`, `keepwarm`, `keepwarm_cap_usd`, `keepwarm_breakeven`. "Giữ hội thoại" tắt: năm ô kia có `disabled` (AI đề xuất). |
| KH-82 | 46 | `kh79_conversations_cmd.rs` | J2 đang chạy (model giả `delay_ms` 2000) thì xóa hội thoại của khóa nó: J2 xong; tệp được ghi lại gồm lượt của J1 mà J2 đã nạp và lượt của J2 (AI đề xuất). |
| KH-83 | 46 | `ahw-app/src/inspector.rs` | Hai hội thoại (đồng hồ giả): mỗi dòng có khóa, "còn 7 giờ 10 phút", "2 lượt", "Đang giữ ấm" hoặc "Không giữ ấm: <lý do>", "3 ping, 0,0900 USD", nút Xóa; có nút "Xóa tất cả". Bấm Xóa hiện hộp xác nhận; chỉ sau khi xác nhận mới gọi `DeleteConversation`; Hủy thì không gọi. |
| KH-84 | 31, 35, 42, 44, 51 | `ahw-app/src/inspector.rs` | Dòng của hội thoại có lý do `no_cache`, `full`, `cap_zero`, `unknown_ttl`, `cli_no_cache` hiện đúng câu ở mục "Câu chữ". Module dùng model `cli`: cạnh "Giữ ấm" có câu của điều 44 khi CLI không báo số đệm; dưới danh sách có câu của điều 42. |
| KH-85 | 47 | `ahw-app/src/inspector.rs` | Tệp hội thoại có `cold_write_usd` 0,0075, module chưa bật Giữ ấm: bảng thuộc tính có dòng gợi ý chứa "0,0075 USD"; không có hộp thoại; `keepwarm` vẫn false. Module đã bật Giữ ấm: không có dòng gợi ý. |
| KH-86 | 44 | `kh86_cli_keepwarm.rs` | Model `cli session` có báo `cache_read_input_tokens`, `keepwarm` bật: tới giờ ping, CLI giả nhận đúng tham số của KH-75; ping báo đọc đệm 0 thì `stop` `miss` sau đúng 1 ping. `cli plain` (không báo số đệm): không có `start`, `keepwarm.reason` `cli_no_cache`. |
| KH-87 | 49 | `ahw-app/src/a11y.rs` | HTML của bảng thuộc tính `ai` (KH-81, KH-83), hộp xác nhận xóa, bảng thuộc tính `end_conversation`, ô cài đặt KH-66, ba ô giá đệm KH-33: qua `assert_controls_named`; không phần tử mới nào có `tabindex="-1"`; thứ tự Tab theo thứ tự hiện. |
| KH-88 | 49 | `ahw-app/src/a11y.rs`, `ahw-app/assets/app.css` | Mọi khóa chữ mới trong `strings.rs` không chứa từ cũ đã thay bằng "module" (kiểm như `a11y.rs` đang làm). Lớp CSS mới chỉ dùng biến màu theme (không mã màu cứng), không đặt `width` hay `min-width` cố định lớn hơn 375 px. |
| KH-89 | N11, N12 | `kh89_g12_words.rs` | Tìm trong `ai/keep.rs`, `ai/keep_compact.rs`, `ai/keepwarm.rs`, lời nhắc tóm tắt và các khóa chữ mới của `strings.rs`: không có "Teams", "OHTA", "đơn hàng", "mã đơn". Tìm trong mọi tệp `crates/ahw-core/tests/kh*.rs`: không có địa chỉ `http` nào ngoài `127.0.0.1`. |
| KH-90 | bước 7 | `ahw-app/src/strings.rs` | Mỗi chữ trong mục "Câu chữ" có trong `strings.rs` đúng nguyên văn. |
| KH-91 | 7, 29, 38, 53 | `kh91_g12_flow.rs` | Kịch bản trọn: J1 làm lượt đầu ở `ai1` (giữ ấm sẵn); 2 ping; J2 lúc T+110 phút nối tiếp, đọc đệm 100 000; J2 đi qua `end_conversation`; `tick` tới T+8 giờ không ping. `cost_report`: tiền của J1, J2 và mục giữ ấm 0,06 USD đúng theo giá ở Quy ước. |

## Tay (bước 9)

| Mã | Điều | Việc | Thì |
|---|---|---|---|
| KH-M1 | 45, 46, 47, 49 | Mở bảng thuộc tính module `ai` có hai hội thoại đang giữ và một dòng gợi ý, ở theme sáng, theme tối, cửa sổ 375 px | Đọc rõ chữ, không cuộn ngang, nút Xóa không tràn, focus ring thấy được |
| KH-M2 | 49 | Chỉ dùng bàn phím: Tab qua sáu ô, Space bật tắt, nhập số, Enter trên Xóa, Esc trong hộp xác nhận | Tới được mọi điều khiển; Esc hủy, không xóa |
| KH-M3 | 36 | Model thật, bật Giữ ấm, chạy một job; ẩn cửa sổ xuống khay 55 phút; thoát qua menu khay; mở lại trong 1 giờ. Tốn tiền thật nhỏ: PO quyết có chạy không (AI đề xuất) | Lúc ẩn: `keepwarm.jsonl` có dòng ping. Sau thoát: không dòng mới. Mở lại: ping chạy tiếp |
| KH-M4 | 28, 38 | Tab Chi phí của workflow có ping và lượt đọc đệm, hai theme, 375 px | Cột "Đọc đệm", "Ghi đệm" và dòng "Giữ ấm" đọc được, số khớp `keepwarm.jsonl` |
| KH-M5 | 48 | `ahw conversations` trên dữ liệu thử `D:\dev\ahw-test` | `list` khớp bảng thuộc tính; `delete` làm dòng biến mất ở giao diện |
| KH-M6 | 52, 53, 54 | Kéo module "Kết thúc hội thoại" lên canvas, chọn module đích, nối sau một module của plugin, chạy một job; rồi xóa module đích | Hội thoại biến mất khỏi danh sách; khi đích bị xóa, bảng thuộc tính báo lỗi |
| KH-M7 | 40, 41 | Claude Code CLI thật: hai job cùng khóa (mỗi job một thư mục làm việc). Tốn hạn mức: PO quyết có chạy không | J2 nối được phiên của J1; nếu không, nhật ký ghi `session_missing` và J2 vẫn xong (checklist mục chưa kiểm được) |

## Câu chữ (AI đề xuất, PO khóa nguyên văn)

Checklist để lại câu chữ các nhãn mới cho bước 7. Khóa nguyên văn những câu dưới đây; `{...}` là chỗ thay số.

| Chỗ | Chữ |
|---|---|
| `keep` | Giữ hội thoại |
| `keep_key` | Khóa hội thoại |
| Giải thích dưới `keep_key` | Job có cùng khóa nối tiếp hội thoại của nhau. Để trống thì mỗi job bắt đầu từ đầu. |
| `keep_hours` | Giữ trong (giờ) |
| `keepwarm` | Giữ ấm |
| `keepwarm_cap_usd` | Trần chi phí ping (USD) |
| `keepwarm_breakeven` | Dừng khi giữ ấm không còn rẻ hơn ghi lại |
| Danh sách | Hội thoại đang giữ; Xóa; Xóa tất cả; còn {giờ} giờ {phút} phút; {n} lượt; {n} ping, {usd} USD; Đang giữ ấm; Không giữ ấm: {lý do} |
| Hộp xác nhận | Xóa hội thoại của khóa {khóa}? Job sau sẽ bắt đầu từ đầu. / Xóa mọi hội thoại module này đang giữ? |
| Lý do dừng (điều 34, 50, 53) | `expired` hết hạn giữ; `breakeven` giữ ấm không còn rẻ hơn ghi lại; `cap` đã tới trần chi phí ping; `app_exit` ứng dụng thoát; `keepwarm_off` đã tắt Giữ ấm; `keep_off` đã tắt Giữ hội thoại; `deleted` hội thoại đã bị xóa; `new_turn` có lượt mới tại module; `config_changed` đổi model hoặc công cụ; `miss` ping trượt đệm; `errors` hai ping liền nhau lỗi; `cold` đệm đã nguội; `ended` module Kết thúc hội thoại đã chạy |
| Lý do không giữ ấm (điều 31, 35, 44, 51) | `no_cache` lượt vừa rồi không dùng đệm; `full` đã đủ {n} hội thoại được giữ ấm cùng lúc; `cap_zero` trần chi phí ping bằng 0; `unknown_ttl` không biết thời hạn đệm của model này; `cli_no_cache` Model kiểu cli này chỉ nối tiếp phiên, không giữ ấm. |
| Nhật ký job (điều 3, 16 đến 20, 41, 53) | `resume` Nối tiếp hội thoại {khóa}, {n} lượt cũ; `none` Bắt đầu mới: chưa có hội thoại; `expired` Bắt đầu mới: hội thoại đã hết hạn; `model_changed` Bắt đầu mới: đổi model; `tools_changed` Bắt đầu mới: đổi công cụ; `unreadable` Bắt đầu mới: không đọc được tệp hội thoại; `too_long` Bắt đầu mới: hội thoại quá dài, tóm tắt không được; `bad_key` Không giữ hội thoại: khóa rỗng hoặc dài quá 200 ký tự; `too_big` Không lưu hội thoại: quá 10 MB; `no_session` Bắt đầu phiên mới: CLI không trả mã phiên; `no_resume` Bắt đầu phiên mới: model không khai cách nối tiếp; `session_missing` Bắt đầu phiên mới: CLI không còn phiên cũ; `end` Đã kết thúc hội thoại {khóa} của module {module}; `bad_target` Module đích không còn trong workflow hoặc không phải module ai |
| Điều 42 | Nội dung hội thoại nằm ở nơi lưu của CLI. Xóa ở đây chỉ làm ứng dụng quên mã phiên, không xóa tệp của CLI. |
| Điều 47 | Lượt vừa rồi phải ghi lại đệm, tốn {usd} USD. Bật Giữ ấm để đệm còn ấm trong lúc chờ. |
| Tab Chi phí | Đọc đệm; Ghi đệm; Giữ ấm |
| Trang Models | Giá đọc đệm; Giá ghi đệm 5 phút; Giá ghi đệm 1 giờ; Thời hạn đệm (phút) |
| Trang Cài đặt | Số hội thoại giữ ấm cùng lúc |
| Module mới | Kết thúc hội thoại; Module AI đích; Khóa hội thoại |

## Không có test tự động

- **Điều 36, phần "cửa sổ ẩn xuống khay thì ping vẫn chạy":** test lõi không dựng được khay. KH-49 kiểm luồng chỉ dừng khi có `Shutdown`; ẩn cửa sổ thử tay ở KH-M3.
- **Điều 49, phần hiển thị đúng ở hai theme và 375 px:** test dựng HTML không vẽ. KH-88 kiểm biến màu và chiều rộng; nhìn thật ở KH-M1, KH-M4.
- **Hành vi thật của nhà cung cấp** (đệm có trúng thật không, `max_tokens: 0` có được nhận không, `--resume` ở thư mục khác): N11 cấm gọi API thật trong test. Lưới an toàn có test: KH-53 (trượt đệm thì dừng), KH-63 (bị từ chối thì lùi), KH-69 (không nối được thì phiên mới). Thử thật ở KH-M3, KH-M7 nếu PO chọn chạy.

## Điều → mã test

| Điều | Test |
|---|---|
| 1 | KH-01, KH-81 |
| 2 | KH-02, KH-81 |
| 3 | KH-03, KH-21 |
| 4 | KH-04, KH-81 |
| 5 | KH-05 |
| 6 | KH-06 |
| 7 | KH-07, KH-91 |
| 8 | KH-08, KH-21 |
| 9 | KH-09 |
| 10 | KH-10, KH-70 |
| 11 | KH-11, KH-71 |
| 12 | KH-10, KH-12, KH-65 |
| 13 | KH-13, KH-21, KH-70 |
| 14 | KH-14, KH-15, KH-72 |
| 15 | KH-16, KH-38 |
| 16 | KH-17, KH-21 |
| 17 | KH-18 |
| 18 | KH-19, KH-21 |
| 19 | KH-20 |
| 20 | KH-03, KH-07, KH-08, KH-13, KH-17, KH-19, KH-21 |
| 21 | KH-05 |
| 22 | KH-22 |
| 23 | KH-23 |
| 24 | KH-26, KH-27, KH-28 |
| 25 | KH-29 |
| 26 | KH-30, KH-31, KH-38 |
| 27 | KH-32, KH-33 |
| 28 | KH-34, KH-35, KH-36, KH-M4 |
| 29 | KH-37, KH-91 |
| 30 | KH-02, KH-40, KH-81 |
| 31 | KH-41, KH-44, KH-84 |
| 32 | KH-42 |
| 33 | KH-43, KH-44, KH-45 |
| 34 | KH-02; mỗi lý do một ca: `expired` KH-46, `breakeven` KH-47, `cap` KH-48, `app_exit` KH-49, `keepwarm_off` `keep_off` `deleted` KH-50, `new_turn` KH-51, `config_changed` KH-52, `miss` KH-53, `errors` KH-54, `cold` KH-55 |
| 35 | KH-56, KH-66, KH-84 |
| 36 | KH-49, KH-55, KH-57, KH-M3 |
| 37 | KH-58 |
| 38 | KH-59, KH-60, KH-91, KH-M4 |
| 39 | KH-61 |
| 40 | KH-67, KH-68, KH-M7 |
| 41 | KH-69, KH-M7 |
| 42 | KH-70, KH-71, KH-72, KH-84 |
| 43 | KH-73 |
| 44 | KH-75, KH-84, KH-86 |
| 45 | KH-81, KH-M1 |
| 46 | KH-50, KH-79, KH-82, KH-83, KH-M1 |
| 47 | KH-37, KH-85, KH-M1 |
| 48 | KH-79, KH-80, KH-M5 |
| 49 | KH-87, KH-88, KH-M1, KH-M2 |
| 50 | KH-02, KH-47, KH-48 |
| 51 | KH-62, KH-84 |
| 52 | KH-76, KH-M6 |
| 53 | KH-77, KH-91, KH-M6 |
| 54 | KH-78, KH-M6 |
| 55 | KH-24, KH-71 |
| 56 | KH-13 |
| 57 | KH-63 |
| N1 | KH-25 (cuối mỗi việc), KH-31, KH-35, KH-74 |
| N2 | KH-01, KH-02, KH-28, KH-74 |
| N3 | KH-40 |
| N4 | KH-35 |
| N5 | KH-40 |
| N6 | KH-45, KH-64 |
| N7 | KH-26 |
| N8 | KH-22, KH-61 |
| N9 | KH-64 |
| N10 | KH-39 |
| N11 | Quy ước chung (mọi test), KH-89 |
| N12 | KH-89 |
