# Plugin mẫu

Thư mục này giữ các plugin mẫu của G5b. Không nằm trong `examples/` vì mọi thư mục con của `examples/` là một workflow (test `v11_catalog` và `t15_examples` đếm chúng).

| Thư mục | Minh họa |
|---|---|
| `don-mau/` | Một khối (`don_mau`), một công cụ (`don_mau_tra_cuu`), hai mục cài đặt (`so_dong`, `che_do`), một tab trả bảng; dữ liệu đơn giả, không gọi mạng. Cần Python 3 (`python`) trên PATH |
| `nghe-mau/` | Tiến trình nghe (`[listen]`), một module nguồn (`nghe_mau_tep_moi`), một module chờ (`nghe_mau_cho_duyet`), một cài đặt thư mục (`thu_muc`); theo dõi tệp mới và tệp duyệt trên đĩa, không gọi mạng. Cần Python 3 (`python`) trên PATH |
| `tab-mau/` | Một tab dùng đủ phần mới của G8: nút có ô nhập, bảng bấm được dòng, màn hình nhiều phần có luồng tin nhắn, ảnh và tệp kèm; dữ liệu giả, không gọi mạng. Cần Node.js (`node`) trên PATH |

Cài: `ahw plugin install plugins-mau/don-mau` (hoặc `plugins-mau/nghe-mau`, `plugins-mau/tab-mau`), hoặc ở trang Plugin của Cài đặt. Test: `crates/ahw-core/tests/pl27_sample.rs`, `crates/ahw-core/tests/ln40_sample.rs`, `crates/ahw-core/tests/tb42_sample.rs`.

## Tiến trình nghe (G7)

Plugin có mục `[listen]` trong `plugin.toml` được chạy một tiến trình suốt lúc một workflow dùng module của nó đang chạy. Nhờ đó plugin tự tạo job khi có việc mới ở bên ngoài, giữ job đứng chờ, và giới hạn số job chạy cùng lúc. Spec: `docs/specs/G7-tien-trinh-nghe-cua-plugin/spec.md`. Plugin mẫu là `plugins-mau/nghe-mau/` (test `crates/ahw-core/tests/ln40_sample.rs`); plugin giả dùng trong test là `ahw-test-plugin listen <kịch bản>` (`crates/ahw-core/src/bin/ahw-test-plugin.rs`).

### Khai báo

```toml
[listen]
command = ["python", "nghe.py"]

[[block]]
kind = "don_moi"
source = true                      # module nguồn: tiến trình nghe tạo job tại đây
outputs = [{ name = "don", type = "json" }]
config = { nguon = "", so = 5, bat = true }

[[block]]
kind = "cho_tra_loi"
wait = true                        # module chờ: job đứng tới khi có resume
inputs = [{ name = "in", type = "json" }]
outputs = [{ name = "out", type = "json" }]
```

- Module nguồn không có cổng vào và không có `command`. Module chờ không có `command`. Một module không vừa `source` vừa `wait`. Có `source` hoặc `wait` thì phải có `[listen]`.
- `config` là bảng khóa → giá trị mặc định (chữ, số, bật/tắt), dùng được cho **mọi** module của plugin. Mỗi khóa thành một ô trong bảng thuộc tính. Không dùng được các tên `command`, `timeout_s`, `env`, `retry`, `concurrency`, `max_in_flight`.
- Lệnh của module thường nhận cấu hình đó trong stdin, ở khóa `config` cạnh `job` và `inputs`. Module nguồn và module chờ nhận qua dòng `blocks`.

### Tiến trình

- Thư mục làm việc là thư mục plugin. Cài đặt của plugin tới qua biến môi trường `AHW_SETTING_<KHÓA>`, như với module.
- Đọc stdin và ghi stdout theo **dòng JSON**, mỗi dòng một đối tượng, UTF-8. Ghi xong mỗi dòng phải đẩy bộ đệm ra (flush).
- stderr vào `runs/listen/<plugin>.log` của workflow, giữ khoảng 1 MB cuối; giá trị của cài đặt kiểu `secret` hiện thành `***`.
- Khi stdin đóng thì thoát. Sau 5 giây chưa thoát, engine buộc dừng cả cây tiến trình.
- Tự thoát lúc engine đang chạy (bất kể mã thoát) thì mọi module của plugin tạm dừng vì lỗi; engine không tự khởi chạy lại.
- Dòng không phải đối tượng JSON, có loại lạ, hoặc dài quá 1 MB bị bỏ qua và ghi vào nhật ký.

### Chín loại dòng

| Chiều | Dòng | Nghĩa |
|---|---|---|
| engine → plugin | `{"blocks":[{"id","kind","config"}]}` | Các module của plugin trong workflow. Gửi lúc khởi chạy và mỗi lần một module được thêm, xóa hoặc đổi cấu hình |
| plugin → engine | `{"job":{"block","key","outputs"}}` | Tạo một job tại module nguồn |
| engine → plugin | `{"ack":"<key>"}` | Job đã lưu, hoặc đã có sẵn |
| engine → plugin | `{"nack":{"key","reason"}}` | Không tạo được job |
| engine → plugin | `{"done":"<key>"}` | Job tạo từ `key` đã kết thúc |
| engine → plugin | `{"wait":{"key","block","job","inputs"}}` | Một job vừa đứng chờ |
| plugin → engine | `{"resume":{"key","outputs"}}` hoặc `{"resume":{"key","error"}}` | Cho job chạy tiếp, hoặc cho nó lỗi |
| engine → plugin | `{"cancel":"<key>"}` | Job đang chờ bị hủy |
| engine → plugin | `{"ready":true}` | Hết phần gửi lại lúc khởi chạy |

Mỗi lần khởi chạy, engine gửi theo thứ tự: `blocks`; `done` cho mọi job đã kết thúc mà chưa báo được; `wait` cho mọi job đang chờ; rồi `ready`. Các dòng `wait` trước `ready` là **toàn bộ** job đang chờ: plugin bỏ mọi job chờ nó còn nhớ mà không có trong đó.

### Tạo job

- `key` là chuỗi 1 đến 200 ký tự do plugin đặt (ví dụ mã đơn). Gửi lại cùng `key` khi job chưa kết thúc thì không có job thứ hai, vẫn nhận `ack`: sau sự cố cứ gửi lại.
- `key` của job đã kết thúc dùng lại được và tạo job mới. Vì vậy đừng gửi lại một `key` sau khi đã nhận `done` của nó, trừ khi muốn chạy lại.
- `outputs` là giá trị cho các cổng ra của module nguồn. Cổng kiểu `file` nhận đường dẫn tuyệt đối hoặc tương đối với thư mục plugin; engine chép tệp vào job trước khi trả `ack`, sau đó plugin xóa được.
- `done` được gửi **ít nhất một lần**: plugin phải chịu được việc nhận hai lần.
- Hàng đợi của một module nguồn chứa tối đa 10 000 job; quá số đó nhận `nack` với lý do "hàng đợi đầy".
- `ahw trigger` vào module nguồn bị từ chối: chỉ tiến trình nghe tạo job ở đó.

### Giữ job đứng chờ

- **Module chờ:** job tới thì không lệnh nào chạy. Plugin nhận `wait` với `key` là mã job. Gửi `resume` kèm `outputs` thì các giá trị đó thành đầu ra của module và job đi tiếp; kèm `error`, hoặc có cổng ra không khai báo, thì job lỗi tại module đó.
- **Module thường xin đứng chờ:** lệnh thoát với **mã 75** và in `{"wait": "<khóa>", "reason": "<lý do>"}` ra stdout. Job đỗ dưới khóa đó, không tính là lỗi, không tính vào số lần thử lại. Nhiều job đỗ chung một khóa được (ví dụ "cần đăng nhập lại"); một `resume` cho khóa đó làm mọi job dưới nó chạy lại module từ đầu với đầu vào cũ. Mã 75 chỉ có nghĩa với plugin có `[listen]`.
- Job đứng chờ không chiếm chỗ chạy của module, không tự hết hạn, và còn nguyên sau khi dừng rồi chạy lại engine.
- `reason` là chữ người dùng thấy cạnh "Đang chờ:". Để trống thì ứng dụng hiện tên module.

### Giới hạn

- Module nguồn có khóa cấu hình `max_in_flight` (mặc định 1): job chờ trong hàng đợi của module nguồn tới khi số job đang chạy xuất phát từ nó nhỏ hơn giới hạn.
- Mỗi plugin có một trần chung qua mọi workflow đang chạy trong ứng dụng, mặc định 3, chỉnh ở trang cài đặt của plugin.
- Job đang chờ duyệt hoặc chờ plugin không tính; job nằm ở module tạm dừng vì lỗi vẫn tính; job gốc cùng các job con của `split` tính là một.

### Xem khi chạy

- `ahw status <workflow>`: các job đang chờ plugin, kèm module và lý do.
- `runs/listen/<plugin>.log`: stderr của tiến trình nghe và các dòng engine ghi về nó (dòng bị bỏ qua, `job` bị từ chối, `resume` không có job nào chờ).

## Tab: ô nhập, bấm dòng, thread, sections (G8)

Lệnh của một tab in ra stdout **một màn hình** dạng JSON. Ba kiểu cũ (`table`, `list`, `text`) và nút không có ô nhập chạy như trước. Phần dưới đây là những gì G8 thêm. Mẫu chạy được: `tab-mau/tab_mau.mjs`. Spec: `docs/specs/G8-tab-plugin-nhap-va-hien-thi/spec.md`.

### Lệnh nhận gì

- **Cài đặt của plugin** tới lệnh tab và lệnh của nút qua biến môi trường `AHW_SETTING_<KHÓA>`, như module của plugin. Giá trị đọc lại trước mỗi lần chạy. Giá trị bí mật mà lệnh in ra sẽ hiện thành `***`.
- **stdin** luôn là một đối tượng JSON, một trong ba dạng:

| stdin | Khi nào |
|---|---|
| `{}` | Lệnh của tab; nút không có ô nhập |
| `{"inputs": {"<tên ô>": "<chữ>"}}` | Nút có ô nhập. Mọi giá trị là chuỗi; ô để trống là chuỗi rỗng |
| `{"row": "<id>"}` | Người dùng bấm một dòng của bảng |

Chữ người dùng nhập chỉ đi qua stdin, không bao giờ được ghép vào dòng lệnh.

### Nút có ô nhập

```json
{ "label": "Gửi", "command": ["node", "tab_mau.mjs", "gui", "A-1001"], "timeout_s": 60,
  "inputs": [
    { "name": "noi_dung", "label": "Nội dung", "kind": "multiline", "required": true },
    { "name": "tag", "label": "Tag", "kind": "choice",
      "choices": [ { "value": "u1", "label": "Nguyễn Văn A" }, "u2" ] },
    { "name": "tu_ngay", "label": "Từ ngày", "kind": "date", "default": "2026-12-16" },
    { "name": "tep", "label": "Tệp kèm", "kind": "file" } ] }
```

| `kind` | Ô hiện ra | Giá trị gửi đi |
|---|---|---|
| `text` | Một dòng chữ | Chữ đã nhập |
| `multiline` | Nhiều dòng chữ | Chữ đã nhập, giữ xuống dòng |
| `choice` | Ô chọn một trong `choices` | `value` của mục đã chọn. Một mục là chuỗi trần thì giá trị và chữ hiện là một |
| `date` | Ô chọn ngày | `YYYY-MM-DD` |
| `file` | Nút chọn tệp trên máy | Đường dẫn đầy đủ của tệp |

- Các ô hiện sẵn cạnh nút, không có hộp thoại. Enter trong ô `text` và ô `date` bấm nút đó.
- `required`: ô trống thì lệnh không chạy, ô được báo lỗi tại chỗ. `default`: giá trị hiện sẵn.
- Tối đa 20 ô mỗi nút; tên ô không trùng nhau trong một nút; chữ dài hơn 100 000 ký tự bị cắt.
- `timeout_s`: thời hạn của lệnh, từ 1 đến 600 giây. Không khai là 30 giây.
- Khi lệnh đang chạy, màn hình vẫn hiện và mọi nút bị khóa. Lệnh chạy được thì màn hình nó in ra **thay** màn hình cũ. Lệnh lỗi thì màn hình cũ và chữ đã nhập ở nguyên chỗ, kèm một dòng báo lý do.

### Dòng bấm được

```json
{ "view": "table", "columns": ["Mã đơn", "Trạng thái"],
  "rows": [ { "id": "A-1001", "cells": ["A-1001", "Mới"] }, ["A-1002", "Xong"] ],
  "row_action": { "command": ["node", "tab_mau.mjs", "chi-tiet"] } }
```

Một dòng là mảng ô như cũ, hoặc `{"id", "cells"}`. Bảng có `row_action` thì dòng có `id` bấm được (chuột hoặc bàn phím); lệnh nhận `{"row": "<id>"}`, thời hạn 30 giây, và in ra màn hình mới. Dòng không có `id` không bấm được.

### Kiểu `thread`

```json
{ "view": "thread", "messages": [
  { "author": "Nguyễn Văn A", "time": "2026-12-15 09:30", "text": "đã nhận",
    "images": ["C:/du-lieu/anh/1.png"],
    "files": [ { "name": "bv.dxf", "path": "C:/du-lieu/tep/bv.dxf" }, { "name": "chỉ có tên" } ] } ] }
```

- Mọi trường của một tin đều có thể vắng. `text` là chữ thuần: thẻ HTML trong đó hiện nguyên văn. `time` là chữ plugin đã định dạng.
- `images`: đường dẫn **đầy đủ** tới tệp trên máy, loại `png`, `jpg`, `jpeg`, `gif`, `webp`, mỗi tệp không quá 10 MB. Ứng dụng không tải ảnh từ mạng: plugin tự tải rồi đưa đường dẫn. Tổng ảnh của một màn hình quá 30 MB thì các ảnh sau hiện tên tệp thay cho hình.
- `files`: tệp có `path` (đường dẫn đầy đủ) thì bấm được, mở thành tab trong khung Files; tệp không có `path` chỉ hiện tên.
- Tối đa 500 tin và 1 MB chữ mỗi `thread`; quá thì cắt và báo.

### Kiểu `sections`

```json
{ "view": "sections",
  "sections": [
    { "title": "Thông tin", "view": "text", "text": "..." },
    { "title": "Trao đổi", "view": "thread", "messages": [], "actions": [ { "label": "Gửi", "command": ["..."] } ] } ],
  "actions": [ { "label": "Quay lại", "command": ["..."] } ] }
```

Tối đa 12 phần, xếp từ trên xuống. Mỗi phần có `title` (tùy chọn), một thân kiểu `table`, `list`, `text` hoặc `thread`, và `actions` riêng. `sections` không lồng trong `sections`. `actions` của màn hình nằm sau phần cuối.

### Khi JSON sai

Kiểu ô lạ, `choice` không có `choices`, `timeout_s` ngoài khoảng, ảnh không phải tệp hợp lệ trên máy, `path` của tệp kèm không phải đường dẫn đầy đủ, `sections` lồng nhau hoặc quá 12 phần: cả màn hình bị từ chối, lý do nêu đúng chỗ sai (ví dụ `messages[1].images[0]`).
