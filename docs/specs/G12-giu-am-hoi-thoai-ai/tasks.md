# Tasks G12 (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc là một issue, một nhánh từ `staging`, một PR vào `staging`, dưới 1500 dòng. Năm việc khớp năm PR của `plan.md` mục 4. Test của từng việc ở `tests.md`; viết test trước, phải đỏ, rồi mới viết code. Cuối mỗi việc chạy `cargo test --workspace` và dán kết quả vào PR (plan mục 6), vì đó cũng là test KH-25 (N1).

Đọc mã tại `origin/staging` ngày 16/12/2026. Tên hàm, kiểu, sự kiện mới dưới đây là AI đề xuất, trừ chỗ đã có trong plan.

## B1. Lõi giữ và nối tiếp hội thoại cho model API (PR 1)

- **Tệp chạm:**
  - `ahw-core/src/ai/keep.rs` (mới): `Clock`, `SystemClock`, `FakeClock`; `SavedMessage`; đọc, ghi (`store::write_atomic`), hạn giữ, `last_job`; khóa trong tiến trình cộng tệp `<băm>.lock`; `sweep`; `delete`.
  - `ahw-core/src/ai/keep_compact.rs` (mới): tóm tắt khi dài, `cut_point` và 80% lấy ý từ `assistant/compact.rs`.
  - `ahw-core/src/ai/mod.rs`: `Config` thêm sáu trường; `converse` thay `vec![Message::User(prompt)]` bằng "lượt đã giữ + lời nhắc" khi nối tiếp; lấy khóa trước khi đồng hồ `timeout_s` chạy; lưu lượt trước khi engine ghi `done.json`.
  - `ahw-core/src/registry.rs`: sáu ô ngoài `BlockType::config` theo mẫu `retry_field()`: `keep`, `keep_key`, `keep_hours`, `keepwarm`, `keepwarm_cap_usd`, `keepwarm_breakeven`. Ba ô giữ ấm chỉ được lưu ở đây; B3 mới dùng.
  - `ahw-core/src/events.rs`: sự kiện mới `AiKeep { action, key, turns, reason }`; thêm nhánh ở các `match` trên `EventKind` trong `src` (`status.rs`, `state.rs`, `report.rs`, `cost.rs`).
  - `ahw-core/src/engine.rs`: gọi `keep::sweep` lúc `Engine::open`. `ahw-core/src/bin/ahw.rs`: `run_forever` gọi `sweep` mỗi giờ.
  - `ahw-core/tests/support/fake_model.rs`: thêm trường đệm vào `Step`, mặc định 0 (xem Analyze mục 5).
- **Quyết định:** K1 đến K6, K15, K16, K18 (phần lõi và `ahw run`).
- **Điều:** 1 đến 23, 55, 56. Phần mặc định của ô giữ ấm ở điều 30, 34, 50 (chỉ giá trị mặc định).
- **Test:** KH-01 đến KH-25.
- **Trước nó:** không có. Làm đầu tiên.

## B2. Đệm và chi phí (PR 2)

- **Tệp chạm:**
  - `ahw-core/src/ai/provider.rs`: `Anthropic::with_cache(ttl)`; `body` đổi `system` sang mảng các phần nội dung và đặt `cache_control` chỉ khi `with_cache` được gọi; trait `Provider` thêm `complete_detailed` trả `(Response, CacheUsage)`, bản mặc định trả 0; `Anthropic`, `OpenAi` ghi đè để đọc số đệm.
  - `ahw-core/src/ai/mod.rs`: chọn `ttl` 5 phút hoặc 1 giờ theo `keepwarm`; ghi `AiCache` sau `AiCall` khi bật `keep` hoặc có số đệm lớn hơn 0; ghi `cold_write_usd` vào tệp hội thoại.
  - `ahw-core/src/events.rs`: sự kiện mới `AiCache`; thêm nhánh ở các `match` như B1.
  - `ahw-core/src/ai/models.rs`: `price_cache_read`, `price_cache_write_5m`, `price_cache_write_1h`, `cache_ttl_min` ở `models-options.json`. `ModelDef` không thêm trường.
  - `ahw-core/src/ai/cost.rs`: ghép `AiCall` với `AiCache` ngay sau nó để tính tiền.
  - `ahw-app/src/models_page.rs`: ba ô giá đệm, điền sẵn theo hệ số khi tạo model `anthropic`.
  - `ahw-app/src/model_cost.rs`: hai cột "Đọc đệm", "Ghi đệm" trong tab Chi phí.
- **Quyết định:** K7 đến K10.
- **Điều:** 24 đến 29; N4, N7, N10.
- **Test:** KH-26 đến KH-39.
- **Trước nó:** B1 (cần tệp hội thoại, ô `keep`, `keepwarm`).

## B3. Giữ ấm cho model API (PR 3)

- **Tệp chạm:**
  - `ahw-core/src/ai/keepwarm.rs` (mới): `Keepwarm::tick(now)`, lịch ping, trần hòa vốn, trần tuyệt đối, mọi lý do dừng, nhật ký `keepwarm.jsonl`; `keepwarm::spawn` chạy `tick` mỗi 60 giây và gọi `keep::sweep` mỗi giờ, dừng theo `Shutdown`.
  - `ahw-core/src/ai/provider.rs`: thân ping của `anthropic` (`max_tokens: 0`, không `stream`, không thinking, không `tool_choice`; lùi về `max_tokens: 1` ở chu kỳ sau nếu bị từ chối) và `openai` (`max_completion_tokens: 1`).
  - `ahw-core/src/ai/keep.rs`: trạng thái giữ ấm trong tệp hội thoại (`keepwarm: {...}` của K2); `delete` và lượt mới báo dừng.
  - `ahw-core/src/ai/cost.rs`: mục "giữ ấm" đọc từ `keepwarm.jsonl`.
  - `ahw-core/src/settings.rs`: `Settings.keepwarm_max`, mặc định 3.
  - `ahw-app/src/main.rs`: gắn dịch vụ `ai.keepwarm`, gọi `keepwarm::spawn`. `bin/ahw.rs` không gắn.
  - `ahw-app/src/settings.rs`: ô "Số hội thoại giữ ấm cùng lúc".
  - `ahw-app/src/model_cost.rs`: dòng "Giữ ấm" trong tab Chi phí.
- **Quyết định:** K11 đến K13; K18 phần "mỗi giờ trong luồng giữ ấm".
- **Điều:** 30 đến 39, 50, 51, 57; phần "mỗi giờ khi ứng dụng mở" của điều 12; N3, N5, N6, N9.
- **Test:** KH-40 đến KH-66.
- **Trước nó:** B2 (cần số đệm, giá đệm, `ttl` 1 giờ).

## B4. Model `cli` (PR 4)

- **Tệp chạm:**
  - `ahw-core/src/ai/models.rs`: `ModelOptions.resume_args` (ví dụ `["--resume", "{session}", "--fork-session"]`) và trường đọc mã phiên.
  - `ahw-core/src/ai/provider.rs`: `build_invocation` thêm `resume_args` khi có mã phiên; `parse_cli` đọc `session_id`, `total_cost_usd` và số đệm qua `complete_detailed`; chạy lại một lần không `--resume` khi CLI báo lỗi lúc nối phiên; `Cli::keepwarm_invocation` (dòng lệnh ping của K14, B5 mới nối vào lịch).
  - `ahw-core/src/ai/keep.rs`: với `cli`, tệp hội thoại chỉ giữ danh sách `{job, session}` của từng lượt, không giữ nội dung; bỏ tóm tắt, dung lượng, che bí mật (điều 42).
  - `ahw-core/src/ai/cost.rs`: tiền của lượt CLI bằng `total_cost_usd` mới trừ số đã lưu ở lượt trước.
  - `ahw-core/src/bin/ahw-test-plugin.rs`: chế độ CLI giả mới `cli session`, `cli session-gone`, `cli no-session`, `cli plain`.
  - `ahw-app/src/models_page.rs`: điền sẵn `resume_args` cho Claude Code.
- **Quyết định:** K14 (theo spec điều 44 đã sửa và plan mục 5, không chờ S2).
- **Điều:** 40 đến 43; phần dòng lệnh ping của điều 44; điều 10 đến 14 và 55 cho `cli`.
- **Test:** KH-67 đến KH-75.
- **Trước nó:** B1. Làm song song với B2.

## B5. Module "Kết thúc hội thoại", giao diện, lệnh `ahw`, bước 9 (PR 5)

- **Tệp chạm:**
  - `ahw-core/src/registry.rs`: kiểu `end_conversation` (cổng vào, cổng ra, cấu hình `target`, `key`), đăng ký ở các chỗ gọi `register_ai` (`ahw-app/src/main.rs`, `bin/ahw.rs`), không thêm vào `register_builtins`.
  - `ahw-core/src/command.rs`: `Command::ListConversations`, `Command::DeleteConversation`.
  - `ahw-core/src/bin/ahw.rs`: `ahw conversations <workflow> [list|delete <module> [<khóa>|--all]]`.
  - `ahw-core/src/ai/keepwarm.rs`: nối dòng lệnh ping của B4 vào lịch giữ ấm; lý do `cli_no_cache`.
  - `ahw-app/src/inspector.rs`, `ahw-app/src/config_form.rs`: sáu ô của điều 45, danh sách hội thoại đang giữ, hộp xác nhận xóa, dòng gợi ý của điều 47, câu của điều 42 và 44, bảng thuộc tính của `end_conversation`.
  - `ahw-app/src/strings.rs`, `ahw-app/assets/app.css`, `ahw-app/src/a11y.rs`.
  - `docs/specs/G12-giu-am-hoi-thoai-ai/converge.md` (bước 9).
- **Quyết định:** K17, K19.
- **Điều:** 45 đến 49, 52 đến 54; phần ping CLI của điều 44; phần giao diện của điều 31, 35, 42, 51; N12.
- **Test:** KH-76 đến KH-91, KH-M1 đến KH-M7.
- **Trước nó:** B3 (lịch giữ ấm, lý do dừng) và B4 (dòng lệnh ping CLI).

## Thứ tự

```
B1 → B2 → B3 → B5
B1 → B4 ───────→ B5
```

- B1 trước. B2 và B4 song song sau B1. B3 sau B2. B5 sau B3 và B4.
- **B2 và B4 chạm cùng tệp** `ahw-core/src/ai/provider.rs` (B2: `Anthropic`, `OpenAi`, `complete_detailed`; B4: `Cli`, `build_invocation`, `parse_cli`), `ahw-core/src/ai/models.rs` (B2: giá đệm; B4: `resume_args`), `ahw-core/src/ai/cost.rs` và `ahw-app/src/models_page.rs`. Hai việc sửa phần khác nhau của các tệp này. PR nào vào sau thì rebase lên PR trước.
- B2 và B3 cùng chạm `cost.rs`, `model_cost.rs`, `provider.rs`; B3 và B5 cùng chạm `keepwarm.rs`, `ahw-app/src/main.rs`; B1 và B5 cùng chạm `registry.rs`, `keep.rs`. Các cặp này đã nối tiếp nhau nên không đụng.

## Bước 6: Analyze

Soát spec, plan, việc có lệch nhau không. Soát bởi AI ngày 16/12/2026.

| # | Lệch tìm thấy | Xử lý |
|---|---|---|
| 1 | K4 chỉ có năm ô. Điều 50 cần lựa chọn tắt trần hòa vốn ở module: ô thứ sáu | Thêm `keepwarm_breakeven` (mặc định bật) ở B1, cùng chỗ năm ô kia. AI đề xuất tên |
| 2 | K9 ghi `AiCache` sau **mọi** `AiCall`. `a06_ai_steps.rs` (đã khóa) so nguyên dãy loại sự kiện của job, nên sự kiện mới làm vỡ N1 | `AiCache` chỉ ghi khi module bật `keep` hoặc có số đệm lớn hơn 0. Không ghi thì bốn số của điều 26 suy ra được: nhập thường bằng `tokens_in`, hai số đệm bằng 0. Test KH-31 |
| 3 | Spec nhiều chỗ bắt "nhật ký của job ghi lý do" (điều 3, 16, 17, 18, 20, 41, 53), plan không nói ghi vào đâu. `EventKind` không có loại nào cho dòng nhật ký chung | Sự kiện mới `AiKeep { action, key, turns, reason }` ở B1; lý do là mã tiếng Anh, chữ tiếng Việt ở bảng câu chữ của `tests.md`. AI đề xuất |
| 4 | N11 đòi đồng hồ giả. Lõi chưa có đồng hồ thay được; mã đọc giờ trực tiếp | `Clock` và `FakeClock` trong `keep.rs` (B1). `keepwarm.rs` (B3) dùng chung. Test gọi `Keepwarm::tick(now)` thay cho chờ thật. AI đề xuất |
| 5 | Model giả của G4 (`tests/support/fake_model.rs`) không trả số đệm, không nhận ra yêu cầu `max_tokens: 0`. Đây là tệp hỗ trợ của test đã khóa | Thêm trường `cache_read`, `cache_write`, `cache_write_1h` vào `Step`, mặc định 0, chỉ cộng vào `usage`. Không đổi hành vi cho test cũ. Cần PO cho phép khi khóa bước 7 (ghi ở dòng 3 của `tests.md`) |
| 6 | Điều 12 thuộc PR 1, nhưng "xóa trong vòng 1 giờ khi ứng dụng mở" dựa vào luồng giữ ấm của PR 3 (K18) | B1 làm `sweep`, gọi lúc `Engine::open` và mỗi giờ trong `run_forever`. B3 gọi `sweep` mỗi giờ trong luồng giữ ấm. Test KH-12 (B1), KH-65 (B3) |
| 7 | Điều 34 (dừng khi người dùng xóa hội thoại) thuộc PR 3, điều 53 thuộc PR 5, nhưng lệnh xóa (K19) ở PR 5 | Hàm lõi `keep::delete` ở B1; B3 test dừng bằng hàm này; B5 chỉ bọc thành `Command` |
| 8 | Plan K14 vẫn ghi "chỉ bật sau spike S2"; spec điều 44 (sửa ở bước 4) và plan mục 5 nói ping CLI không chờ đo | Theo spec điều 44 và plan mục 5. K14 là chữ cũ chưa sửa |
| 9 | Ping CLI cần cả lịch giữ ấm (B3) và dòng lệnh CLI (B4), mà B4 chạy song song với B2, có thể xong trước B3 | B4 chỉ làm `Cli::keepwarm_invocation` và test dòng lệnh (KH-75). B5 nối nó vào lịch và test trọn (KH-86). B5 vì vậy phải sau cả B4 |
| 10 | Điều 11 và 55 với `cli`: CLI tự ghi lượt dở vào phiên của nó, nên "hội thoại được giữ không đổi" không giữ được nếu nối thẳng vào phiên cũ | Mỗi lần nối phiên dùng `--fork-session`; chỉ lưu mã phiên mới khi lượt xong. Tệp giữ danh sách `{job, session}` của từng lượt, nên điều 55 bỏ được mục cuối. AI đề xuất. Test KH-71 |
| 11 | Trần hòa vốn của điều 50 (giá ghi lại trừ phần chênh 1 giờ) không trừ lần đọc đệm của lượt sửa. Bảng plan mục 0 có trừ. Với số của KH-47 (phần đầu 100 000 token, giá nhập 3 USD): điều 50 cho trần 0,15 USD, tức 5 ping; trừ thêm lần đọc của lượt sửa như bảng mục 0 thì trần 0,12 USD, tức 4 ping | Test KH-47 theo đúng câu chữ điều 50 (spec là chuẩn). Ghi ở dòng KH-47 để PO chọn khi khóa |
| 12 | Plan mục 3 không có `ahw-app/src/model_cost.rs` (tab Chi phí), mà điều 28 và 38 đổi tab này | B2 thêm cột đệm, B3 thêm dòng "Giữ ấm" |
| 13 | K12 ping OpenAI 25 phút "cho GPT-5.6 trở lên", nhưng mã không có cách biết đời model hay thời hạn đệm của một endpoint | Ô `cache_ttl_min` trong `models-options.json` (B2). Trang Models điền 30 cho model OpenAI GPT-5.6 trở lên. Trống thì không ping, lý do `unknown_ttl` (điều 31). AI đề xuất |
| 14 | Điều 26 nói "bốn số", nhưng ghi đệm 5 phút và 1 giờ khác giá (K10) | `AiCache` có thêm `cache_write_1h` là phần 1 giờ của `cache_write`. Bốn số của điều 26 vẫn đủ. AI đề xuất |
| 15 | Điều 27: "ứng dụng điền sẵn" và "để trống thì bằng giá nhập" cùng một ô | Trang Models điền sẵn khi tạo model `anthropic` (hoặc đổi kiểu sang `anthropic` lúc ô trống). Lõi coi ô trống là giá nhập. AI đề xuất |
| 16 | Điều 47 cần số tiền của lần ghi lại đệm nguội; K2 không có chỗ lưu | Trường `cold_write_usd` trong tệp hội thoại, ghi ở B2, hiện ở B5 |
| 17 | Plan mục 5: `max_tokens: 0` bị từ chối thì lùi về `max_tokens: 1`. Điều 34: ping lỗi không gửi lại ngay | Lùi về `max_tokens: 1` ở chu kỳ ping sau, không gửi lại ngay; lần bị từ chối tính là một ping lỗi. AI đề xuất. Test KH-63 |
| 18 | Điều 33 (ping tuân `max_parallel`) và N6 (ping không làm job quá giờ): nếu ping xếp hàng chờ chỗ thì job có thể phải chờ ping | Ping chỉ lấy chỗ trống, không xếp hàng; hết chỗ thì để `tick` sau (60 giây, vẫn trong chu kỳ 50 phút). AI đề xuất. Test KH-45 |
| 19 | Điều 46 nói job đang chạy vẫn lưu lượt khi người dùng xóa hội thoại, không nói lưu những gì | Lưu đúng những gì job đã gửi: các lượt cũ nó đã nạp cộng lượt của nó. AI đề xuất. Test KH-82 |
| 20 | Checklist để lại câu chữ các nhãn mới cho bước 7 | `tests.md` có bảng "Câu chữ" (AI đề xuất) để PO khóa nguyên văn |
| 21 | Điều 45 (ô trên giao diện) ở PR 5, nhưng ô có từ PR 1 | Từ B1 tới B5 chỉ đặt được ô qua `workflow.json` hoặc lớp lệnh chung. Không ảnh hưởng người dùng vì mặc định tắt |
| 22 | K11 đặt luồng giữ ấm trong `ahw-app/src/main.rs`, khó test | Vòng lặp nằm ở lõi (`keepwarm::spawn`), ứng dụng chỉ gọi. AI đề xuất |
| 23 | Plan dòng 3 ghi "điều 1 đến 49"; spec đã có tới 57 | Plan mục 4 đã gán 50 đến 57. Không cần việc |
| 24 | Điều 42 nói điều 13 vẫn áp cho `cli`, mà CLI bỏ qua công cụ của module | Vẫn so tập tên công cụ; đổi thì quên mã phiên (`tools_changed`). Test KH-70 |

Mọi điều từ 1 đến 57 và N1 đến N12 đều có việc (B1 đến B5 ở trên) và có test (bảng "Điều → mã test" cuối `tests.md`). Hai chỗ chưa kiểm được trước khi làm, giữ như checklist: `--resume` của CLI ở thư mục làm việc khác (KH-M7) và ping CLI bằng `--fork-session` có làm mới đệm không (lưới an toàn KH-86). Lệch 5 và 11 cần PO quyết lúc khóa bước 7.
