# G12: Giữ hội thoại AI của một đơn và giữ ấm bộ nhớ đệm, plan (bước 3)

Trạng thái: **PO duyệt ngày 16/12/2026, nhận Q1 đến Q3 theo đề xuất (mục 8); Q4: PO bỏ spike, dùng các mốc trong tài liệu chính thức; mức trần chỉnh được.** Làm theo `spec.md` (điều 1 đến 49, N1 đến N12, "Đã chốt" và "Chốt thêm"). Đọc mã tại `origin/staging` (c74350b) ngày 16/12/2026. Tài liệu nhà cung cấp đọc cùng ngày, liệt kê ở mục 7. Chưa chạy thử gì; nhận định về mã là từ đọc mã.

## 0. Phát hiện cần PO biết trước khi duyệt

**Giữ ấm 8 giờ thường đắt hơn để đệm nguội rồi ghi lại.** Tính theo hệ số giá chính thức của Anthropic (mục 7, A3), đơn vị là giá nhập của phần đầu lời nhắc được đệm:

| Cách | Lượt đầu | Lúc chờ | Lượt sửa | Tổng |
|---|---|---|---|---|
| Không giữ ấm (đệm 5 phút) | ghi 5 phút: 1,25 | 0 | ghi lại: 1,25 | **2,50** |
| Giữ ấm (đệm 1 giờ, ping mỗi 50 phút) | ghi 1 giờ: 2,00 | n ping × 0,10 | đọc: 0,10 | **2,10 + 0,10·n** |

- Giữ ấm rẻ hơn khi n < 4, tức người check trả lời trong khoảng **dưới 3 giờ 20 phút**. Chờ đủ 8 giờ (n ≈ 9) thì giữ ấm tốn 3,00, đắt hơn 2,50.
- Với Opus 5.5 và Sonnet 5.5 (đọc đệm 0,05): hòa vốn ở khoảng 7 giờ 30 phút.
- Với model OpenAI GPT-5.6 trở lên, đệm tự giữ 30 phút và mỗi lần đọc kéo thêm 30 phút; ping thưa hơn nhưng phép tính cùng dạng.
- Với CLI chạy bằng gói thuê bao, không tốn tiền mà tốn hạn mức; đệm mặc định đã là 1 giờ.

Đề xuất (Q1 ở mục 8): thay trần cố định 0,5 USD bằng **trần hòa vốn**: một lần giữ ấm tự dừng khi tổng tiền ping cộng phần chênh của lần ghi 1 giờ sắp vượt giá một lần ghi lại đệm nguội, tính theo giá thật của model và cỡ phần đầu thật. Trần 0,5 USD giữ lại làm trần tuyệt đối.

## 1. Ràng buộc từ test đã khóa

Các kiểu sau được test đã khóa dựng trực tiếp (liệt kê đầy đủ trong báo cáo đọc mã ngày 16/12/2026), nên **không thêm trường** vào chúng (N1):

- `ModelDef {}`: khoảng 30 tệp test, gồm `a01`…`a20`, `ad24`, `as04`, `as30`, `as31`, `e07`, `e11`, `e14`, `e23`, `f4_endpoint`, `qa212`, các `support/*_rig.rs`.
- `Request {}`, `Message::*`: `a01`, `a02`, `a03`, `a07`, `a08`, `a09`, `f4_endpoint`, `qa212`, `ad18_compact`, `as01_session`.
- `EventKind::AiCall {}` dựng đầy đủ không có `..`: `a15_cost_report.rs:37`, `a16_cost_estimate.rs:27`.
- `Response {}`: test đơn vị trong `ahw-app/src/assistant.rs`.

Không bị ràng buộc: `ModelOptions` (mọi chỗ dựng có `..Default`), `Config` riêng của module `ai`, `Settings` (test có `..Default`).

`Engine::config` (`engine.rs:882-886`) báo lỗi cho khóa cấu hình có giá trị `""` hoặc `null`, nên ô "khóa hội thoại" mặc định rỗng không thể nằm trong `BlockType::config`.

## 2. Quyết định (AI đề xuất, có lý do)

- **K1. Hội thoại lưu ở `state/conversations/<module>/<băm FNV-1a của khóa>.json`**, cùng cách đặt tên với `state/sources` của G7 (`engine/sourcing.rs:9-25`). Nằm trong thư mục workflow (điều 21); dọn dữ liệu chạy không đụng `state/` (`retention.rs:61-105`), nhập workflow bỏ `state/` (`catalog.rs:119-129`), nên điều 19 có sẵn. Ghi bằng `store::write_atomic` (điều 23).
- **K2. Nội dung tệp:** `{key, model, tools_hash, keep_hours, updated_ms, last_job, turns: [SavedMessage], cli_session, keepwarm: {...}}`. `SavedMessage` là kiểu mới, chép từ `Message` lúc lưu và đổi ngược lúc đọc, để không thêm `Serialize` hay trường vào `Message` đã khóa.
- **K3. Chạy lại sau khi engine chết giữa chừng (điều 23).** Runner lưu hội thoại trước khi engine ghi `done.json` (`engine.rs:602-646`). Nếu engine chết ở giữa, job chạy lại và hội thoại đã có lượt đó. `last_job` ghi mã job của lượt cuối; job chạy lại thấy `last_job` là chính nó thì bỏ lượt cuối trước khi nối tiếp.
- **K4. Năm ô cấu hình mới nằm ngoài `BlockType::config`**, theo mẫu `retry_field()` (`registry.rs:571-583`, `inspector.rs:230-235`): `keep` (bật/tắt), `keep_key` (chữ, `{{in.*}}` thay bằng `plugin::expand` như `prompt`), `keep_hours` (số, 1 đến 72), `keepwarm` (bật/tắt), `keepwarm_cap_usd` (số). Test `a12_ai_register.rs` chỉ kiểm các khóa đang có nên không vỡ.
- **K5. Chỉ một chỗ đổi trong `converse`** (`ai/mod.rs:177-226`): thay `vec![Message::User(prompt)]` (dòng 182) bằng "các lượt đã giữ + `Message::User(prompt)`" khi được nối tiếp; mọi thứ khác (skill, công cụ, vòng công cụ, luật 95%) giữ nguyên. Đây là chỗ đảo Q13 của G4; khi chưa bật thì đường đi y như cũ (N2).
- **K6. Một job một lúc cho mỗi bộ (module, khóa) (điều 14):** khóa trong tiến trình cộng tệp khóa `<băm>.lock`, lấy TRƯỚC khi đồng hồ `timeout_s` bắt đầu; trong lúc chờ kiểm cờ hủy mỗi 200 ms (điều 14 đòi dừng trong 2 giây). Không xóa tệp khóa khi nhả (bài học từ lỗi N3 của G9).
- **K7. Xin đệm mà không đổi `Request`:** `Anthropic` có thêm `with_cache(ttl)` như `with_options` đã có (`provider.rs:290-294`). `body` đổi `system` sang dạng mảng các phần nội dung (content blocks) và đặt `cache_control` (`ttl` `5m` hoặc `1h`) ở cuối `system` và ở tin cuối của các lượt đã giữ (tối đa 4 điểm, mục 7 A1). Chỉ bật khi module bật Giữ hội thoại (N2, N7).
- **K8. Số token đệm đi kênh riêng:** trait `Provider` có thêm phương thức mặc định `complete_detailed` trả `(Response, CacheUsage)`; bản mặc định trả số đệm bằng 0, nên model giả của test và trợ lý nổi không đổi (N10, N11). `Anthropic`, `OpenAi`, `Cli` ghi đè để đọc `cache_creation_input_tokens`, `cache_read_input_tokens`, `cache_creation.ephemeral_1h_input_tokens` (Anthropic); `prompt_tokens_details.cached_tokens`, `cache_write_tokens` (OpenAI Chat Completions, mục 7 B10).
- **K9. Sự kiện mới `AiCache`** ghi ngay sau mỗi `AiCall` của module `ai`: bốn số token và ba giá đã dùng. `AiCall` giữ nguyên (test đã khóa). `cost.rs` ghép `AiCall` với `AiCache` ngay sau nó để tính lại tiền; run cũ không có `AiCache` tính như hôm nay (N4, điều 28). Các `match` trên `EventKind` trong `src` (`status.rs`, `state.rs`, `report.rs`, `cost.rs`) thêm một nhánh.
- **K10. Giá đệm ở `models-options.json`** (`models.rs:54-83, 260-285`), không ở `ModelDef`: `price_cache_read`, `price_cache_write_5m`, `price_cache_write_1h`. Trang Models điền sẵn theo hệ số chính thức khi biết nhà cung cấp (Anthropic: 0,1 / 1,25 / 2,0 lần giá nhập; Opus 5.5 và Sonnet 5.5 đọc 0,05), để trống thì bằng giá nhập (điều 27). Ba giá thay vì hai: lệch nhỏ so với quyết định 7 của PO, vì ghi 5 phút và ghi 1 giờ khác giá.
- **K11. Ping là dịch vụ mới `ai.keepwarm`**, không dùng tên `ai.ping` (đã là "Thử kết nối", N5). Chỉ ứng dụng desktop gắn dịch vụ này: một luồng tạo trong `main()` (`ahw-app/src/main.rs:154-206`), thức mỗi 60 giây, quét `state/conversations` của các workflow trong `run::Hosts` (`run.rs:124-150`). `ahw run` không gắn nên không ping (điều 37). Ứng dụng thoát thì luồng dừng theo `Shutdown` (điều 36).
- **K12. Ping từng kiểu model (mục 7):**
  - Anthropic: gửi lại đúng tools + system + các lượt đã giữ với `max_tokens: 0`, không `stream`, không thinking, không `tool_choice` (điều kiện để `max_tokens: 0` được nhận). Chỉ tính tiền đọc đệm, không tính phần xuất. Chu kỳ 50 phút cho đệm 1 giờ.
  - OpenAI Chat Completions: không có `prewarm` (chỉ Responses API có). Ping là gửi lại cùng tiền tố với `max_completion_tokens: 1` (o-series không nhận `max_tokens`). Chỉ ping khi lần gọi cuối báo `cached_tokens` > 0; chu kỳ 25 phút (đệm mặc định 30 phút của GPT-5.6 trở lên). Endpoint tương thích khác không biết thời hạn: không ping, giao diện nói lý do (điều 31).
  - CLI: xem K14.
- **K13. Ping không đụng hội thoại:** không thêm lượt, không tạo job, không chạy công cụ, không tính lại hạn giữ (điều 32). Mỗi ping ghi một dòng vào `state/conversations/<module>/keepwarm.jsonl` (nhật ký ping, không có nội dung lời nhắc, điều 38, 39) và một dòng chi phí riêng "giữ ấm" mà tab Chi phí đọc.
- **K14. Model `cli` (điều 40 đến 44):**
  - Nối phiên: `ModelOptions` có thêm `resume_args` (ví dụ `["--resume", "{session}"]`) và cách đọc mã phiên; điền sẵn cho Claude Code theo tài liệu (`--output-format json` trả `session_id`, mục 7 C13). `build_invocation` (`provider.rs:556-611`) thêm phần này khi có mã phiên.
  - Chi phí: khi nối phiên, `total_cost_usd` là tổng cả phiên (mục 7 C14), nên tiền của lượt = tổng mới trừ tổng đã lưu ở lượt trước.
  - Ping CLI: tài liệu không có cách gửi 0 token xuất. Ứng viên là `--resume <id> --fork-session --no-session-persistence -p "."` với đúng bộ cờ công cụ như phiên gốc (đổi công cụ làm mất đệm, mục 7 C16). Tài liệu không nói lần chạy này có làm mới đệm của phiên gốc không: **chỉ bật sau spike S2**. Chưa đo thì `cli` chỉ nối tiếp phiên, không ping (điều 44).
- **K15. Tóm tắt khi dài (điều 15 đến 17):** viết `ai/keep_compact.rs` mới, dùng lại ý `cut_point` và hằng 80% / 16% của `assistant/compact.rs` nhưng không dùng `Compactor` (nó buộc vào `SessionLog` của trợ lý). Lời nhắc tóm tắt chung, không riêng trợ lý. Lần gọi tóm tắt ghi `AiCall` như mọi lần gọi.
- **K16. Che bí mật (điều 22):** dùng `assistant::redact::Redactor::collect` (khóa API của model, cài đặt bí mật của plugin) trước khi ghi tệp hội thoại.
- **K17. Kết thúc hội thoại khi đơn xong ("Chốt thêm" 1):** module dựng sẵn mới **"Kết thúc hội thoại"** (`end_conversation`), cấu hình: module `ai` đích và khóa (`{{in.*}}`). Job đi qua thì hội thoại của (module, khóa) đó bị xóa và giữ ấm dừng. Người dựng workflow đặt nó ngay sau module "Gửi hoàn thành" của plugin. Lý do không làm bằng khai báo trong `plugin.toml`: lõi chưa có kênh nào để module plugin báo việc này (tiến trình nghe bỏ mọi dòng lạ, `listening.rs:153-157`), và module dựng sẵn không có chữ nào riêng của Teams (N12). Đăng ký ở các chỗ `register_ai` đang được gọi (`main.rs:175-185`, `bin/ahw.rs:225, 675-696`), không thêm vào `register_builtins` (bị test đếm).
- **K18. Dọn hội thoại hết hạn (điều 12, 19):** lúc `Engine::open` và mỗi giờ trong vòng của luồng giữ ấm (ứng dụng) hoặc `run_forever` (`ahw run`). Thư mục của module không còn trong `workflow.json` cũng bị xóa.
- **K19. Lệnh chung (điều 48):** `Command::ListConversations`, `Command::DeleteConversation` trong `command.rs`; `ahw conversations <workflow> [list|delete <module> [<khóa>|--all]]`.

## 3. Cấu trúc mã

| Chỗ | Việc |
|---|---|
| `ahw-core/src/ai/keep.rs` (mới) | Đọc, ghi, khóa, hạn, `SavedMessage`, `last_job`, dọn |
| `ahw-core/src/ai/keep_compact.rs` (mới) | Tóm tắt hội thoại dài |
| `ahw-core/src/ai/keepwarm.rs` (mới) | Lịch ping, trần, lý do dừng, nhật ký ping |
| `ahw-core/src/ai/mod.rs` | `Config` thêm năm trường; `converse` nối tiếp; ghi `AiCache` |
| `ahw-core/src/ai/provider.rs` | `with_cache`, `complete_detailed`, đọc số đệm, nối phiên CLI, ping |
| `ahw-core/src/ai/models.rs` | ba giá đệm, `resume_args` trong `ModelOptions` |
| `ahw-core/src/ai/cost.rs`, `events.rs` | `AiCache`, tính lại tiền, dòng "giữ ấm" |
| `ahw-core/src/registry.rs` | năm trường ngoài `config`; module `end_conversation` |
| `ahw-core/src/command.rs`, `bin/ahw.rs` | lệnh xem và xóa hội thoại |
| `ahw-app/src/main.rs` | luồng giữ ấm, gắn `ai.keepwarm` |
| `ahw-app/src/inspector.rs`, `config_form.rs` | ô mới, danh sách hội thoại đang giữ (điều 45 đến 47) |
| `ahw-app/src/models_page.rs` | ba ô giá đệm |
| `ahw-app/src/settings.rs`, `strings.rs` | số hội thoại ping tối đa (mặc định 3); chữ mới |

## 4. Thứ tự làm và cỡ PR

| PR | Nội dung | Điều |
|---|---|---|
| 1 | Lõi giữ và nối tiếp hội thoại cho model API: K1 đến K6, K15, K16, K18 | 1 đến 23, 55, 56 |
| 2 | Đệm và chi phí: K7 đến K10, trang Models | 24 đến 29 |
| 3 | Giữ ấm cho model API: K11 đến K13, cài đặt "tối đa 3" | 30 đến 39, 50, 51, 57 |
| 4 | Model `cli`: K14 (ping CLI chỉ sau S2) | 40 đến 44 |
| 5 | Module "Kết thúc hội thoại", giao diện, lệnh `ahw`: K17, K19; bước 9 | 45 đến 49, 52 đến 54 |

Mỗi PR dưới 1500 dòng, một nhánh riêng từ `staging`. PR 1 làm trước; PR 2 và PR 4 làm song song được sau PR 1; PR 3 sau PR 2; PR 5 sau PR 3.

## 5. Spike: PO bỏ ngày 16/12/2026

PO quyết định không đo trước; dùng các mốc trong tài liệu chính thức. Hệ quả và cách chặn rủi ro:

- Chu kỳ ping: 50 phút cho đệm 1 giờ (Anthropic, CLI), 25 phút cho OpenAI GPT-5.6 trở lên.
- Ping CLI bật theo K14 mà không chờ S2. Lưới an toàn có sẵn ở điều 34: một ping báo token đọc đệm bằng 0 thì lần giữ ấm dừng, nên nếu cách ping CLI không làm mới được đệm thì nó tự dừng sau đúng một ping và nhật ký ghi lý do.
- Nếu `max_tokens: 0` bị từ chối (S1), ping Anthropic lùi về `max_tokens: 1`; lỗi hai lần liền thì lần giữ ấm dừng (điều 34).
- Mức trần: trần hòa vốn tự tính và trần tuyệt đối (mặc định 0,5 USD) đều chỉnh được ở module; đặt trần tuyệt đối bằng 0 thì tắt ping.

Các mục dưới đây giữ lại để ghi những gì chưa được đo:

- **S1. Anthropic:** với `anthropic-version` ứng dụng đang gửi (`2026-10-21`) và yêu cầu có `tools`: `max_tokens: 0` có được nhận không; một ping đọc đệm 1 giờ có kéo hạn thêm 1 giờ không; bật Giữ ấm sau lượt đầu (đệm đang 5 phút) có phải trả một lần ghi 1 giờ mới không (tài liệu nói có, mục 7 A7). Chốt K12 và quyết định 4.
- **S2. Claude Code CLI:** `--resume` theo mã phiên có cần cùng thư mục làm việc không (mỗi job có thư mục riêng); ping bằng `--fork-session --no-session-persistence` có làm lượt `--resume` kế tiếp đọc đệm không; `usage` trong JSON là của lượt hay cả phiên; CLI giữ tệp phiên bao lâu. Chốt K14.
- **S3. Giá thật:** đo cỡ phần đầu của một đơn thật (công cụ + skill + bản vẽ đã đọc) để thay số trong bảng mục 0 bằng tiền thật, chốt trần (Q1).

## 6. Rủi ro

| Rủi ro | Cách chặn |
|---|---|
| Đổi `system` sang mảng các phần nội dung làm khác yêu cầu khi chưa bật (N2) | Chỉ đổi dạng khi `with_cache` được gọi; test so nguyên văn thân yêu cầu khi chưa bật |
| `AiCache` mới làm vỡ `match` trong `src` | Thêm nhánh ở bốn chỗ đã biết; `cargo build` chỉ ra chỗ sót |
| Ping chạy khi đáng ra phải dừng (tiền) | Trần tuyệt đối 0,5 USD và trần hòa vốn; mọi lý do dừng ở điều 34 có test với đồng hồ giả |
| Luồng ping làm chậm giao diện | Chạy ngoài luồng giao diện, ping đi qua `ai.limits` như mọi lần gọi |
| Che bí mật làm trượt đệm (điều 22 đã chấp nhận) | Ghi lý do vào nhật ký khi phát hiện lượt nối tiếp trượt đệm |
| Không có CI cho PR vào `staging` (từ 16/12/2026) | Mỗi PR dán kết quả `cargo test --workspace` trên commit cuối |

## 7. Tài liệu chính thức đã đọc (16/12/2026)

- A: https://platform.claude.com/docs/en/build-with-claude/prompt-caching, https://platform.claude.com/docs/en/about-claude/pricing
  - A1 tối đa 4 điểm đệm, thứ tự tools, system, messages; A2 mặc định 5 phút, `"ttl": "1h"`, mỗi lần đọc làm mới hạn; A3 ghi 5 phút 1,25×, ghi 1 giờ 2×, đọc 0,1× (Opus 5.5, Sonnet 5.5: 0,05×); A4 tối thiểu 512 token với các model 5.x; A6 làm ấm bằng `max_tokens: 0`, không tính phần xuất, không dùng được với `stream`, thinking, `tool_choice` `tool`/`any`; A7 điểm đệm 1 giờ phải đứng trước điểm đệm 5 phút, đọc đệm 5 phút chỉ làm mới 5 phút.
- B: https://developers.openai.com/api/docs/guides/prompt-caching, trang tham chiếu Chat Completions
  - B9 tối thiểu 1.024 token; GPT-5.6 trở lên giữ 30 phút trên Chat Completions, mỗi lần đọc kéo thêm 30 phút; B10 `usage.prompt_tokens_details.cached_tokens`, `cache_write_tokens`; B11 `prewarm` chỉ có ở Responses API; B12 o-series dùng `max_completion_tokens`.
- C: https://code.claude.com/docs/en/headless, `/cli-reference`, `/prompt-caching`, `/env-vars`, `/agent-sdk/cost-tracking`
  - C13 `--resume <id>`, `--output-format json` trả `session_id`; C14 khi nối phiên `total_cost_usd` là tổng cả phiên; C15 gói thuê bao trong hạn mức dùng đệm 1 giờ, khóa API hoặc đám mây dùng 5 phút, đổi bằng `promptCacheTtl` hoặc `CLAUDE_CODE_PROMPT_CACHE_TTL`; C16 không có cách gửi 0 token xuất, `--resume` gửi lại cả hội thoại và đọc đệm phần còn hạn, đổi bộ công cụ làm mất đệm, có `--fork-session`, `--no-session-persistence`.
- Tài liệu KHÔNG nói: ping CLI bằng `--fork-session` có làm mới đệm của phiên gốc không; `CLAUDE_CODE_MAX_OUTPUT_TOKENS=0` có hợp lệ không; giá đọc đệm cụ thể của các model OpenAI cũ.

## 8. Câu hỏi cho PO (duyệt cùng plan)

- **Q1. Trần của một lần giữ ấm.** Đề xuất: trần hòa vốn tự tính (mục 0), cộng trần tuyệt đối 0,5 USD. Khác quyết định 5 (trần cố định 0,5 USD).
- **Q2. Module "Kết thúc hội thoại" xóa hội thoại hay chỉ thôi ping?** Đề xuất: xóa, vì đơn đã xong thì không còn lượt sửa nào.
- **Q3. Làm bằng module dựng sẵn mới** (K17) thay vì khai báo trong `plugin.toml`. Đề xuất: đồng ý.
- **Q4. Chạy spike S1 đến S3 bằng khóa API của PO**, chi phí ước dưới 1 USD. Ai chạy: PO, hay AI chạy với khóa PO đặt sẵn trong máy.

**PO trả lời ngày 16/12/2026:** Q1 đồng ý (trần hòa vốn tự tính, giữ 0,5 USD làm trần tuyệt đối); Q2 xóa hội thoại; Q3 đồng ý (module dựng sẵn "Kết thúc hội thoại"). Q4: **không đo**, dùng luôn các mốc trong tài liệu chính thức (mục 7); người dùng sửa được mức trần.

## 9. Lệch với spec

- Điều 27 nói "ba giá"; quyết định 7 nói "giá đọc đệm và ghi đệm". Plan dùng ba giá (đọc, ghi 5 phút, ghi 1 giờ) vì hai loại ghi khác giá (K10).
- Điều 5 còn dẫn "câu hỏi mở 3" của bản cũ; nội dung đã chốt ở "Chốt thêm" 3, không đổi ý.
- Quyết định 5 (trần 0,5 USD) có thể đổi nếu PO nhận Q1.
