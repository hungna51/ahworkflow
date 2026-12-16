# G7: Tiến trình nghe của plugin, plan (bước 3)

Trạng thái: **tech lead duyệt ngày 15/12/2026; K16 đến K19 thêm ở bước 4.** Làm theo `spec.md` (điều 1 đến 52, N1 đến N5). Đọc code tại `staging` 3ba71b5. Chưa chạy thử gì; mọi nhận định về code hiện có là từ đọc mã.

## Quyết định (AI đề xuất, có lý do)

- **K1. Tiến trình nghe là một tác vụ của engine, không bao giờ trả lỗi lên vòng chạy.** `run_locked` hiện coi lỗi của bất kỳ tác vụ nào trong `JoinSet` là lỗi của engine (`engine.rs:298`); `folder_watch` vì thế làm dừng cả engine. Tác vụ nghe bắt mọi lỗi của mình và biến thành trạng thái tạm dừng của các module (spec điều 9, N1).
- **K2. Một mô-đun mã mới `listen.rs` lo tiến trình con sống lâu.** Không sửa `run_child`: nó ghi stdin một lần rồi chờ thoát, và mọi module, công cụ, tab đang dựa vào nó. `listen.rs` dùng lại `bind_to_job` và `kill_tree` (đổi thành `pub(crate)`), có một luồng đọc stdout theo dòng và một luồng đọc stderr vào nhật ký.
- **K3. Engine biết module thuộc plugin nào qua một dịch vụ đặt cạnh `BlockType`, không qua trường mới của `BlockType`.** (Sửa ngày 2026-12-15 khi làm L1: 37 chỗ trong các test đã khóa dựng `BlockType { kind, inputs, outputs, config, run }` trực tiếp, nên thêm trường sẽ làm chúng không biên dịch được, trái N4.) Mỗi loại module của plugin có `plugin.block:<kind>` giữ `PluginBlock { plugin, source, wait, keys }`; đọc bằng `plugin::block_meta`. Bỏ chỗ so tên `"approval"` và `"folder_watch"` thì **không** làm ở G7.
- **K4. Lệnh nghe là một dịch vụ trong `Context`.** Khi nạp plugin có `[listen]`, đăng ký `plugin.listen:<id>` (lệnh, môi trường cài đặt, thư mục plugin). Engine tra dịch vụ này; plugin tắt thì đăng ký bị gỡ và tác vụ nghe thấy mất dịch vụ ở lượt kế, tự dừng tiến trình (điều 8).
- **K5. Trạng thái trên đĩa, cùng kiểu với phần đã có.** Mọi thứ phải sống qua khởi động lại nằm dưới `state/`:

  | Tệp | Nội dung | Dùng cho |
  |---|---|---|
  | `state/sources/<module>/<băm của key>.json` | `{key, job}` | Chống trùng (điều 12), biết job nào của module nguồn nào |
  | `state/parked/<module>/<job>.json` | `{key, reason, since_ms}` | Job chờ plugin (điều 16 đến 19) |
  | `runs/<job>/origin.json` | `{block, key, plugin}` | Đếm job đang chạy, gửi `done` |
  | `state/listen/<plugin>.json` | `{error, blocks}` | Các module bị tạm dừng vì tiến trình nghe thoát, để lần chạy kế chỉ cho đúng các module đó chạy lại (điều 40). Thêm ngày 2026-12-16 khi làm L1: `BlockState` không thêm biến thể mới vì giao diện và test đã khóa `match` trọn nó. |

  Job chờ plugin dùng thư mục `parked` riêng, không dùng `state/waiting` của duyệt tay: `Engine::pending()` và giao diện duyệt tay đọc `waiting` và không được thấy job chờ plugin.
- **K6. "Job còn sống" tính bằng cách quét hàng đợi, không bằng sự kiện.** Một job (và các job con `<job>.<n>` do `split`) còn sống khi nó còn nằm trong `state/queues`, `state/inflight` hoặc `state/parked` của bất kỳ module nào. Hàm `live_jobs()` quét một lần, tác vụ nghe gọi mỗi giây. Không dựa vào `events.jsonl` vì hủy và lỗi có nhiều đường đi; hàng đợi là nguồn sự thật mà `recover` đang dùng. Job con mang tên `<job>.<n>` (`engine.rs:737`), nên tìm theo tiền tố của job gốc.
- **K7. Đếm "đang chạy" từ cùng lần quét đó.** Với mỗi `origin.json` còn sống: đang chạy nếu job (hoặc một job con) nằm ở `queues` hoặc `inflight` của một module **khác module nguồn**, và không phải chỉ nằm ở `waiting` hay `parked`. Job chỉ còn ở `waiting` (chờ duyệt) hoặc `parked` thì không tính (spec điều 24).
- **K8. Cổng chặn nằm ở vòng lặp của module nguồn.** `block_loop` của module nguồn, trước mỗi lần `take`, hỏi "còn chỗ không": số đang chạy của module nhỏ hơn `max_in_flight` **và** tổng của plugin nhỏ hơn trần. Job chờ nằm yên trong hàng đợi của module nguồn nên giao diện hàng đợi sẵn có hiện đúng (điều 26). `concurrency` cũ của module nguồn không dùng.
- **K9. Trần của plugin là dịch vụ `plugin.limits`, một bản cho cả ứng dụng**, theo đúng mẫu `ai.limits` (`ai/limits.rs`, cấp ở `ahw-app/src/main.rs:179`). Mỗi engine báo số đang chạy của mình theo plugin; dịch vụ cộng lại. `ahw` chạy ở tiến trình khác có bản riêng (spec điều 27). `ahw` đã tự cấp `ai.limits` ở `bin/ahw.rs:555`; `plugin.limits` cấp cùng chỗ.
- **K10. Module thường xin đứng chờ đi qua tệp báo cáo chạy.** `Runner` trả `Result<Map, String>` và nhiều chỗ dựa vào chữ ký này. Không đổi chữ ký: `run_process_with` thấy mã thoát 75 kèm `{"wait","reason"}` thì ghi `outcome: "wait"` cùng khóa và lý do vào `run.json` (tệp báo cáo đã có) rồi trả `Err`. `run_taken` đọc báo cáo trước khi coi là lỗi: thấy `wait` thì đỗ job, không đặt `PausedError`, không thử lại (điều 18).
- **K11. Chạy tiếp một job đỗ.** Module chờ: ghi giá trị cổng ra vào `out/`, rồi `finish` như một module vừa chạy xong. Module thường: xóa dấu đỗ và `return_front` để module chạy lại job từ đầu. Lấy dấu đỗ bằng đổi tên tệp như `decide` đang làm (`engine.rs:667`), nên hai `resume` cùng lúc chỉ một cái thắng.
- **K12. Không mất, không trùng giữa `job` và `ack` (N2).** Thứ tự: (1) sinh mã job và ghi `state/sources/...` `{key, job}`; (2) tạo job với đúng mã đó, kèm `origin.json`; (3) gửi `ack`. Khi nhận một `key` đã có trong `sources`: job còn sống thì chỉ gửi `ack`; job chưa có trên đĩa (chết giữa bước 1 và 2) thì tạo nốt với mã đã ghi; job đã kết thúc thì coi là việc mới, tạo job mới và ghi đè bản ghi.
- **K13. Sự kiện mới, chỉ thêm.** `EventKind` thêm `AwaitingPlugin { reason }`, `Resumed`, `ListenerExited { plugin, error }`. Kiểm ở bước 7 xem có test khóa nào `match` trọn `EventKind`; nếu có thì đó là việc phải xin duyệt lại test.
- **K14. `blocks` gửi lại khi dấu vân tay đổi.** Tác vụ nghe mỗi lượt tính băm của (mã, loại, cấu hình) các module của plugin trong workflow hiện tại; khác lần trước thì gửi `blocks`.
- **K15. Ô trần trong trang cài đặt plugin lưu ở khóa dành riêng `ahw.max_in_flight`** trong `plugins/<id>/settings.json`. Khóa có dấu chấm nên không trùng khóa plugin tự khai; không xuất thành `AHW_SETTING_*`.
- **K16. Cấu hình module của plugin (điều 36, 37).** `BlockDecl` thêm `config`; các khóa đó nhập vào `BlockType.config` cạnh `command`, `timeout_s`. Bảng thuộc tính đã tự suy kiểu ô từ giá trị mặc định cho khóa của plugin (`config_form.rs`, `form_fields`), nên không cần thêm kiểu ô. `run_process_with` thêm `config` vào stdin, chỉ gồm các khóa plugin khai (không lộ `command`, `env`). Vì `command` và `timeout_s` hiện cũng là ô trong bảng của module plugin, kiểm ở PR 1 xem chúng có nên ẩn với module nguồn và module chờ (không có lệnh).
- **K17. Gửi lại lúc khởi chạy theo thứ tự cố định rồi `ready` (điều 43).** Dựng từ đĩa: `blocks` từ workflow hiện tại, `done` từ các bản ghi `sources` có `done_sent = false` mà job hết sống, `wait` từ `state/parked`.
- **K18. `done` gửi ít nhất một lần (điều 44, 52).** Bản ghi `state/sources/...` thêm `done_sent`. Đặt `true` **sau** khi ghi dòng `done` vào stdin. Chết giữa chừng thì lần sau gửi lại. Bản ghi có `done_sent = true` được xóa khi `key` đó được dùng lại hoặc sau 7 ngày.
  Sửa ngày 2026-12-16 khi làm L2: bản ghi **bị xóa ngay sau khi gửi `done`**, không giữ `done_sent` và không chờ 7 ngày. Bản ghi còn nghĩa là "chưa báo `done`"; chết giữa lúc gửi và lúc xóa thì lần sau gửi lại, vẫn là ít nhất một lần. `key` của job đã kết thúc dùng lại được dù bản ghi còn hay mất (điều 42), nên giữ bản ghi thêm không đổi hành vi nào.
- **K19. Giới hạn hàng đợi module nguồn (điều 49)** kiểm lúc nhận dòng `job`, trước khi ghi `sources`.

## 1. Cấu trúc mã

| Chỗ | Việc |
|---|---|
| `ahw-core/src/plugin.rs` | `Manifest` thêm `listen`; `BlockDecl` thêm `source`, `wait`; kiểm khai báo (module nguồn không có cổng vào; `source` và `wait` không đi cùng nhau; có `source` hoặc `wait` thì phải có `[listen]`); đăng ký `plugin.listen:<id>`; mã thoát 75 (K10); `bind_to_job`, `kill_tree` thành `pub(crate)` |
| `ahw-core/src/registry.rs` | Không đổi `BlockType` (xem K3) |
| `ahw-core/src/listen.rs` (mới) | `Listener`: khởi chạy, ghi dòng, nhận dòng, dừng trong 5 giây, nhật ký stderr có che bí mật; kiểu `Line` cho chín loại dòng |
| `ahw-core/src/engine.rs` | tác vụ nghe theo plugin trong `spawn_new`; xử lý `job`, `resume`; gửi `ack`, `nack`, `done`, `wait`, `cancel`, `blocks`; `park_plugin`, `resume_parked`; `live_jobs`; cổng chặn ở `block_loop`; `recover` bỏ qua job đỗ |
| `ahw-core/src/plugin_limits.rs` (mới) | dịch vụ `plugin.limits` |
| `ahw-core/src/events.rs`, `snapshot.rs` | sự kiện mới; job chờ plugin trong ảnh chụp trạng thái |
| `ahw-core/src/plugin_settings.rs` | khóa `ahw.max_in_flight` |
| `ahw-core/src/bin/ahw.rs` | `ahw status` hiện job chờ plugin; `ahw plugin install` ghi rõ lệnh nghe |
| `ahw-core/src/bin/ahw-test-plugin.rs` | chế độ `listen <kịch bản>` (mục 3) |
| `ahw-app`: `palette.rs`, `inspector.rs`, `config_form.rs`, `status.rs`, `canvas/draw.rs`, `plugins_page.rs`, `strings.rs`, `state.rs` | nhóm "Đầu vào" theo `source` (bỏ so tên cho module plugin); ô `max_in_flight`; trạng thái "Đang chờ" kèm lý do; dòng tiến trình nghe và ô trần ở trang plugin; chữ dùng "module" |

## 2. Vòng đời tác vụ nghe

```
engine chạy ─► với mỗi plugin có [listen] và có module trong workflow:
   khởi chạy tiến trình ─► gửi blocks ─► gửi wait cho mọi job đang đỗ của plugin
        │
        ├─ mỗi 50 ms: đọc dòng tới (job, resume); xử lý; trả ack / nack
        ├─ mỗi 1 s:   quét live_jobs ─► gửi done cho key vừa hết sống; cập nhật plugin.limits
        ├─ workflow đổi: gửi blocks nếu dấu vân tay đổi
        │
        ├─ tiến trình tự thoát ─► các module của plugin: PausedError(lý do)
        │       └─ chờ tới khi một module trong số đó trở lại Running ─► khởi chạy lại
        └─ engine dừng / plugin tắt ─► đóng stdin, chờ ≤ 5 s, kill_tree
```

Tác vụ nghe ghi stdin qua một `Mutex`; `block_loop` (gửi `wait`) và lệnh hủy job (gửi `cancel`) ghi qua cùng chỗ đó. Tiến trình chưa chạy thì các dòng `wait` không mất: chúng được dựng lại từ `state/parked` lúc khởi chạy (điều 19).

## 3. Plugin giả cho test

`ahw-test-plugin listen <tệp kịch bản>`: tệp là các dòng JSON, mỗi dòng một bước.

| Bước | Nghĩa |
|---|---|
| `{"send": <dòng>}` | In dòng đó ra stdout |
| `{"expect": "<loại>"}` | Chờ tới khi nhận một dòng loại đó |
| `{"sleep_ms": n}` | Ngủ |
| `{"exit": mã}` | Thoát |
| `{"raw": "<chữ>"}` | In nguyên văn (dòng hỏng) |

Mọi dòng nhận được ghi vào `received.jsonl` cạnh kịch bản để test đọc. Hết kịch bản thì đứng chờ stdin đóng.

## 4. Thứ tự làm và cỡ PR

Mỗi PR dưới 1500 dòng, vào `staging`, xanh riêng. PR sau dựa trên PR trước.

| PR | Nội dung | Spec |
|---|---|---|
| 1 | `[listen]`, `source`, `wait`, `config` trong manifest, dịch vụ `plugin.block:<kind>` và `plugin.listen:<id>`; `config` trong stdin của module; `listen.rs`; chế độ `listen` của plugin giả; engine khởi chạy, gửi `blocks` và `ready`, dừng, xử lý tự thoát | điều 1 đến 10, 36 đến 40, 51, N1, N3, N5 |
| 2 | `job`, `ack`, `nack`, chống trùng, `origin.json`, `live_jobs`, `done` và gửi lại `done` | điều 11 đến 15, 41, 42, 44, 49, 52, N2 |
| 3 | module chờ, `wait`, `resume`, `cancel`, gửi lại sau khởi động; mã thoát 75 | điều 16 đến 22, 43, 45, 46, 50 |
| 4 | `max_in_flight`, `plugin.limits`, khóa `ahw.max_in_flight` | điều 23 đến 27, 47, 48 |
| 5 | giao diện và dòng lệnh | điều 28 đến 33, 35 |
| 6 | tài liệu: `docs/decisions.md` (đảo quyết định G5), `plugins-mau/README.md` (giao thức nghe), `docs/folder-map.json` | |

## 5. Kiểm thử

- **Tích hợp** trong `crates/ahw-core/tests/`, tên theo điều của spec (`g7_02_...`), dùng plugin giả và `tests/support/plugin_rig.rs`. Mỗi điều 1 đến 27 có ít nhất một test.
- **N2** có test riêng cho từng điểm chết: giết engine sau khi ghi `sources`, sau khi tạo job, sau khi gửi `ack`; chạy lại; đếm job.
- **N3:** sau khi engine dừng, test kiểm tiến trình con (và tiến trình cháu) không còn.
- **N4:** toàn bộ test đã có phải qua mà không sửa.
- **Giao diện:** test đơn vị trong `ahw-app` cho nhóm bảng module, ô cấu hình, chữ trạng thái; `a11y.rs` cho điều khiển mới.
- **Bước 9:** chạy ứng dụng với plugin giả, bấm thử ở hai theme và cửa sổ hẹp nhất.

Ba test hiện bị ghi là chập chờn trong `AGENTS.md` (`qa_lowering_concurrency_applies_to_new_takes`, `qa_concurrent_failures_keep_the_queue_order`, `t13_02`) chạm đúng `block_loop`, chỗ PR 4 sửa. Với PR 4: chạy lặp **riêng ba test đó và các test mới của PR 4** 20 lần trên máy (mỗi lượt vài giây), không chạy lặp cả bộ test. Tỷ lệ đỏ của ba test đó sau PR 4 không được cao hơn trước PR 4; test mới không được đỏ lần nào. CI đỏ ở đúng ba test đó thì chạy lại job như `AGENTS.md` đang quy định.

## 6. Rủi ro

| Rủi ro | Xử lý |
|---|---|
| Quét `live_jobs` mỗi giây chậm khi có hàng nghìn job | Đo ở PR 2 với 5000 job; chậm quá 50 ms thì chỉ quét các job có `origin.json` |
| Ghi stdin bị nghẽn khi plugin không đọc | Ghi trên luồng riêng có hàng đợi; hàng đợi đầy 10 000 dòng thì coi như tiến trình treo: dừng nó và tạm dừng các module (như điều 9) |
| Tiến trình cháu sống sót sau khi dừng | `bind_to_job` + `kill_tree` như module; có test N3 |
| `EventKind` mới làm vỡ test khóa hoặc bộ gộp sự kiện của `ahw-app/src/state.rs` | Kiểm ở bước 7; `state.rs` phải có nhánh cho ba sự kiện mới |
| Hai engine (ứng dụng và `ahw run`) cùng chạy một workflow | Đã bị `EngineLock` chặn; không thêm gì |
| Module nguồn nằm trong workflow nhưng plugin đang tắt | Như module plugin tắt hiện nay: job tới thì module tạm dừng kèm lý do; không khởi chạy tiến trình nghe |

## 7. Chưa biết, phải tìm ra khi làm

- Bảng thuộc tính có hiện được một khóa cấu hình khi `BlockType.config` của module nguồn chỉ có `max_in_flight` (không có `command`).
- Có test khóa nào đếm số loại module trong bảng hay số mục trong trang plugin.
