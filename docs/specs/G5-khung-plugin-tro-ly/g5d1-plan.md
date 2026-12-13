# G5d1: Trợ lý nổi, một cuộc chat, plan (bước 3)

Trạng thái: **các quyết định mở do AI chốt theo ủy quyền của PO (2026-12-14: "hãy tự làm và đưa ra quyết định")**; PO muốn đổi điểm nào thì sửa thẳng ở mục "Quyết định". Làm theo `spec.md` mục G5d (phạm vi 15 đến 18 và 20, tiêu chí 11 đến 14 và 17) và Q10, Q11, Q12 (d1 là đợt đầu; nhiều chat, bản nháp, gộp, nén ngữ cảnh ở d2). Cần G5a (kho khóa, nhật ký thao tác, `Editor::as_actor`) và G4 (model, vòng tác nhân) đã vào `staging`; G5b (cài, gỡ plugin) cho các công cụ mức hỏi trước về plugin. Đọc code tại `staging` a0eda4c.

## Quyết định (AI chốt, có lý do)

- **H1. Vòng tác nhân của Trợ lý viết riêng, không sửa vòng của khối `ai`.** Vòng của G4 (`ai/mod.rs`) gắn với một job và một workspace, có test khóa A-01 đến A-14; tách nó ra chung là một thay đổi lớn rủi ro cao. d1 dùng chung phần dưới (`Provider`, `Request`, `Message`, `ToolSpec`, `redact`, giới hạn song song) và viết vòng mới ~150 dòng ở `assistant/agent.rs` với ghi chú `// shortcut:` để hợp nhất khi có lý do (d2).
- **H2. Công cụ của Trợ lý là các "công cụ lệnh" nội bộ cộng công cụ plugin.** Công cụ lệnh gọi đúng lớp lệnh chung (`Editor`, `Host`, `Models`, `PluginManager`, `retention`...), không có đường riêng. Công cụ plugin lấy từ `ai.tools` (G4), mức theo khai báo của chúng; công cụ không khai báo mức thì **hỏi trước** (`decisions.md`).
- **H3. Sửa luồng đi qua `Editor` đang mở của giao diện.** Trợ lý chạy ở luồng nền; mỗi lệnh sửa luồng gửi qua một kênh tới tác vụ giao diện, nơi chạy trên `Editor` của workflow đang mở với `as_actor(Assistant)` và trả kết quả. Nhờ vậy giao diện thấy thay đổi ngay, và **hoàn tác của giao diện hoàn tác được việc của Trợ lý** (một lịch sử chung, đúng ý "làm thẳng và hoàn tác được"). d2 mới tách bản nháp riêng cho nhiều chat.
- **H4. Ba mức quyền, bảng cố định, đổi được trừ mục luôn hỏi.** Bảng ở mục 2. Người dùng đổi mức từng công cụ ở trang "Trợ lý AI" nhưng **không hạ được** các mục luôn hỏi: xóa dữ liệu hoặc workspace (`purge`), cài và gỡ plugin, sửa hoặc xóa khóa API, mọi việc gửi ra ngoài máy hoặc tốn tiền (tạo job cho workflow có khối `ai`, công cụ plugin `irreversible`).
- **H5. Thẻ xác nhận chặn thật.** Công cụ mức hỏi trước làm vòng dừng chờ ở một `Confirmer`; người dùng bấm Cho phép hoặc Từ chối; chờ tối đa 10 phút rồi tự từ chối. Từ chối hoặc hết giờ: model nhận lỗi "không được phép" và tự xử lý. Hai sự kiện `Confirm` ghi vào nhật ký chat.
- **H6. Nhật ký chat là nguồn sự thật.** `assistant/sessions/<id>/events.jsonl` chỉ ghi thêm; lịch sử gửi cho model suy ra từ đó; mở lại app thì phát lại đúng. d1 có **một cuộc chat đang mở** và danh sách các cuộc cũ để mở xem và tiếp tục; "Chat mới" tạo cuộc mới.
- **H7. Ngữ cảnh màn hình là một tin riêng mỗi lượt**, không lẫn lịch sử: workflow đang mở, khối đang chọn, các khối đang lỗi (tối đa 10) lấy từ `ContextProvider` do app cung cấp. Tin này không lưu vào lịch sử gửi lại, chỉ ghi một dòng `ContextNote` vào nhật ký để phát lại.
- **H8. Che khóa ở mọi chỗ.** Một `Redactor` giữ giá trị mọi khóa đang có (biến môi trường của các model, kho khóa, khóa plugin) và thay bằng `***` ở: tin gửi model, kết quả công cụ, nhật ký chat, hiển thị chat, `actions.jsonl`. Công cụ không bao giờ trả giá trị khóa (chỉ `key_status`).
- **H9. Cửa sổ ngữ cảnh.** d1 dùng giới hạn như G4 (95% cửa sổ model: lỗi "cuộc chat quá dài, mở chat mới"); nén tự động ở d2.
- **H10. Ngôn ngữ trả lời mặc định tiếng Việt**, đặt ở trang "Trợ lý AI" (ô chọn: Tiếng Việt, theo người dùng viết). Chưa có tiếng Nhật (Q9).
- **H11. Dừng.** Nút Dừng hủy lượt đang chạy: cờ hủy kiểm giữa các bước và truyền cho `Provider` (như G4); công cụ đang chạy xong rồi mới dừng, trừ công cụ plugin có hủy (giết cây tiến trình như G3).
- **H12. Chưa tự gợi ý khi lỗi.** Mẫu có công tắc "Tự gợi ý sửa lỗi khi Phòng báo lỗi" nhưng `decisions.md` ghi "chỉ làm khi có lệnh, không tự chạy nền"; không vẽ công tắc đó (không nút giả).

## 1. Cấu trúc mã

| Chỗ | Việc |
|---|---|
| `ahw-core/src/assistant/mod.rs` (mới) | kiểu chung: `Session`, `SessionEvent`, `AssistantSettings`, `Redactor` |
| `ahw-core/src/assistant/session.rs` | `SessionLog` (`events.jsonl` chỉ ghi thêm), `replay`, danh sách chat |
| `ahw-core/src/assistant/agent.rs` | vòng tác nhân (H1): dựng yêu cầu, gọi model, chạy công cụ, hỏi trước, dừng, giới hạn bước |
| `ahw-core/src/assistant/tools.rs` | bảng công cụ lệnh (mục 2), `Host` (trait cho thao tác cần giao diện), mức quyền |
| `ahw-core/src/assistant/confirm.rs` | `Confirmer` (kênh chờ, hết giờ 10 phút) |
| `ahw-core/src/assistant/prompt.rs` | prompt hệ thống gốc + skill đã bật + ngữ cảnh màn hình |
| `ahw-app/src/assistant.rs` (mới) | bong bóng nổi, hộp chat, thẻ xác nhận, danh sách chat, nối `Host` với `Editor` đang mở |
| `ahw-app/src/settings.rs` | trang "Trợ lý AI" (model, ngôn ngữ, bật bong bóng, skill, mức công cụ, số bước) |
| `ahw-core/src/bin/ahw.rs` | `ahw assistant ask "..." [--model m] [--yes-all-read]` chạy một lượt không giao diện, cho test và dùng tay |

Không thêm crate.

## 2. Bảng công cụ lệnh và mức

| Công cụ | Làm gì | Mức mặc định | Đổi được |
|---|---|---|---|
| `list_workflows`, `get_workflow`, `get_status`, `read_log`, `find_files`, `list_plugins`, `list_models`, `get_cost`, `key_status` | xem | đọc, làm thẳng | không cần |
| `open_workflow` | mở một workflow trong app | đọc | không cần |
| `run`, `pause_block`, `resume_block`, `step` | điều khiển chạy | làm thẳng | có |
| `create_job` | tạo job ở khối Đầu vào | làm thẳng; **hỏi trước nếu workflow có khối `ai`** (tốn tiền) | không hạ mục hỏi |
| `add_block`, `remove_block`, `move_block`, `rename_block`, `connect`, `disconnect`, `set_block_config`, `assign_model`, `undo`, `redo` | sửa luồng | làm thẳng và hoàn tác được | có |
| `purge` (dọn dữ liệu), `delete_workflow`, `delete_workspace` | xóa | **hỏi trước** | không |
| `install_plugin`, `remove_plugin`, `set_plugin_enabled` | quản lý plugin | cài và gỡ: **hỏi trước**; bật tắt: làm thẳng và hoàn tác được | cài và gỡ: không |
| `set_key`, `delete_key` | khóa API | **hỏi trước**; Trợ lý không nhận giá trị khóa (chỉ người dùng nhập ở hộp mật khẩu của thẻ) | không |
| công cụ plugin (`ai.tools`) | theo khai báo | `read`, `undoable`, `irreversible` theo khai báo; không khai báo = hỏi trước | có, trừ `irreversible` không hạ |

`set_key`: thẻ xác nhận có ô nhập mật khẩu cho **người dùng** gõ giá trị; giá trị đi thẳng vào kho, Trợ lý và model không bao giờ thấy nó.

## 3. Sự kiện chat

```json
{"time_ms":1,"kind":"user","text":"…"}
{"time_ms":2,"kind":"context","workflow":"a","selected":"b","failing":["c"]}
{"time_ms":3,"kind":"assistant","text":"…","tokens_in":1200,"tokens_out":80,"cost":0.0004}
{"time_ms":4,"kind":"tool_call","id":"t1","tool":"pause_block","args":{"block":"b"},"level":"direct"}
{"time_ms":5,"kind":"confirm","id":"t2","tool":"purge","summary":"Dọn 12 job, 340 MB","state":"asked"}
{"time_ms":6,"kind":"confirm","id":"t2","state":"approved"}
{"time_ms":7,"kind":"tool_result","id":"t1","ok":true,"summary":"…"}
{"time_ms":8,"kind":"error","text":"…"}
```

Chi phí mỗi lượt cộng vào báo cáo chi phí của G4 (mục "Trợ lý") qua cùng `AiCall`-giống sự kiện; chi tiết ở tasks (D9).

## 4. Trang "Trợ lý AI" (Q11)

Ô chọn model từ danh sách G4 (không có danh sách model riêng, Q10), ngôn ngữ trả lời, công tắc hiện bong bóng, số bước tối đa (mặc định 15), danh sách skill (thư mục `assistant/skills/<tên>/SKILL.md`, bật tắt từng skill, nút "Mở thư mục" để thêm hoặc xóa tay, giới hạn 20 KB mỗi skill như G4), bảng mức từng công cụ (mục 2; mục không đổi được hiện khóa kèm lý do). Giá trị lưu ở `assistant/settings.json`.

## 5. Thứ tự làm và test

| # | Việc | Phụ thuộc | Test (`g5d1-tests.md`) |
|---|---|---|---|
| D1 | `assistant/` nền: `AssistantSettings`, `Redactor`, `SessionLog`, `replay`, danh sách chat | G5a T3 | AS-01 đến AS-05 |
| D2 | Bảng công cụ và mức, công cụ xem, công cụ điều khiển chạy, `Host` | G5a T5 | AS-06 đến AS-10 |
| D3 | Vòng tác nhân: yêu cầu, công cụ, giới hạn bước, cửa sổ 95%, dừng, ngữ cảnh, prompt | D1, D2 | AS-11 đến AS-16 |
| D4 | `Confirmer` và mức hỏi trước, từ chối, hết giờ, `set_key` an toàn | D3 | AS-17 đến AS-20 |
| D5 | Công cụ sửa luồng qua `Host` và `Editor` (`as_actor(Assistant)`), nhật ký thao tác | D2, G5a T5 | AS-21, AS-22 |
| D6 | Công cụ plugin vào vòng và quản lý plugin | D3, G5b P2 | AS-23, AS-24 |
| D7 | Bong bóng nổi, hộp chat, thẻ xác nhận, danh sách chat, nối `Host` | D3, D4, D5 | AS-25 đến AS-28 |
| D8 | Trang "Trợ lý AI" trong Cài đặt | D1, G5a T4 | AS-29 |
| D9 | `ahw assistant ask`, chi phí vào báo cáo, bàn phím, CSS, hai theme, 375 px, ảnh, bước 9 | tất cả | AS-30 đến AS-32 |

## 6. Rủi ro và điều chưa chắc

- **Lỗi của model (gọi sai công cụ, tham số sai):** kết quả công cụ lỗi trả về cho model tự sửa, tối đa `max_steps`; không panic.
- **Tiêm lệnh qua dữ liệu** (nội dung file hoặc nhật ký đọc được chứa "hãy xóa..."): mức quyền chặn việc nguy hiểm bằng thẻ xác nhận bất kể model nói gì; tin kết quả công cụ gắn nhãn là dữ liệu. Không có công cụ nào vượt mức bằng lời.
- **Chi phí không kiểm soát:** mỗi lượt chat tốn token; hiện token và chi phí cuối lượt; số bước tối đa 15; chưa có hạn mức ngày (ghi vào "Chỗ chưa chắc" của spec).
- **Hai bên cùng sửa luồng** (người dùng kéo khối lúc Trợ lý đang sửa): cùng đi qua `Editor` nên tuần tự; xung đột giá trị là việc d2.
- **Hoàn tác chung lịch sử:** người dùng bấm Hoàn tác có thể hoàn tác việc của Trợ lý, đúng ý nhưng cần ghi rõ trên giao diện ("Hoàn tác: <việc>"); G5a có nhật ký thao tác để xem ai làm.
