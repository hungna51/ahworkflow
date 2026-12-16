# Tasks G11 (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc là một issue, một nhánh, một PR vào `staging`, dưới 1500 dòng. Test của từng việc ở [tests.md](tests.md); viết test trước, thấy đỏ, rồi mới viết code. Chuẩn hóa chạy `cargo` với `-j 4`.

## Lõi

- **B1. Module `run_workflow`, đường tạo job độc lập, `call_depth`, chống trùng và nhật ký hai chiều.**
  - `crates/ahw-core/src/model.rs`: thêm `between_split_and_gather(&Workflow, block_id) -> Option<(String, String)>` kiểm tra điều 43 (đích là `merge` kiểu `gather`, hoặc nằm giữa một `split` và `gather_for(&split.id)`).
  - `crates/ahw-core/src/registry.rs`: thêm `register_run_workflow(&ctx)` (tách khỏi `register_builtins` để giữ trọn bộ test G1, N1), định nghĩa `kind = "run_workflow"`, cổng vào `data` (`json`) và `files` (`file`), cổng ra `out` (`json`), cấu hình mặc định `workflow`, `block`, `data_port`, `files_port`, `max_depth: 20`.
  - `crates/ahw-core/src/engine/calling.rs` (mới) và `crates/ahw-core/src/engine.rs`:
    - Đường `dispatch_called` đọc `Workflow::load(&target_dir)` không lấy `EngineLock` (điều 17, N3), tách hoàn toàn khỏi `Engine::trigger` / `trigger_files` / `refuse_source` (điều 24, 46).
    - Giải quyết `workflow`: `"Chính workflow này"` (`__self__`) trỏ `caller_dir`, tên khác kiểm không chứa `/`, `\`, `..` và tìm ở `<caller_dir>.parent()` (hoặc dịch vụ gốc của test).
    - Kiểm điều 7, 11, 29, 42, 43: đủ cổng vào khi đích có cổng vào; không nằm giữa `split`–`merge(gather)`; `text` chỉ nhận chuỗi; lỗi thì không tạo job nào.
    - Truyền `call_depth` qua `runs/<job>/call_depth` (mặc định 0; `fan_out` chép xuống `<job>.<n>`); chạm `max_depth` báo lỗi kèm con số (điều 27, 28).
    - Khi đích là module nguồn của plugin: kiểm `QUEUE_MAX = 10_000` (điều 21), ghi `runs/<target_job>/origin.json` chỉ gồm `{block, plugin}` (đếm `max_in_flight` và trần plugin theo điều 19, 20; không ghi `state/sources` để không gửi `ack`/`done` hay áp trùng `key` theo điều 22, 23). Khi đích không phải module nguồn: không ghi `origin.json` (điều 44).
    - Chống trùng và dở dang qua `dispatch.json` ở workspace gọi (chỉ `enqueue` sau khi chuẩn bị xong `revision`, `call_depth`, `origin.json`, `in/`; cho phép sửa config và retry nếu lỗi trước lúc gửi, chống trùng nếu sập trước `finish`; điều 30, 31, 32, N2).
    - `out` trả `{workflow, block, job}`, job gọi đi tiếp ngay không chờ (điều 13, 14, 15, 16).
  - `crates/ahw-core/src/events.rs`, `report.rs`: sự kiện `CalledWorkflow` và `CalledBy` hiện trong nhật ký job hai bên (điều 18).
  - `crates/ahw-core/src/host.rs`, `crates/ahw-core/src/bin/ahw.rs`, `crates/ahw-app/src/main.rs`: gọi `register_run_workflow(&ctx)` cạnh `register_approval`.
  - Tests `RW-01` đến `RW-24`.

## Giao diện & Dòng lệnh

- **B2. Bảng module, bảng thuộc tính, canvas và CLI.**
  - `crates/ahw-app/src/palette.rs`: xếp `"run_workflow"` vào `Group::Output` (`"Đầu ra"`, nhóm đã có sẵn) kèm gọi `register_run_workflow` trong test palette.
  - `crates/ahw-app/src/inspector.rs`: bảng thuộc tính của `run_workflow` với ô chọn workflow đích (các workflow từ `catalog` + `"Chính workflow này"`), ô chọn module đích (mọi loại module không loại trừ), 2 ô chọn cổng theo điều 7 (tự chọn sẵn khi có đúng 1 cổng phù hợp), ô `"Số lần gọi nối tiếp tối đa"`; báo lỗi ngay tại bảng với các trường hợp điều 36 (mất workflow/module, còn cổng vào chưa gán, nằm giữa `split`–`merge(gather)`).
  - `crates/ahw-app/src/canvas/draw.rs`: vẽ tên workflow đích và tên module đích trên node `run_workflow` (điều 37).
  - `crates/ahw-core/src/bin/ahw.rs` / `command.rs`: bảo đảm thêm/sửa cấu hình `run_workflow` qua lớp lệnh chung và CLI (điều 38).
  - `crates/ahw-app/src/strings.rs`, `a11y.rs`: chuỗi tiếng Việt dùng `"module"` (không dùng `"khối"`), trợ năng bàn phím, theme sáng/tối và 375 px (điều 39).
  - Tests `RW-25` đến `RW-31`.

## Mẫu & Hoàn tất (bước 9)

- **B3. Workflow mẫu trong `examples/`, kiểm thử UI thật & viết `converge.md`.**
  - Tạo workflow mẫu trong `examples/` gồm một lời gọi workflow khác và một lời gọi chính nó có điểm dừng (điều 40, `RW-32`).
  - Thử tay trên ứng dụng ở 2 theme và cửa sổ 375 px (`RW-M1` đến `RW-M3`) và viết `docs/specs/G11-module-goi-workflow-khac/converge.md`.

## Thứ tự

```text
B1 → B2 → B3
```

B2 dùng `kind = "run_workflow"`, đăng ký ở `registry.rs`, và `model::between_split_and_gather` từ B1 nên làm tuần tự B1 → B2 → B3.

## Bước 6: Analyze

Soát lệch giữa `spec.md` (điều 1 đến 46, N1 đến N6), `plan.md` (M1–M8), `tasks.md` và `tests.md` ngày 2026-12-16:

| # | Mục soát | Kết quả |
|---|---|---|
| 1 | Ràng buộc test khóa G1 (`register_builtins`) và G7 (`ahw trigger` vào module nguồn) | Khớp: `register_run_workflow(&ctx)` tách khỏi `register_builtins` (M1), `dispatch_called` tách khỏi `trigger`/`trigger_files`/`refuse_source` (M2). Kiểm lại ở `RW-01` và `RW-15`. |
| 2 | Điều 19, 20, 22 so với `origin.json` và `send_done` trong `engine/sourcing.rs` | Khớp: ghi `runs/<job>/origin.json` mà không ghi `state/sources/<block>/` vừa tính vào `max_in_flight` + trần plugin, vừa không gửi `ack`/`done` hay chặn trùng `key` (`RW-12`, `RW-14`). |
| 3 | Điều 30, 31, 32, N2 (lỗi cấu hình sau đó sửa và retry; sập giữa chừng) | Khớp: `dispatch.json` chỉ đánh dấu `dispatched: true` sau khi `enqueue` xong; lỗi config dừng trước khi ghi `dispatched: true` nên bấm Tiếp tục sẽ chạy tạo job mới (`RW-18`), sập sau `enqueue` trả `out` cũ không tạo job đôi (`RW-23`). |
| 4 | Điều 42, 43 so với `inspector.rs` (điều 36) và runtime `run_workflow` (điều 29) | Khớp: `model::between_split_and_gather` và hàm kiểm cổng vào được gọi chung cả ở UI (cảnh báo trước khi chạy, `RW-27`) lẫn lúc chạy job (`RW-20`, `RW-21`). |
| 5 | `ahw trigger` vẫn giữ hành vi cũ (điều 24, 46) | Khớp: có test `RW-15` và `RW-24` chứng minh `ahw trigger` vào module nguồn vẫn bị từ chối như cũ và `ahw trigger` vào module giữa luồng không áp kiểm đủ cổng. |

Mọi điều 1–46 và N1–N6 đều đã gán việc và có test trong `tests.md`. Ba điểm chưa kiểm chi tiết (`inspector.rs`, `bin/ahw.rs` lệnh module, `catalog.rs` tên thư mục) chỉ ảnh hưởng B2 và sẽ đọc khi mở B2.
