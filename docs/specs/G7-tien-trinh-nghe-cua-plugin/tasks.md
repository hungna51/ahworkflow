# Tasks G7 (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc một issue, một nhánh, một PR vào `staging`, dưới 1500 dòng, xanh riêng. Test mã `LN-..` ở `tests.md` (bước 7, PO khóa). Viết test trước, rồi mới viết code; không sửa test khóa. Việc sau dựa trên việc trước, trừ L6.

## Lõi

- **L1. Khai báo và tiến trình nghe.**
  - `plugin.rs`: `Manifest.listen`; `BlockDecl` thêm `source`, `wait`, `config`; kiểm khai báo (module nguồn không có cổng vào; `source` và `wait` không đi cùng; có `source` hoặc `wait` thì phải có `[listen]`; khóa `config` trùng tên dành riêng); đăng ký dịch vụ `plugin.listen:<id>`; `bind_to_job`, `kill_tree` thành `pub(crate)`; `run_process_with` thêm `config` vào stdin khi plugin có khai.
  - `registry.rs`: `BlockType` thêm `plugin`, `source`, `wait`; module nguồn chạy kiểu chuyển thẳng.
  - `listen.rs` (mới): khởi chạy, ghi và đọc dòng, dừng trong 5 giây, nhật ký `runs/listen/<plugin>.log` giữ 1 MB cuối và che bí mật.
  - `engine.rs`: tác vụ nghe theo plugin (K1); gửi `blocks` và `ready`; gửi lại `blocks` khi dấu vân tay đổi (K14); khởi chạy khi module đầu tiên xuất hiện, dừng khi module cuối bị xóa; tự thoát thì các module của plugin tạm dừng, chạy lại khi một module được tiếp tục hoặc engine chạy lần kế.
  - `events.rs`: `ListenerExited`.
  - `ahw-test-plugin`: chế độ `listen <kịch bản>`.
  - Test LN-01 đến LN-12.
- **L2. Job từ plugin.** `engine.rs`: xử lý dòng `job`; `state/sources`, `runs/<job>/origin.json` (K5, K12); `ack`, `nack`; `live_jobs` (K6); `done` và gửi lại `done` (K18); giới hạn 10 000 job chờ (K19); `ahw trigger` vào module nguồn bị từ chối. Đo `live_jobs` với 5000 job. Test LN-13 đến LN-20.
- **L3. Job đứng chờ plugin.** `engine.rs`: `state/parked`, `park_plugin`, `resume_parked` (K11), `cancel`, gửi lại `wait` lúc khởi chạy (K17), `recover` bỏ qua job đỗ; `plugin.rs`: mã thoát 75 ghi `outcome: "wait"` vào `run.json` (K10); `events.rs`: `AwaitingPlugin`, `Resumed`; `snapshot.rs`: job chờ plugin. Test LN-21 đến LN-26.
- **L4. Giới hạn.** `engine.rs`: đếm job đang chạy theo module nguồn (K7), cổng chặn ở `block_loop` (K8); `plugin_limits.rs` (mới): dịch vụ `plugin.limits` (K9), cấp ở `ahw-app/src/main.rs` và `bin/ahw.rs` cạnh `ai.limits`; `plugin_settings.rs`: khóa `ahw.max_in_flight` (K15). Chạy lặp ba test chập chờn và test mới 20 lần (plan mục 5). Test LN-27 đến LN-31.

## Giao diện và dòng lệnh

- **L5.** `ahw-app`: `palette.rs` (nhóm "Đầu vào" theo `source`), `inspector.rs` và `config_form.rs` (ô `max_in_flight`, ô cho khóa `config`), `status.rs` và `canvas/draw.rs` ("Đang chờ" kèm lý do; module dừng vì tiến trình nghe thoát), `plugins_page.rs` (dòng tiến trình nghe, ô trần), `state.rs` (ba sự kiện mới), `strings.rs` (chữ dùng "module"); `bin/ahw.rs`: `ahw status`, `ahw plugin install`. Test LN-32 đến LN-39.

## Tài liệu

- **L6.** `docs/decisions.md`: ghi việc đảo "không làm hook chạy ngầm" và tóm tắt giao thức; `plugins-mau/README.md`: cách viết tiến trình nghe, chín loại dòng, mã thoát 75, `config`; `docs/folder-map.json`. Không có test. Làm được bất kỳ lúc nào sau L3.

## Thứ tự

```
L1 → L2 → L3 → L4 → L5
            └→ L6
```

## Bước 6: Analyze

Soát `spec.md` (điều 1 đến 52, N1 đến N5), `plan.md` (K1 đến K19), danh sách việc này và `tests.md` ngày 2026-12-15.

**Mọi điều của spec đều thuộc một việc và có test**, trừ hai chỗ không đo được, ghi ở cuối `tests.md`: điều 22 (job chờ không hết hạn: không có gì để hết hạn) và nửa đầu điều 48 (thứ tự giữa các module nguồn *không* được bảo đảm).

**Lệch đã tìm thấy và đã sửa:**

| # | Lệch | Sửa |
|---|---|---|
| 1 | Điều 37 không nói stdin của module ra sao khi plugin không khai `config` | Spec: không khai thì stdin y như trước, không có khóa `config` (giữ N4) |
| 2 | Plan mục 7 ghi "chưa biết `ai.limits` có được cấp cho `ahw run` không" | Có, ở `bin/ahw.rs:555`. `plugin.limits` cấp cùng chỗ. Đã ghi vào L4 và xóa khỏi mục 7 |
| 3 | Plan mục 7 ghi "chưa biết `split` đặt tên job con thế nào" | `<job>.<n>` (`engine.rs:737`). `origin.json` của job gốc phủ job con bằng tiền tố. Đã xóa khỏi mục 7 |
| 4 | Plan mục 4 chia 6 PR nhưng không có tên việc | Việc L1 đến L6 khớp PR 1 đến 6 |
| 5 | Spec điều 34 (plugin giả) nằm ở phần giao diện nhưng mọi test lõi cần nó | Xếp vào L1 |

**Còn hai điều chưa biết** (plan mục 7), chỉ biết khi làm: bảng thuộc tính vẽ gì cho module không có `command`; có test khóa nào đếm số loại module hay số mục ở trang plugin.

**Rủi ro thứ tự:** L5 đụng nhiều tệp giao diện đang được các nhánh chỉnh theo ngày sửa. Rebase L5 lên `staging` ngay trước khi mở PR.
