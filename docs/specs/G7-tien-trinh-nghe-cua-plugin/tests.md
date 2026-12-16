# Tests G7, Tiến trình nghe của plugin (bước 7, đã khóa)

Trạng thái: **đã duyệt và khóa (PO, 2026-12-15).** Sau khi khóa: người làm viết test code từ bảng này trước, rồi mới viết code; **không sửa bảng này và không sửa test để cho code qua**. Nếu một test cũ đỏ vì G7 thì dừng, lập danh sách test thật sự đỏ và báo PO.

Quy ước chung cho mọi test:

- **Plugin giả** `ahw-test-plugin listen <kịch bản>` (LN-10) thay plugin thật: kịch bản là các bước `send`, `expect`, `sleep_ms`, `exit`, `raw`; mọi dòng nó nhận ghi vào `received.jsonl`. Không gọi mạng.
- Thư mục dữ liệu và thư mục workflow tạm; kho khóa trong bộ nhớ (`AHW_SECRETS=memory`); `EngineLock` thật trên thư mục tạm.
- "Tiến trình nhận dòng X" nghĩa là dòng đó có trong `received.jsonl`. "Chờ" trong test là chờ điều kiện có hạn 10 giây, không ngủ cố định.
- Cột "Điều" là số điều trong `spec.md` (1 đến 52) hoặc N1 đến N5.
- Test lõi ở `ahw-core/tests/`, dùng `tests/support/plugin_rig.rs`. Test giao diện là test đơn vị trong `ahw-app/src/`.

## L1: khai báo và tiến trình nghe

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| LN-01 | 1, 10, 36 | `ln01_manifest.rs` | `plugin.toml` có `[listen]`, một module `source`, một module `wait`, `config` ba kiểu (chữ, số, bật/tắt) nạp được; các khóa `config` có trong kiểu module đã đăng ký. Mỗi trường hợp sau làm plugin **không nạp**, kèm lý do nêu tên module: module nguồn có cổng vào; `source` và `wait` cùng lúc; `source` hoặc `wait` mà không có `[listen]`; `[listen]` có `command` rỗng; khóa `config` là `command`, `timeout_s`, `env`, `retry`, `concurrency` hoặc `max_in_flight`. |
| LN-02 | 2, 38 | `ln02_lifecycle.rs` | Workflow có ba module của plugin: engine chạy thì có **đúng một** tiến trình nghe. Workflow không có module nào của plugin: không có tiến trình. Thêm module đầu tiên của plugin lúc engine đang chạy: tiến trình khởi chạy. Xóa module cuối cùng: tiến trình dừng. Plugin không có `[listen]`: không bao giờ có tiến trình. |
| LN-03 | 3 | `ln02_lifecycle.rs` | Tiến trình nghe nhận `AHW_SETTING_*` của plugin, kể cả mục bí mật; thư mục làm việc là thư mục plugin. |
| LN-04 | 4, 7, 43 | `ln04_blocks.rs` | Sau khi khởi chạy, tiến trình nhận `blocks` liệt kê mọi module của plugin trong workflow (mã, loại, và `config` chỉ gồm khóa plugin khai, với giá trị người dùng đã đặt), rồi `ready`. Đổi cấu hình một module của plugin: nhận `blocks` mới. Đổi một module không thuộc plugin: không nhận gì. |
| LN-05 | 5, 39, N5 | `ln05_log.rs` | stderr của tiến trình nằm ở `runs/listen/<plugin>.log`. Giá trị bí mật in ra stderr hiện thành `***`. In 3 MB: tệp không quá 1 MB và chứa dòng cuối cùng đã in. |
| LN-06 | 6 | `ln06_bad_lines.rs` | Tiến trình gửi lần lượt: một dòng không phải JSON, một đối tượng có loại lạ, một dòng 2 MB, rồi một dòng `job` hợp lệ. Engine vẫn chạy, nhật ký có ba dòng ghi nhận, và job từ dòng hợp lệ được tạo. |
| LN-07 | 8, N3 | `ln07_stop.rs` | Dừng engine: tiến trình thoát khi stdin đóng. Tiến trình bỏ qua stdin: bị buộc dừng trong 7 giây kể từ lúc dừng. Tiến trình đã sinh một tiến trình con: sau khi dừng cả hai đều không còn. Tắt plugin lúc engine đang chạy: tiến trình dừng, engine vẫn chạy. |
| LN-08 | 9, 40, N1 | `ln08_exit.rs` | Tiến trình tự thoát mã 3, và ở lần khác tự thoát mã 0: mọi module của plugin trong workflow tạm dừng vì lỗi, lý do có mã thoát và dòng stderr cuối; có sự kiện `ListenerExited`; module không thuộc plugin vẫn nhận và chạy job; engine không dừng. Tiếp tục **một** module: tiến trình khởi chạy lại và **mọi** module của plugin trở lại chạy. Lệnh nghe trỏ tới chương trình không có: như tự thoát. Dừng rồi chạy lại engine khi các module đang tạm dừng vì lý do này: chúng tự trở lại chạy; module tạm dừng vì lý do khác thì không. |
| LN-09 | 37 | `ln09_config_stdin.rs` | Module thường của plugin có khai `config`: stdin của lệnh có `job`, `inputs` và `config`; `config` chỉ gồm các khóa đã khai, mang giá trị người dùng đặt (hoặc mặc định), không có `command`, `timeout_s`, `env`. Plugin không khai `config`: stdin không có khóa `config`. |
| LN-10 | 34 | `ln10_test_plugin.rs` | `ahw-test-plugin listen`: `send` in đúng dòng; `expect` chờ tới khi nhận dòng loại đó; `raw` in nguyên văn; `exit` thoát đúng mã; mọi dòng nhận được có trong `received.jsonl` theo thứ tự; hết kịch bản thì đứng tới khi stdin đóng rồi thoát mã 0. |
| LN-11 | 51 | `ln11_cli.rs` | `ahw run` trên workflow có module của plugin: tiến trình nghe khởi chạy và nhận `blocks`. `ahw step`: không có tiến trình nghe. |
| LN-12 | N4 | cả bộ test hiện có | Mọi test đã khóa trước G7 qua mà không sửa dòng nào; `pl27_sample.rs` (plugin mẫu `don-mau`) qua. |

## L2: job từ plugin

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| LN-13 | 11, 41 | `ln13_job.rs` | Dòng `job` với một cổng json và một cổng file: có đúng một job tại module nguồn; giá trị json và tệp đi tới module nối sau nó; tệp cho bằng đường dẫn tuyệt đối và bằng đường dẫn tương đối với thư mục plugin đều được chép; tiến trình nhận `ack` đúng `key`; xóa tệp gốc sau `ack` không ảnh hưởng job. |
| LN-14 | 12, 42 | `ln13_job.rs` | Gửi lại cùng `key` khi job chưa kết thúc: không có job thứ hai, vẫn nhận `ack`. Gửi lại `key` đó sau khi job đã kết thúc: có job mới. |
| LN-15 | 13, 41 | `ln15_nack.rs` | Mỗi trường hợp sau nhận `nack` đúng `key` kèm lý do và không tạo job: module không tồn tại; module không phải module nguồn; cổng ra không khai báo; `key` rỗng; `key` 201 ký tự; tệp không tồn tại. |
| LN-16 | 14, 44 | `ln16_done.rs` | Tiến trình nhận `done` đúng `key` khi: job chạy xong; job lỗi rồi bị hủy. Job đi qua `split` thành ba job con: `done` chỉ tới sau khi cả ba xong. Job tạo ở module khác bằng `ahw trigger`: không có `done`. |
| LN-17 | 43, 44, 52 | `ln16_done.rs` | Job kết thúc lúc tiến trình nghe không chạy: lần khởi chạy kế, tiến trình nhận `done` của `key` đó **trước** `ready`. Lần khởi chạy sau nữa: không nhận lại. |
| LN-18 | 12, N2 | `ln18_crash.rs` | Engine bị giết ở ba điểm: sau khi ghi bản ghi chống trùng, sau khi tạo job, sau khi gửi `ack`. Mỗi lần: chạy lại engine, plugin gửi lại cùng `key`; cuối cùng có **đúng một** job cho `key` đó và job chạy tới cuối. |
| LN-19 | 15 | `ln11_cli.rs` | `ahw trigger <wf> <module nguồn> --text x`: lỗi nêu lý do, mã thoát khác 0, không có job. |
| LN-20 | 49 | `ln15_nack.rs` | Hàng đợi của module nguồn đang có 10 000 job: dòng `job` kế tiếp nhận `nack` với lý do "hàng đợi đầy". Còn 9 999: được nhận. |

## L3: job đứng chờ plugin

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| LN-21 | 16, 19 | `ln21_wait.rs` | Job tới module chờ: không lệnh nào chạy; tiến trình nhận `wait` có `key` bằng mã job, mã module, và giá trị các cổng vào; có sự kiện `AwaitingPlugin`. Job thứ hai tới cùng module cũng được nhận `wait` ngay (job đỗ không chiếm chỗ). Job đỗ không có trong danh sách chờ duyệt tay (`Engine::pending`). |
| LN-22 | 17, 45 | `ln21_wait.rs` | `resume` kèm cổng ra: module nối sau nhận đúng giá trị đó; có sự kiện `Resumed`. `resume` kèm `error`: job lỗi tại module chờ và module tạm dừng vì lỗi, lý do là chữ plugin gửi. `resume` có cổng ra không khai báo: job lỗi tại module chờ. Hai `resume` cho cùng `key` gửi liền nhau: job chạy tiếp đúng một lần. |
| LN-23 | 18, 46 | `ln23_exit75.rs` | Module thường của plugin thoát mã 75 và in `{"wait":"k1","reason":"..."}`: job đỗ; module **không** tạm dừng vì lỗi; số lần thử lại không bị tính (module có `retry` 2 chỉ chạy lệnh một lần); tiến trình nhận `wait` với `key` là `k1`. Hai job cùng đỗ dưới `k1`: một `resume` cho `k1` làm cả hai chạy lại module từ đầu với đầu vào cũ. Chạy lại mà lại thoát 75: đỗ lại. Thoát 75 mà stdout không đúng dạng: lỗi thường. Module `process` dựng sẵn thoát 75: lỗi thường. |
| LN-24 | 19, 43, 50 | `ln24_replay.rs` | Hai job đang đỗ; dừng rồi chạy lại engine: cả hai vẫn đỗ, tiến trình mới nhận `wait` của cả hai trước `ready`, và `resume` sau đó vẫn làm job chạy tiếp. Tắt plugin khi có job đỗ rồi bật lại và chạy engine: như trên. |
| LN-25 | 20, 43 | `ln24_replay.rs` | Hủy một job đang đỗ: tiến trình nhận `cancel` đúng `key`. Hủy lúc tiến trình nghe không chạy: lần khởi chạy kế, các dòng `wait` trước `ready` không có job đó. |
| LN-26 | 21 | `ln21_wait.rs` | `resume` cho một `key` không có job nào đang chờ: không job nào đổi trạng thái, nhật ký có một dòng ghi nhận, engine vẫn chạy. |

## L4: giới hạn

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| LN-27 | 23, 26, 47 | `ln27_limit.rs` | `max_in_flight` 1, ba dòng `job`, module sau cần thời gian: một job chạy, hai job nằm trong hàng đợi của module nguồn theo thứ tự tới; job đầu kết thúc thì job thứ hai mới rời hàng đợi. Giá trị 0, -1 và `"x"`: như 1. Đổi 1 thành 2 lúc đang chạy: job kế được lấy mà không phải chạy lại engine. |
| LN-28 | 24 | `ln27_limit.rs` | `max_in_flight` 1. Job đầu đỗ ở module duyệt tay: job thứ hai được chạy. Job đầu đỗ ở module chờ plugin: job thứ hai được chạy. Job đầu làm một module tạm dừng vì lỗi: job thứ hai vẫn nằm chờ. |
| LN-29 | 47 | `ln27_limit.rs` | `max_in_flight` 1, job đầu đi qua `split` thành ba job con đang chạy: job thứ hai vẫn chờ; cả ba con xong thì job thứ hai mới chạy. |
| LN-30 | 25, 27 | `ln30_ceiling.rs` | Trần plugin 2; hai workflow dùng chung một `Context`, mỗi module nguồn có `max_in_flight` 2, bốn dòng `job`: ở mọi thời điểm lấy mẫu, tổng job đang chạy không quá 2; cả bốn cuối cùng đều chạy xong. Chưa đặt gì: trần là 3. Trần đọc từ khóa `ahw.max_in_flight` của plugin và khóa này **không** xuất thành biến môi trường `AHW_SETTING_*`. |
| LN-31 | 48 | `ln30_ceiling.rs` | Trần đang đầy, một module nguồn có ba job chờ: chúng rời hàng đợi đúng thứ tự tới. |

## L5: giao diện và dòng lệnh

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| LN-32 | 28, 35 | `ahw-app/src/palette.rs` | Module nguồn của plugin nằm ở nhóm "Đầu vào" của bảng module; module thường của plugin ở nhóm cũ. Không chuỗi giao diện mới nào chứa chữ "khối". |
| LN-33 | 29, 36 | `ahw-app/src/config_form.rs`, `inspector.rs` | Bảng thuộc tính của module nguồn có ô nhãn "Số job chạy cùng lúc tối đa", kiểu số. Mỗi khóa `config` plugin khai có một ô, kiểu theo giá trị mặc định (chữ, số, bật/tắt). Sửa một ô ghi đúng khóa đó vào cấu hình của module và là một bước hoàn tác. |
| LN-34 | 30 | `ahw-app/src/status.rs`, `state.rs` | Job đang chờ plugin hiện "Đang chờ" kèm lý do plugin gửi, ở thẻ module và ở tab trạng thái. Nó không nằm trong danh sách chờ duyệt và không có nút Duyệt hay Từ chối. `reason` rỗng: hiện tên module. |
| LN-35 | 31 | `ahw-app/src/status.rs` | Module tạm dừng vì tiến trình nghe thoát hiện lý do (có mã thoát) và nút tiếp tục; bấm nút gọi lệnh tiếp tục module. |
| LN-36 | 25, 32 | `ahw-app/src/plugins_page.rs` | Trang của plugin có `[listen]`: có dòng cho biết plugin có tiến trình nghe và tên các workflow nó đang chạy (hoặc "chưa chạy"); có ô "Số job chạy cùng lúc tối đa", mặc định 3, lưu vào `ahw.max_in_flight`. Plugin không có `[listen]`: không có hai thứ đó. |
| LN-37 | 33 | `ahw-core/tests/ln11_cli.rs`, `ahw-app/src/plugins_page.rs` | `ahw plugin install` và hộp cài đặt trong ứng dụng liệt kê lệnh nghe, kèm chữ nói rõ nó chạy suốt lúc workflow chạy. |
| LN-38 | 35 | `ahw-app/src/a11y.rs` | Mọi điều khiển mới của LN-33, LN-35, LN-36 có tên truy cập và tới được bằng bàn phím. |
| LN-39 | 30 | `ahw-core/tests/ln11_cli.rs` | `ahw status` liệt kê job đang chờ plugin kèm module và lý do. |

## Tay (bước 9)

| Mã | Điều | Việc | Thì |
|---|---|---|---|
| LN-M1 | 28 đến 33, 35 | Cài plugin giả có `[listen]`, dựng workflow nguồn → chờ → ghi tệp, chạy; cho plugin tạo job, đỗ, chạy tiếp, tự thoát | Mọi trạng thái hiện đúng ở theme sáng, theme tối và cửa sổ hẹp nhất |
| LN-M2 | N3 | Thoát ứng dụng lúc tiến trình nghe đang chạy; xem Task Manager | Không còn tiến trình nào của plugin |
| LN-M3 | plan mục 6 | Tạo 5000 job rồi đo một lần quét job còn sống | Ghi lại thời gian; quá 50 ms thì làm cách thu hẹp đã nêu ở plan |

## Đối chiếu điều với test

| Điều | Test |
|---|---|
| 1 đến 10 | LN-01 đến LN-08 |
| 11 đến 15 | LN-13 đến LN-19 |
| 16 đến 21 | LN-21 đến LN-26 |
| 23 đến 27 | LN-27 đến LN-30 |
| 28 đến 35 | LN-10, LN-32 đến LN-39, LN-M1 |
| 36, 37 | LN-01, LN-09, LN-33 |
| 38 đến 40 | LN-02, LN-05, LN-08 |
| 41 đến 44 | LN-13 đến LN-17, LN-24, LN-25 |
| 45, 46 | LN-22, LN-23 |
| 47 đến 51 | LN-27, LN-29, LN-31, LN-20, LN-24, LN-11 |
| 52, N1 đến N5 | LN-17, LN-08, LN-18, LN-07, LN-12, LN-05 |

## Không có test

- **Điều 22** (job chờ plugin không tự hết hạn): không có cơ chế hết hạn nào để đo.
- **Điều 48, nửa đầu** (thứ tự giữa các module nguồn khác nhau không được bảo đảm): không có gì để khẳng định.
- **Câu chữ chính xác** trên giao diện: bảng này khóa nội dung phải có (ví dụ "Đang chờ" kèm lý do), không khóa cả câu. Nhãn "Số job chạy cùng lúc tối đa" là ngoại lệ, khóa nguyên văn.
