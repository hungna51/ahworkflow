# Tests G11, Module gọi workflow khác (bước 7)

Trạng thái: **đã duyệt và khóa (PO, 16/12/2026).** Sau khi khóa: viết test từ bảng này trước, thấy đỏ, rồi mới viết code; **không sửa bảng này và không sửa test đã khóa để cho code qua**. Mọi test đã khóa trước G11 (gồm bộ đếm `register_builtins` của G1, bộ V8 `revision`, và bộ G7 `ln11`–`ln39` về `ahw trigger` từ chối module nguồn) giữ nguyên (N1).

Quy ước chung:

- Dùng thư mục gốc tạm chứa nhiều thư mục workflow (ví dụ `wfa`, `wfb`), plugin giả `ahw-test-plugin`, kho dữ liệu tạm.
- Cột "Điều" là số điều trong `spec.md` (1 đến 46) hoặc `N1`–`N6`.
- Test lõi đặt trong `crates/ahw-core/tests/rw_calling.rs` (hoặc chia `rw_calling.rs`, `rw_source.rs`, `rw_depth.rs` dưới `crates/ahw-core/tests/`); test giao diện trong `crates/ahw-app/src/` và `a11y.rs`.

## B1: Lõi `run_workflow` (`ahw-core`)

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| RW-01 | 1, N1 | `rw_calling.rs` | `register_builtins` giữ nguyên đúng số loại module G1 (không gồm `run_workflow`). `Engine::open` và `Host::open` nhận `kind = "run_workflow"` với cổng vào `data` (`json`), `files` (`file`) và cổng ra `out` (`json`). |
| RW-02 | 6, 7, 9, 10 | `rw_calling.rs` | A gọi B vào một `manual_input` (không cổng vào) có cổng `text` (`json`) và `files_port` (`file`): chuyển object JSON `{ "a": 1, "b": "x" }` và 2 tệp sang đúng `in/<cổng>`. Xóa/sửa tệp ở job A sau khi chạy không làm đổi tệp ở job B (chép độc lập). |
| RW-03 | 7, 9 | `rw_calling.rs` | Module đích B có `files_per_job = "each"` nhận 3 tệp từ `files`: vẫn chỉ tạo **đúng một** job chứa đủ cả 3 tệp (bỏ qua `files_per_job`). |
| RW-04 | 8, 9 | `rw_calling.rs` | Module `run_workflow` không nối cổng `data` và `files` khi gọi vào `manual_input`: vẫn tạo đúng 1 job ở B, không có cổng vào nào được ghi. |
| RW-05 | 11 | `rw_calling.rs` | Cổng nhận dữ liệu ở đích kiểu `text`: nhận `"xin chào"` thành công; gửi JSON `123` hoặc `{"x":1}` thì `run_workflow` lỗi kèm lý do và không tạo job nào ở B. |
| RW-06 | 4 | `rw_calling.rs` | Đổi tên hiển thị (`name`) của workflow B trong `workflow.json` nhưng giữ tên thư mục: A gọi vẫn tạo job ở B thành công. |
| RW-07 | 5 | `rw_calling.rs` | Workflow có `run_workflow` cấu hình "Chính workflow này" được sao chép/`catalog::import` sang thư mục mới mang tên khác: gọi chạy vào chính thư mục mới, không trỏ nhầm thư mục cũ. |
| RW-08 | 12 | `rw_calling.rs` | A gọi B tạo job `jb` lúc B ở revision 1; sau đó sửa `workflow.json` của B lên revision 2: `jb` chạy theo revision 1. |
| RW-09 | 13, 14, 15, 16 | `rw_calling.rs` | Workflow B đang **dừng** (hoặc một block của B ngủ/lỗi/bị hủy): A chạy qua `run_workflow`, đi tiếp qua `out` ngay (trả `{workflow, block, job}`) không chờ; job của B nằm trong hàng đợi khi B dừng và chạy khi B chạy. Hủy job A không hủy `jb` và hủy `jb` không hủy/lỗi A. |
| RW-10 | 17, N3 | `rw_calling.rs` | Workflow B đang chạy liên tục bằng `Host` (hoặc tiến trình riêng `ahw run` đang giữ `EngineLock` của B): A gọi B nhiều lần không lỗi khóa, B nhận và chạy job mới trong vòng <= 2 giây. Workflow không dùng `run_workflow` chạy y như trước (N4). |
| RW-11 | 18 | `rw_calling.rs` | Sau khi A gọi B thành công: nhật ký `ahw job` / `report::render` của job gọi nêu rõ workflow đích, module đích, mã job đích; nhật ký của job được gọi nêu rõ workflow gọi, module gọi, mã job gọi. |
| RW-12 | 19, 20 | `rw_source.rs` | Đích là module nguồn của plugin (`source = true`, `max_in_flight = 1`, trần plugin = 2): gọi 3 job vào module nguồn -> mỗi lúc chỉ chạy tối đa 1 job tại B, job rời nguồn vẫn tính vào `max_in_flight` và `PluginLimits` tới khi kết thúc (trừ lúc đỗ ở `approval` / `wait = true`). |
| RW-13 | 21 | `rw_source.rs` | Hàng đợi của module nguồn đích đã có sẵn 10 000 tệp: `run_workflow` lỗi với lý do `"hàng đợi đầy"`, không tạo thêm job thứ 10 001. |
| RW-14 | 22, 23 | `rw_source.rs` | Đích là module nguồn của plugin **đang không chạy tiến trình nghe** (hoặc đang tắt plugin ở bước nguồn nếu hợp lệ / tiến trình nghe dừng): vẫn nhận 2 lần gọi liên tiếp tạo 2 job mới riêng biệt; tiến trình nghe không nhận `ack`, `done` hay chặn trùng `key` cho các job này. |
| RW-15 | 24, N1 | `rw_source.rs` | Trong cùng repo/cùng test suite: `Engine::trigger` / `ahw trigger` vào đúng module nguồn đó **vẫn bị từ chối** với nguyên thông báo `"module nguồn chỉ nhận job từ tiến trình nghe của plugin"`. |
| RW-16 | 25, 26 | `rw_depth.rs` | Workflow X tự gọi chính nó trỏ vào module nguồn của X (`max_in_flight = 1`, có điều kiện dừng ở lần gọi 2): `Workflow::validate` nhận (không báo vòng `Cycle`), job 0 kết thúc xong mới chạy job 1, không bên nào kẹt hay deadlock. |
| RW-17 | 27, 28 | `rw_depth.rs` | Job ban đầu có `call_depth = 0`; qua 1 lần `run_workflow` -> `1`; qua `split` tạo job con -> vẫn giữ `1`; qua `run_workflow` tiếp -> `2`. Đặt `max_depth = 2` (và mặc định `20`): khi job mang `call_depth == max_depth` tới `run_workflow`, lỗi ngay kèm con số giới hạn, không tạo thêm job. |
| RW-18 | 29, 30 | `rw_calling.rs` | Các lỗi cấu hình làm `run_workflow` lỗi không tạo job: chưa chọn workflow/module; workflow bị xóa hoặc `workflow.json` hỏng; module đích bị xóa; cổng chọn không còn hoặc đổi kiểu; module đích đổi từ không-cổng-vào sang có-cổng-vào. Sau khi sửa cấu hình và `resume` lại module gọi, job gọi chạy lại và tạo job ở đích thành công. |
| RW-19 | 6, 41 | `rw_calling.rs` | Đích là một module giữa luồng (ví dụ `process`) hoặc module cuối (`write_files`): job được gọi bắt đầu thẳng tại module đích (các module trước đích không chạy), xử lý dữ liệu và đi tiếp dây phía sau tới hết. Đích có thể là `approval`, `folder_watch`, hoặc chính một `run_workflow` khác. |
| RW-20 | 7, 42 | `rw_calling.rs` | Đích là `merge` kiểu `branch` có 2 cổng vào `a`, `b` (hoặc module có cả cổng dữ liệu và cổng tệp): nếu một cổng vào không nhận được dữ liệu (không cấu hình, không nối dây `data`, hoặc `files` rỗng 0 tệp), `run_workflow` lỗi ngay, lý do nêu đúng tên từng cổng thiếu, không tạo job nào. |
| RW-21 | 29, 43 | `rw_calling.rs` | Đích là `merge` kiểu `gather`, hoặc là một `process` nằm giữa `split` và `merge` kiểu `gather` của `split` đó: `run_workflow` lỗi ngay kèm lý do, không tạo job kẹt nào. |
| RW-22 | 44 | `rw_calling.rs` | Gọi vào một module có cổng vào đứng **sau** một module nguồn: job mới chạy bình thường, không tính vào `max_in_flight` của module nguồn đó hay trần chung của plugin. |
| RW-23 | 31, 32, N2 | `rw_calling.rs` | Giả lập chết / hủy giữa lúc chuẩn bị tệp (chưa `enqueue`): hàng đợi đích không có job dở; chạy lại tạo đúng 1 job. Giả lập sập sau khi `dispatch.json` ghi `dispatched: true` nhưng trước khi caller ghi `done.json`: `recover` / chạy lại `run_workflow` trả `out` cũ, **không** tạo job thứ 2 ở đích. |
| RW-24 | 46, N5, N6 | `rw_calling.rs` | `ahw trigger` vào module giữa luồng vẫn chạy không kiểm đủ cổng hay `split`–`gather`. Mọi khóa/lỗi/log của `run_workflow` không chứa từ `"Teams"` / `"đơn"`, và ngoài tạo job mới không sửa bất kỳ cài đặt hay tệp nào khác của workflow đích. |

## B2: Giao diện `ahw-app` & Dòng lệnh `ahw`

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| RW-25 | 34 | `palette.rs` | `"run_workflow"` hiện trong bảng module ở nhóm `"Đầu ra"` (`Group::Output`) với nhãn `"Gọi workflow"`. |
| RW-26 | 35, 7 | `inspector.rs` | Bảng thuộc tính của `run_workflow` liệt kê: ô chọn workflow đích (gồm các workflow trong gốc + `"Chính workflow này"`), mọi module trong workflow đích (không loại kiểu nào), hai ô chọn cổng đúng nhóm (cổng ra khi đích không có cổng vào; cổng vào khi đích có cổng vào) và tự chọn sẵn khi có đúng 1 cổng phù hợp, ô `max_depth`. |
| RW-27 | 36, 42, 43 | `inspector.rs` | Khi workflow đích bị xóa, module đích không còn, một cổng vào của module đích chưa gán nhận giá trị, hoặc module đích nằm giữa `split` và `merge(gather)`: bảng thuộc tính hiện cảnh báo rõ nêu tên ngay trong UI trước khi chạy. |
| RW-28 | 37 | `canvas/draw.rs` | Node `run_workflow` trên canvas hiển thị tên workflow đích và tên module đích. |
| RW-29 | 38 | `ahw` CLI tests | Thêm module `run_workflow` và sửa `config` qua lớp lệnh / CLI `ahw` thành công, đọc lại khớp với UI. |
| RW-30 | 39 | `a11y.rs`, `inspector.rs`, `strings.rs` | Các điều khiển mới trong bảng module, bảng thuộc tính và node canvas có tên truy cập, tới được bằng Tab; toàn bộ chuỗi mới trong `strings.rs` là tiếng Việt và không chứa `"khối"` (dùng `"module"`). |
| RW-31 | 39 | `app.css`, `inspector.rs` | Các điều khiển mới hiển thị đúng ở theme sáng, theme tối và cửa sổ rộng 375 px (không tràn ngang). |

## B3: Workflow mẫu & Thử tay (bước 9)

| Mã | Điều | Ở đâu / Cách | Thì |
|---|---|---|---|
| RW-32 | 40 | `examples/` (test nạp + chạy mẫu) | Workflow mẫu mới trong `examples/` nạp hợp lệ, có 1 lời gọi sang workflow khác và 1 lời gọi chính nó có điểm dừng; chạy qua hết tới lúc dừng gọn. |
| RW-M1 | 34–37 | Thử tay trên app | Kéo `"Gọi workflow"` vào canvas, chọn workflow đích/module/cổng, thấy tên workflow + module hiện trên node, chạy và xem nhật ký hai bên. |
| RW-M2 | 39 | Thử tay trên app | Kiểm bảng thuộc tính và canvas ở theme sáng, theme tối và cửa sổ 375 px. |
