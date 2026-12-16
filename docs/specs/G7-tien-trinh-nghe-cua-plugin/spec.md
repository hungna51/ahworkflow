# G7: Tiến trình nghe của plugin (bước 1 và 2)

Trạng thái: **bước 9 (Converge) xong ngày 2026-12-16; kết quả và nợ ở `converge.md`.** Bộ test khóa ngày 2026-12-15. Plan ở `plan.md`, kết quả soát ở `checklist.md`, việc ở `tasks.md`, test ở `tests.md`. Các điều 36 đến 52 thêm từ bước soát.

Nguồn: PO yêu cầu trong chat ngày 15/12/2026 khi làm plugin Teams: đơn mới trên Teams tự chạy workflow; workflow dừng chờ người check trả lời rồi chạy tiếp; job tự chạy tiếp sau khi đăng nhập lại; giới hạn số job chạy cùng lúc. Spec của plugin ở repo `hungna51/ahw-plugin-teams`, tệp `specs/plugin-teams.md`, các mục KH4, KH5, KH8.

Trong tài liệu này "module" là thứ đặt trên canvas (trong code là `block`), theo G6a.

## Mục tiêu

Một plugin làm được ba việc mà hôm nay chỉ phần dựng sẵn làm được:

- **tự tạo job** khi có việc mới ở bên ngoài (như `folder_watch` làm với thư mục);
- **giữ job đứng chờ** tới khi một việc bên ngoài xảy ra (như module duyệt tay làm với người dùng);
- **giới hạn số job chạy cùng lúc** xuất phát từ nó.

Lõi vẫn không biết gì về Teams hay đơn hàng: nó chỉ chạy một tiến trình của plugin và trao đổi các dòng JSON.

Spec này **đảo một quyết định cũ**: G5 `spec.md` mục 11 và câu Q5 ghi "Không làm hook chạy ngầm". Lý do đảo: không có tiến trình chạy lâu thì plugin không biết khi nào có việc mới.

## Hiện trạng (đọc từ code, `staging` 3ba71b5)

- **Tạo job:** chỉ có `manual_input`, `folder_watch` và lệnh `ahw trigger`. `folder_watch` được viết cứng theo tên ở `engine.rs:323`; lỗi của nó làm dừng cả engine; nó quên mọi thứ khi khởi động lại.
- **Tiến trình con:** mọi lệnh của plugin (module, công cụ, tab) chạy qua `plugin::run_child`: ghi stdin một lần, chờ tiến trình thoát rồi mới đọc stdout, có thời hạn. Chưa có chỗ nào đọc từng dòng của một tiến trình đang sống.
- **Job đứng chờ:** chỉ module `approval` làm được (`engine.rs:613`, `park`): job nằm ở `state/waiting/<module>/<job>.json`, không chiếm chỗ chạy, còn nguyên sau khi khởi động lại.
- **Giới hạn:** mỗi module đọc `concurrency` trong cấu hình của chính nó (`engine.rs:399`, mặc định 1). Không có giới hạn theo workflow hay theo plugin. Khóa `concurrency` không hiện trong bảng thuộc tính.
- **Engine chỉ chạy khi người dùng bấm Chạy.** Mở ứng dụng không tự chạy workflow nào.
- **Khai báo của plugin:** `[[block]]` có `kind`, `command`, `inputs`, `outputs`, `timeout_s`, `env` (`plugin.rs`, `BlockDecl`).

## Phạm vi

### A. Tiến trình nghe

1. `plugin.toml` có thêm mục `[listen]` với một khóa `command` (mảng chuỗi, cùng luật tìm chương trình như lệnh của module).
2. Khi engine của một workflow chạy, với mỗi plugin đang bật **có `[listen]` và có ít nhất một module của nó trong workflow đó**, engine khởi chạy **đúng một** tiến trình nghe. Workflow không dùng module nào của plugin thì không khởi chạy.
3. Tiến trình nghe nhận cài đặt của plugin qua biến môi trường `AHW_SETTING_*` như module. Thư mục làm việc là thư mục của plugin.
4. Hai bên trao đổi bằng **dòng JSON** (mỗi dòng một đối tượng, UTF-8): engine ghi vào stdin, tiến trình ghi ra stdout. Bảng các dòng ở mục "Giao thức".
5. stderr của tiến trình ghi vào một tệp nhật ký của workflow, có giới hạn kích thước. Bí mật của plugin hiện thành `***` trong nhật ký, như với module.
6. Một dòng không phải JSON hợp lệ, hoặc có loại không biết, hoặc dài quá 1 MB: engine bỏ qua và ghi một dòng vào nhật ký. Engine không dừng vì dòng hỏng.
7. Ngay sau khi khởi chạy, và mỗi lần một module của plugin trong workflow được thêm, xóa hoặc đổi cấu hình, engine gửi dòng `blocks` liệt kê các module của plugin: mã, loại, cấu hình.
8. Tiến trình nghe dừng khi: engine dừng, plugin bị tắt hoặc gỡ, ứng dụng thoát. Engine đóng stdin, chờ tối đa 5 giây, rồi buộc dừng cả cây tiến trình. Không để sót tiến trình nào.
9. **Tiến trình nghe tự thoát trong lúc engine đang chạy** (bất kể mã thoát): mọi module của plugin đó trong workflow chuyển sang tạm dừng vì lỗi, lý do nêu mã thoát và các dòng stderr cuối. Module khác và engine vẫn chạy. Người dùng bấm tiếp tục một module trong số đó thì engine khởi chạy lại tiến trình nghe.

### B. Module nguồn

10. `[[block]]` có thêm `source = true`. Module nguồn không có cổng vào.
11. Tiến trình nghe gửi dòng `job` nêu mã module nguồn, một `key`, và giá trị cho các cổng ra (JSON, hoặc đường dẫn tệp với cổng kiểu file). Engine tạo một job tại module đó, lưu xong thì gửi lại `ack` kèm `key`.
12. Dòng `job` có `key` trùng với một job **chưa kết thúc** đã tạo tại cùng module: không tạo job mới, vẫn gửi `ack`. Nhờ vậy plugin gửi lại sau sự cố không sinh job trùng.
13. Dòng `job` trỏ tới module không tồn tại, không phải module nguồn, hoặc có cổng không khai báo: không tạo job, gửi `nack` kèm `key` và lý do.
14. Khi một job tạo từ dòng `job` kết thúc (xong, lỗi không thử lại nữa, hoặc bị hủy; tính cả các job con do `split` sinh ra), engine gửi `done` kèm `key`.
15. `ahw trigger` vào một module nguồn bị từ chối kèm lý do. Job từ workflow khác đi vào module nguồn thuộc spec "module gọi workflow khác".

### C. Job đứng chờ plugin

16. `[[block]]` có thêm `wait = true` (module chờ). Khi job tới module chờ, engine không chạy lệnh nào: nó cho job đứng chờ và gửi dòng `wait` kèm mã job, mã module, giá trị các cổng vào.
17. Tiến trình nghe gửi `resume` kèm `key` và giá trị các cổng ra: job chạy tiếp từ module chờ với các giá trị đó. `resume` kèm `error` thay cho cổng ra: job lỗi tại module đó như một module chạy hỏng.
18. **Module thường của plugin cũng xin đứng chờ được:** lệnh của nó thoát với mã 75 và in `{"wait": "<khóa>", "reason": "<lý do>"}`. Engine cho job đứng chờ dưới khóa đó, không tính là lỗi, không tính vào số lần thử lại, và gửi dòng `wait`. Khi có `resume` cho khóa đó, **mọi** job đang chờ dưới khóa ấy chạy lại module từ đầu với đầu vào cũ.
19. Job đứng chờ plugin giống job chờ duyệt: không chiếm chỗ chạy của module, lưu trên đĩa, còn nguyên sau khi dừng và chạy lại engine. Khi tiến trình nghe khởi chạy (lại), engine gửi lại `wait` cho mọi job đang chờ plugin đó.
20. Hủy một job đang chờ: engine gửi `cancel` kèm `key`.
21. `resume` cho một `key` không có job nào đang chờ: bỏ qua, ghi nhật ký.
22. Job chờ plugin không tự hết hạn.

### D. Giới hạn số job chạy cùng lúc

23. Module nguồn có khóa cấu hình `max_in_flight`, mặc định 1. Job tạo tại module nguồn nằm trong hàng đợi của module đó, và chỉ rời đi khi số **job đang chạy** xuất phát từ module đó nhỏ hơn giới hạn.
24. **Job đang chạy** là job đã rời module nguồn, chưa kết thúc, và không đang đứng chờ (chờ duyệt hoặc chờ plugin). Job tạm dừng vì lỗi vẫn tính là đang chạy.
25. Mỗi plugin có `[listen]` có thêm một **trần chung**: tổng số job đang chạy xuất phát từ mọi module nguồn của plugin đó, qua mọi workflow đang chạy trong ứng dụng. Mặc định 3. Chỉnh ở trang cài đặt của plugin; ứng dụng tự thêm ô này, plugin không phải khai.
26. Job vượt giới hạn ở điều 23 hoặc 25 chờ trong hàng đợi theo thứ tự tới, không bị bỏ.
27. Trần chung chỉ tính trong một tiến trình ứng dụng. Engine chạy bằng `ahw` ở tiến trình khác đếm riêng.

### E. Giao diện và dòng lệnh

28. Trong bảng module, module nguồn của plugin nằm ở nhóm "Đầu vào".
29. Bảng thuộc tính của module nguồn có ô "Số job chạy cùng lúc tối đa".
30. Job đang chờ plugin hiện trạng thái "Đang chờ" kèm lý do plugin gửi (từ `reason`, hoặc tên module chờ), ở những nơi job chờ duyệt đang hiện.
31. Module tạm dừng vì tiến trình nghe thoát hiện lý do và nút tiếp tục như mọi module tạm dừng vì lỗi.
32. Trang của plugin có dòng cho biết plugin có tiến trình nghe, và nó đang chạy ở workflow nào.
33. Khi cài plugin có `[listen]`, danh sách lệnh sẽ chạy (đã có từ G5) ghi rõ lệnh nghe là lệnh **chạy suốt lúc workflow chạy**.
34. `ahw-test-plugin` có thêm chế độ nghe điều khiển được bằng kịch bản, để test các điều trên mà không cần plugin thật.
35. Chữ mới trên giao diện dùng "module", không dùng "khối". Điều khiển mới dùng được bằng bàn phím, có tên truy cập; hai theme; cửa sổ hẹp nhất.

### F. Bổ sung từ checklist (2026-12-15)

36. `[[block]]` có thêm `config`: bảng khóa → giá trị mặc định (chữ, số, hoặc bật/tắt). Mỗi khóa thành một ô trong bảng thuộc tính của module. Áp cho **mọi** module của plugin (PO chốt 15/12/2026). Khóa trùng tên dành riêng (`command`, `timeout_s`, `env`, `retry`, `concurrency`, `max_in_flight`) làm plugin không nạp được, kèm lý do.
37. Lệnh của module thường nhận cấu hình đó trong stdin, ở khóa `config` cạnh `job` và `inputs`. Module nguồn và module chờ nhận qua dòng `blocks`. Chỉ gửi các khóa plugin đã khai. Plugin không khai `config` thì stdin của module y như trước, không có khóa `config`.
38. Làm rõ điều 2: module đầu tiên của plugin được thêm lúc engine đang chạy thì tiến trình nghe khởi chạy; module cuối cùng bị xóa thì nó dừng.
39. Làm rõ điều 5: nhật ký là `runs/listen/<plugin>.log` trong thư mục workflow, giữ 1 MB cuối.
40. Làm rõ điều 9: khởi chạy lại thành công, hoặc engine chạy lần kế tiếp, thì mọi module đang tạm dừng **vì tiến trình nghe thoát** tự trở lại chạy. Không khởi chạy được (không thấy chương trình) được coi như tự thoát.
41. Làm rõ điều 11: `key` là chuỗi 1 đến 200 ký tự. Đường dẫn tệp là tuyệt đối hoặc tương đối với thư mục plugin; engine chép tệp vào job trước khi gửi `ack`, sau đó plugin xóa được.
42. Làm rõ điều 12: `key` của một job **đã kết thúc** dùng lại được và tạo job mới.
43. Mỗi lần tiến trình nghe khởi chạy, engine gửi theo thứ tự: `blocks`; `done` cho mọi `key` đã kết thúc mà chưa báo được; `wait` cho mọi job đang chờ plugin; rồi `{"ready":true}`. Các dòng `wait` trước `ready` là **toàn bộ** job đang chờ: plugin bỏ mọi job chờ nó còn nhớ mà không có trong đó. Nhờ vậy job bị hủy lúc tiến trình không chạy không bị treo bên plugin.
44. Làm rõ điều 14: `done` chỉ gửi cho job tạo từ dòng `job`. `done` được gửi ít nhất một lần; plugin phải chịu được việc nhận hai lần.
45. Làm rõ điều 17: `resume` có cổng ra không khai báo thì job lỗi tại module chờ.
46. Làm rõ điều 18: mã thoát 75 chỉ có nghĩa với module của plugin có `[listen]` và stdout đúng dạng; mọi trường hợp khác là lỗi thường. Module chạy lại mà lại thoát 75 thì job đỗ lại; không giới hạn số lần.
47. Làm rõ điều 23 và 25: `max_in_flight` và trần là số nguyên từ 1; giá trị khác được coi là 1. Đổi giá trị có hiệu lực từ lần lấy job kế tiếp. Một job cùng các job con của nó tính là một.
48. Khi trần chung đã đầy, thứ tự giữa các module nguồn khác nhau của cùng plugin không được bảo đảm; trong một module thì vẫn theo thứ tự tới.
49. Hàng đợi của một module nguồn chứa tối đa 10 000 job chờ. Quá số đó, dòng `job` nhận `nack` với lý do "hàng đợi đầy".
50. Tắt plugin khi đang có job chờ nó: job vẫn chờ. Bật lại và engine chạy thì `wait` được gửi lại (điều 43).
51. `ahw run` khởi chạy tiến trình nghe như ứng dụng. `ahw step` thì không; job tới module chờ vẫn đỗ.
52. Thêm vào N2: không mất `done` khi tiến trình nghe không chạy lúc job kết thúc.

## Giao thức

| Chiều | Dòng | Nghĩa |
|---|---|---|
| engine → plugin | `{"blocks":[{"id","kind","config"}]}` | Các module của plugin trong workflow (điều 7) |
| plugin → engine | `{"job":{"block","key","outputs"}}` | Tạo một job tại module nguồn (điều 11) |
| engine → plugin | `{"ack":"<key>"}` | Job đã lưu, hoặc đã có sẵn (điều 11, 12) |
| engine → plugin | `{"nack":{"key","reason"}}` | Không tạo được job (điều 13) |
| engine → plugin | `{"done":"<key>"}` | Job tạo từ `key` đã kết thúc (điều 14) |
| engine → plugin | `{"wait":{"key","block","job","inputs"}}` | Một job vừa đứng chờ (điều 16, 18, 19) |
| plugin → engine | `{"resume":{"key","outputs"}}` hoặc `{"resume":{"key","error"}}` | Cho job chạy tiếp (điều 17, 18) |
| engine → plugin | `{"cancel":"<key>"}` | Job đang chờ bị hủy (điều 20) |
| engine → plugin | `{"ready":true}` | Hết phần gửi lại lúc khởi chạy (điều 43) |

Với module chờ, `key` là mã job. Với module thường xin đứng chờ, `key` là khóa plugin đưa ra và có thể chung cho nhiều job.

## Ngoài phạm vi

- Một module gọi workflow khác (spec riêng).
- Kiểu hiển thị mới cho tab của plugin, ô nhập trên nút tab (spec riêng).
- Tự chạy workflow khi mở ứng dụng. Tiến trình nghe chỉ sống khi workflow đang chạy.
- Tự khởi chạy lại tiến trình nghe sau khi nó thoát.
- Nhiều tiến trình nghe cho một plugin; tiến trình nghe dùng chung giữa các workflow.
- Hộp cát cho plugin, WebAssembly.
- Đổi `folder_watch` sang cơ chế mới. Nó giữ nguyên.
- Module chờ có thời hạn.

## Yêu cầu không chức năng

- N1. Một tiến trình nghe hỏng không làm dừng engine và không làm mất job nào.
- N2. Không tạo job trùng và không mất job khi engine hoặc tiến trình nghe dừng giữa chừng, ở bất kỳ điểm nào giữa `job` và `ack`.
- N3. Sau khi ứng dụng thoát không còn tiến trình nào của plugin.
- N4. Plugin không có `[listen]` chạy y như trước; mọi test đã khóa vẫn qua.
- N5. Bí mật của plugin không xuất hiện trong nhật ký của tiến trình nghe.

## Đã chốt với PO (2026-12-15)

PO duyệt cả sáu đề xuất của AI; danh sách câu hỏi mở đã hết.

1. Một tiến trình nghe cho mỗi plugin mỗi workflow (điều 2).
2. Tiến trình nghe thoát thì không tự khởi chạy lại; người dùng bấm tiếp tục (điều 9).
3. Trần chung mặc định 3, chỉnh ở trang cài đặt plugin (điều 25).
4. Job chờ duyệt và chờ plugin không tính vào giới hạn; job tạm dừng vì lỗi có tính (điều 24).
5. Mã thoát 75 để xin đứng chờ (điều 18).
6. Tên thư mục giai đoạn là G7.
