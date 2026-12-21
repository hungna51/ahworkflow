# G11: Module gọi workflow khác, plan (bước 3)

Trạng thái: **chờ tech lead (PO) duyệt bước 3.** Làm theo `spec.md` (điều 1 đến 46, N1 đến N6). Đọc mã thật tại `origin/staging` (`1e2c809`): `crates/ahw-core/src/engine.rs`, `engine/sourcing.rs`, `registry.rs`, `store.rs`, `ai/mod.rs`, `bin/ahw.rs`, `crates/ahw-app/src/palette.rs`, `main.rs`. Chỗ nào chưa đọc kỹ đều ghi "chưa kiểm".

## Ràng buộc từ test đã khóa

- **Bộ module G1 (`N1`):** `registry::register_builtins` liệt kê bộ G1 cố định mà các test đã khóa đang đếm (`registry.rs:85-92`). Không thêm `run_workflow` vào `register_builtins`; đăng ký riêng bằng `register_run_workflow(&ctx)` giống `register_approval` (`host.rs:70`, `engine.rs:142`, `ahw-app/src/main.rs:176-178`).
- **`BlockType` (`N1`, `G7 K3`):** Các test đã khóa dựng trực tiếp `BlockType { kind, inputs, outputs, config, run }`, nên giữ nguyên định nghĩa `BlockType`.
- **G7 điều 15 (`điều 24`, `điều 46`, `N1`):** `Engine::trigger`, `trigger_files`, `refuse_source` (`engine/sourcing.rs:43-51`) và `ahw trigger` (`bin/ahw.rs:138-153`) giữ nguyên hành vi: từ chối module nguồn bằng `"module nguồn chỉ nhận job từ tiến trình nghe của plugin"`, không kiểm đủ cổng vào hay giữa `split`–`merge(gather)`.
- **Định dạng `runs/<job>/` hiện có (V8):** Giữ nguyên tệp lưu `revision` của V8; dữ liệu đếm lần gọi nối tiếp (`call_depth`) và dấu chống gửi trùng dùng tệp riêng trong `runs/<job>/` và `workspaces/`.

## Quyết định kỹ thuật (AI đề xuất, có lý do)

- **M1. Tên mã, cổng, cấu hình mặc định và vị trí đăng ký (`điều 1, 2, 28, 34`):**
  - `kind = "run_workflow"`, đăng ký qua `registry::register_run_workflow(&ctx)` cạnh `register_approval` ở `Engine::open`, `Host::open`, `ahw-app/src/main.rs` và test `palette.rs`.
  - Cổng vào: `data` (`json`), `files` (`file`). Cổng ra: `out` (`json`).
  - Cấu hình mặc định: `workflow: ""` (dùng `"__self__"` hoặc một hằng riêng cho "Chính workflow này"), `block: ""`, `data_port: ""`, `files_port: ""`, `max_depth: 20`.
  - Chụp `WeakContext` vào closure `Runner` (theo đúng mẫu `ai::mod::runner(&ctx)` ở `ai/mod.rs:42`) để đọc được loại module đích (`registry::get`, `plugin::block_meta`) và ghi sự kiện hai chiều (`events::record`).
  - `Group::of("run_workflow")` đặt vào `Group::Output` (`crates/ahw-app/src/palette.rs:363` **đã có** nhóm `"Đầu ra"`).

- **M2. Đường tạo job riêng cho `run_workflow`, tách khỏi `trigger` / `trigger_files` và không lấy `EngineLock` (`điều 16, 17, 24, N3`):**
  - Mở một hàm `engine::dispatch_called(&ctx, &target_wf_dir, &DispatchSpec)` (không dùng `Engine::trigger` hay `trigger_files`, không gọi `refuse_source`, không gọi `EngineLock::acquire` ở workflow đích).
  - Hàm này chỉ đọc `Workflow::load(&target_wf_dir)` rồi chuẩn bị `runs/<job>/revision`, `runs/<job>/call_depth`, (nếu là module nguồn) `runs/<job>/origin.json`, thư mục `workspaces/<target_block>/<job>/in/`, cuối cùng gọi `Queue::open(&target_wf_dir, &target_block)?.enqueue(...)`.
  - **Tìm thư mục workflow đích (`điều 3, 4, 5`):** `caller_dir` lấy từ `input.workspace.ancestors().nth(3)` (`<wf>/workspaces/<block>/<job>` -> `<wf>`). Nếu cấu hình chọn "Chính workflow này", dùng ngay `caller_dir`. Nếu là tên thư mục khác, kiểm tra tên thư mục không rỗng và không chứa `/`, `\`, `..`, rồi ghép với gốc `<caller_dir>.parent()` (nơi chứa các workflow trong thư mục dữ liệu, trừ trường hợp test tự truyền `workflows_root` qua dịch vụ trong `Context` nếu cần). Chưa kiểm xem `catalog.rs` cho phép đặt tên thư mục có dấu cách hoặc sâu hơn 1 cấp không (cần kiểm khi vào bước 5/8).

- **M3. Đọc `BlockType` mục tiêu và ghi vào đúng cổng đích (`điều 6, 7, 8, 9, 10, 11, 33`):**
  - Lấy định nghĩa cổng của `target_block` từ `registry::get(&ctx, &target_block.kind)` (hiện đã gồm mọi module dựng sẵn, `approval`, `ai`, và plugin). Nếu loại module không có trong `Context` -> lỗi.
  - Chọn nhóm cổng theo điều 7:
    - Nếu `target_ty.inputs.is_empty()` (`manual_input`, `folder_watch`, module nguồn của plugin): cho phép chọn trong `target_ty.outputs`. Khi chạy, ghi giá trị vào `workspaces/<target>/<job>/in/<port_name>` (theo đúng quy ước `manual_input` chuyển `in/<port>` thành `out/<port>` và `make_job` ở `engine/sourcing.rs:284`).
    - Nếu `!target_ty.inputs.is_empty()`: cho phép chọn trong `target_ty.inputs`.
  - Khi ghi cổng dữ liệu:
    - Kiểm `data_port` tồn tại và mang kiểu `json` hoặc `text`. Nếu `input.inputs.get("data")` có giá trị:
      - `text`: chỉ nhận `Value::String`, khác chuỗi thì lỗi kèm lý do (`điều 11`).
      - `json` hoặc `text` hợp lệ: ghi `write_atomic` vào `inbox.join(data_port).join(VALUE)`.
    - Khi ghi cổng tệp (`files_port` phải thuộc kiểu khác `"text"`/`"json"`): nếu `input.inputs.get("files")` trỏ thư mục có tệp, sao chép từng tệp bằng `copy_into` vào `inbox.join(files_port)` (`điều 10`, không giữ chung tệp). Không giới hạn kích thước hay số tệp (`điều 33`).

- **M4. Kiểm "đủ cổng vào" và "không vào giữa `split` và `merge(gather)`" (`điều 29, 36, 42, 43`):**
  - **Đủ cổng vào (`điều 42`):** Khi `!target_ty.inputs.is_empty()`, với từng cổng `p` trong `target_ty.inputs`:
    - Nếu `p.name == data_port`: cần `input.inputs.contains_key("data")`.
    - Nếu `p.name == files_port`: cần thư mục của cổng `files` có ít nhất 1 tệp.
    - Ngược lại: thiếu cổng `p.name`. Lỗi ngay nếu còn bất kỳ cổng thiếu nào, nêu đủ tên từng cổng thiếu và không tạo job.
  - **Không vào giữa `split` và `merge(gather)` (`điều 43`):** Viết một hàm dùng chung `model::between_split_and_gather(wf: &Workflow, block_id: &str) -> Option<(String, String)>`:
    - Trả `Some` nếu `target` là `merge` kiểu `gather`, hoặc nếu trên đồ thị `wf.wires` có một nút `s` (`kind == "split"`) có đường đi tới `target` và từ `target` đi tiếp (không đi qua `wf.gather_for(&s.id)`) tới được `wf.gather_for(&s.id)`.
    - Hàm này được gọi cả lúc kiểm trước khi chạy (`inspector` ở `điều 36`) lẫn lúc job tới `run_workflow` (`điều 29`).

- **M5. Tương tác với module nguồn của plugin (`điều 19, 20, 21, 22, 23, 44`):**
  - Kiểm `plugin::block_meta(&ctx, &target_block.kind).is_some_and(|m| m.source)`:
    - Nếu là module nguồn:
      - Kiểm `QUEUE_MAX = 10_000` (`fs::read_dir(target_dir.join("state/queues").join(target_id)).count() >= 10_000` -> lỗi `"hàng đợi đầy"`, `điều 21`, giống `sourcing.rs:265`).
      - Ghi `runs/<target_job>/origin.json` gồm `{ "block": target_id, "plugin": meta.plugin }` (`điều 19, 20`) — đọc kiểm từ `engine/sourcing.rs:110-120`: `Engine::running()` chỉ đọc `block` trong `origin.json` để tính vào `max_in_flight` và trần plugin, còn `send_done` (`sourcing.rs:308-330`) chỉ quét `state/sources/<block>/`, nên không ghi `state/sources/` sẽ tự nhiên **không** gửi `ack`/`done` và **không** áp luật trùng `key` (`điều 22`).
    - Nếu KHÔNG phải module nguồn (kể cả module đứng sau module nguồn): không ghi `origin.json`, nên không tính vào `max_in_flight` hay trần plugin (`điều 44`).

- **M6. Đếm `call_depth` và chống gọi trùng/dở dang (`điều 27, 28, 31, 32, N2`):**
  - Lưu số lần gọi nối tiếp ở `runs/<job>/call_depth` (chuỗi số thập phân, vắng thì coi là `0`).
  - Ở `fan_out` (`engine.rs`): khi `split` sinh `<job>.<n>`, chép `call_depth` của `<job>` sang `runs/<child>/call_depth`.
  - Lúc `run_workflow` chạy: đọc `depth` của `caller_job`; nếu `depth >= max_depth` (mặc định 20), lỗi ngay kèm `max_depth`, không tạo job (`điều 28`). Nếu hợp lệ, chọn ID job đích từ bản ghi idempotent `<caller_ws>/dispatch.json`:
    - Trước khi chuẩn bị job đích, kiểm `<caller_ws>/dispatch.json`: nếu chưa có (hoặc trỏ mục tiêu khác vì user vừa sửa config sau lỗi ở điều 30), sinh `target_job = Ulid::generate()` mới và ghi `dispatch.json` (`target_dir`, `target_block`, `target_job`, `dispatched: false`).
    - Nếu `dispatch.json` đã có `dispatched: true` và cùng mục tiêu -> trả ngay `out` cũ, **không tạo job lần 2** (chống trùng khi crash giữa sau `enqueue` và trước `finish`, `điều 32, N2`).
    - Ghi xong toàn bộ (`revision`, `call_depth = depth + 1`, `origin.json` nếu nguồn, `in/`), cuối cùng mới gọi `Queue::enqueue` rồi đánh dấu `dispatched: true`. Nhờ vậy nếu sập giữa chừng khi đang chép tệp: hàng đợi đích **chưa** có job nào (`điều 31`); khi chạy lại, dùng đúng `target_job` đó ghi lại sạch `in/` rồi `enqueue` (chống trùng tuyệt đối).

- **M7. Hai tiến trình cùng ghi hàng đợi (`điều 17, N3`):**
  - Đã đọc kiểm `crates/ahw-core/src/store.rs:158-247`: `Queue::push` ghi `state/queues/<block>/<seq>_<job>.json` qua `write_atomic`. Vì `<job>` là ULID riêng biệt nên hai tiến trình (`run_workflow` và engine đích / `make_job` / `ahw trigger`) đẩy đồng thời **không bao giờ ghi đè mất tệp của nhau**; khi hai tiến trình cùng đọc chung một `seq`, `Queue::scan` sắp tiếp theo ULID `job` và nhận đủ cả hai trong vòng `<= 2 giây` (nhịp `POLL = 50ms` ở `engine.rs:39`). Không cần thêm lock ngang hàng đợi.

- **M8. Kiểm vòng & Giao diện (`điều 25, 35, 36, 37, 38, 39, 40`):**
  - Nối vòng: `Workflow::validate` không đổi (chỉ kiểm `wf.wires` của đồ thị đơn, nên `run_workflow` trỏ về chính workflow hiện tại hợp lệ, `điều 25`).
  - Nhật ký hai chiều (`điều 18`): thêm sự kiện `CalledWorkflow { target_workflow, target_block, target_job }` ghi ở caller và `CalledBy { caller_workflow, caller_block, caller_job }` ghi ở workflow đích qua `events::record` (cũng không lấy `EngineLock`).
  - `ahw-app` & `ahw`: thêm mục trong `palette.rs` (nhóm `Group::Output`), bảng thuộc tính `inspector.rs` (kèm ô chọn workflow/module/cổng, kiểm sẵn cảnh báo điều 36 và kiểm đủ danh sách cổng, nhãn dùng chữ `"module"`), `canvas/draw.rs` (hiện workflow + module đích trên node), lệnh qua `Editor`/CLI (`điều 38`), và workflow mẫu trong `examples/` (`điều 40`).

## Cấu trúc mã dự kiến

| Chỗ | Việc |
|---|---|
| `crates/ahw-core/src/model.rs` | Hàm `between_split_and_gather(&Workflow, block_id)` kiểm điều 43 |
| `crates/ahw-core/src/registry.rs` | `register_run_workflow(&ctx)` (ngoài `register_builtins`) |
| `crates/ahw-core/src/engine/calling.rs` (mới) + `engine.rs` | `dispatch_called`, truyền `call_depth` trong `fan_out`, chống trùng bằng `dispatch.json`, hỗ trợ `origin.json` của nguồn + `QUEUE_MAX` |
| `crates/ahw-core/src/events.rs`, `report.rs` | Hai sự kiện nhật ký gọi/được gọi hai chiều (điều 18) |
| `crates/ahw-core/src/host.rs`, `crates/ahw-core/src/bin/ahw.rs`, `crates/ahw-app/src/main.rs` | Gọi `register_run_workflow(&ctx)` cạnh `register_approval`; kiểm `ahw` lệnh tạo/sửa `run_workflow` (điều 38) |
| `crates/ahw-app/src/palette.rs`, `inspector.rs`, `canvas/draw.rs`, `strings.rs`, `a11y.rs` | Nhóm `Đầu ra`, bảng thuộc tính + cảnh báo điều 36, chữ trên node, chuỗi tiếng Việt không chứa "khối", test a11y + theme + 375px |
| `examples/` | Workflow mẫu có gọi workflow khác và gọi chính nó có điểm dừng (điều 40) |

## Thứ tự làm và cỡ PR dự kiến

Chia 3–4 PR vào `staging`, mỗi PR dưới 1500 dòng, xanh riêng:
1. **PR 1 (Lõi gọi vào module thường & nguồn):** `between_split_and_gather`, `register_run_workflow`, `engine/calling.rs` (`dispatch.json`, `call_depth`, `origin.json`, `QUEUE_MAX`), nhật ký 2 bên, và bộ test lõi cho điều 1–33, 41–46, N1–N6.
2. **PR 2 (Giao diện `ahw-app` & CLI):** `palette.rs`, `inspector.rs` (kèm đọc cấu hình workflow khác từ `catalog`), cảnh báo điều 36, `canvas/draw.rs`, `strings.rs`, `a11y.rs`, lệnh CLI (điều 38).
3. **PR 3 (Workflow mẫu & Converge):** workflow mẫu trong `examples/` (điều 40), chạy thử trên giao diện 2 theme & 375px, `converge.md`.

## Rủi ro & Chưa biết (cần kiểm khi thực hiện)

- **Kiểm tra cấu trúc `inspector.rs` và `config_form.rs` ở `ahw-app`:** chưa đọc mã hai tệp này (chỉ biết `palette.rs` đã có `Group::Output`), nên khi làm PR 2 cần đọc xem bảng thuộc tính lấy danh sách workflow qua `catalog::list` bằng cách nào (nhận `workflows_root` hay `DataDir` từ đâu).
- **Lệnh CLI (`điều 38`):** chưa đọc toàn bộ `crates/ahw-core/src/bin/ahw.rs` phần sửa/thêm module để xác nhận `ahw` nhận cấu hình `run_workflow` hay cần hỗ trợ thêm tham số.
- **Lọc tệp trùng tên trong `files`:** khi `input.inputs.get("files")` chứa nhiều tệp và chép vào `inbox.join(files_port)`, giữ nguyên `copy_into` hiện có của `ahw-core`.
- **Workflow đích chưa tồn tại `state/queues` khi đang dừng:** `Queue::open` tự gọi `create_dir_all`, an toàn cả khi workflow đích chưa từng chạy bao giờ.

## Lệch với spec

- Không có điểm lệch chủ ý; nếu khi đọc `inspector.rs` hoặc `bin/ahw.rs` thấy cần chỉnh nhỏ giao diện cấu hình sẽ báo lại ở bước 4/5.

## Ba điểm AI tự điền trong spec (xin PO chốt ở bước 3)

Trong `spec.md`, ba điểm dưới đây PO đã để sang bước 3 chốt cùng plan:
1. **Nhóm cổng đích (điều 7):** Module đích không có cổng vào (`manual_input`, `folder_watch`, module nguồn plugin) thì bảng thuộc tính liệt kê **các cổng ra** và ghi vào `in/<cổng_ra>`; module đích có cổng vào thì liệt kê **các cổng vào** và ghi vào `in/<cổng_vào>`; không dùng hai tên cố định `text`, `file` như `ahw trigger`. **Đề xuất:** giữ đúng điều 7.
2. **Không loại kiểu nào làm module đích (điều 6):** Cho phép chọn mọi kiểu gồm cả `folder_watch`, `approval`, `write_files`, `run_workflow` (trường hợp gọi thẳng `run_workflow` được chặn vô hạn bởi `call_depth` / `max_depth`). **Đề xuất:** giữ đúng điều 6.
3. **`ahw trigger` giữ nguyên hành vi cũ (điều 24, 46):** Không áp kiểm tra "đủ cổng vào" (điều 42) hay "chặn giữa `split`–`merge(gather)`" (điều 43) vào `Engine::trigger` / `trigger_files` / `ahw trigger`; các kiểm tra mới và quyền vào module nguồn chỉ áp riêng cho `run_workflow`. **Đề xuất:** giữ đúng điều 24, 46 để bảo toàn mọi test đã khóa (N1).
