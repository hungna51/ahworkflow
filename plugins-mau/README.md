# Plugin mẫu

Thư mục này giữ các plugin mẫu của G5b. Không nằm trong `examples/` vì mọi thư mục con của `examples/` là một workflow (test `v11_catalog` và `t15_examples` đếm chúng).

| Thư mục | Minh họa |
|---|---|
| `don-mau/` | Một khối (`don_mau`), một công cụ (`don_mau_tra_cuu`), hai mục cài đặt (`so_dong`, `che_do`), một tab trả bảng; dữ liệu đơn giả, không gọi mạng. Cần Python 3 (`python`) trên PATH |
| `nghe-mau/` | Tiến trình nghe (`[listen]`), một module nguồn (`nghe_mau_tep_moi`), một module chờ (`nghe_mau_cho_duyet`), một cài đặt thư mục (`thu_muc`); theo dõi tệp mới và tệp duyệt trên đĩa, không gọi mạng. Cần Python 3 (`python`) trên PATH |

Cài: `ahw plugin install plugins-mau/don-mau`, hoặc ở trang Plugin của Cài đặt. Test: `crates/ahw-core/tests/pl27_sample.rs`.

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
