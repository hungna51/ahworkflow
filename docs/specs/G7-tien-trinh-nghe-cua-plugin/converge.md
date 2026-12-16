# G7: So code với spec (bước 9)

Ngày 16/12/2026, nhánh `docs/g7-l6-tai-lieu` (trên `staging` sau khi gộp L1 đến L5: PR 411, 413, 417, 421, 425, 427). App thật: bản debug, hồ sơ thử `D:\dev\ahw-g7` (plugin giả `nghe-gia` có `[listen]`, workflow `don-hang`: nguồn → chờ, nguồn → ghi tệp). Ảnh trong `shots/`.

## Các điều của spec

| Điều | Kết quả | Căn cứ |
|---|---|---|
| 1 đến 10 (tiến trình nghe, module nguồn khai báo) | Đạt | Test LN-01 đến LN-08. App thật: bấm Chạy, tiến trình nghe nhận `blocks` rồi `ready` (`received.jsonl` của plugin giả) |
| 11 đến 15 (job từ plugin) | Đạt | Test LN-13 đến LN-20. App thật: plugin gửi hai dòng `job`, nhận hai `ack`, hai job chạy, tệp `mau.txt` được ghi ra thư mục đích |
| 16, 19 (job tới module chờ thì đỗ) | Đạt | Test LN-21, LN-24. App thật: hai job đỗ ở module chờ, plugin nhận hai `wait`; tắt và mở lại app, hai job vẫn đỗ |
| 17, 18, 20, 21 (`resume`, mã thoát 75, `cancel`) | Đạt, **chưa kiểm trên app** | Test LN-22, LN-23, LN-25, LN-26. Kịch bản của plugin giả là cố định, không gửi được `resume` với mã job chỉ biết lúc chạy; test làm việc này bằng cách tắt bật plugin |
| 22 (không tự hết hạn) | Không có test | Không có cơ chế hết hạn nào để đo |
| 23 đến 27 (giới hạn) | Đạt, **chưa kiểm trên app** | Test LN-27 đến LN-31; chạy lặp 20 lượt không đỏ. App thật chỉ chạy hai job với `max_in_flight` 2, không tạo được tình huống chờ vì giới hạn |
| 28 (module nguồn ở nhóm "Đầu vào") | Đạt | Test LN-32. `g7-dark-1300-dang-cho.jpg`: thẻ "Đơn mới" mang nhãn ĐẦU VÀO. Bảng module (ngăn Thêm module) chỉ có test |
| 29, 36 (ô "Số job chạy cùng lúc tối đa", ô cho khóa `config`) | Đạt | Test LN-33. `g7-dark-1300-bang-thuoc-tinh.jpg`: ô bật/tắt `bat`, ô "Số job chạy cùng lúc tối đa" giá trị 2, ô `nguon` |
| 30 ("Đang chờ" kèm lý do) | Đạt | Test LN-34, LN-39. `g7-dark-1300-dang-cho.jpg`: nhãn "Đang chờ: Chờ check trả lời (+1)" trên thẻ. `g7-dark-1300-tab-trang-thai.jpg`: mục "Job đang chờ plugin" có hai job, không có nút Duyệt hay Từ chối. `ahw status` in hai dòng `waiting` |
| 31 (module dừng vì tiến trình nghe thoát) | Đạt một phần | Test LN-08, LN-35. `g7-light-1300-tien-trinh-nghe-thoat.jpg`: hai module của plugin viền đỏ, công tắc tắt; module "Ghi tệp" không đổi. Trên đĩa: lý do có "mã thoát 3" và dòng stderr cuối. **Chưa xem lý do và nút tiếp tục trên app** (cần chọn module bằng chuột thật, xem mục Nợ) |
| 32 (trang plugin: dòng tiến trình nghe) | Đạt | Test LN-36. `g7-dark-1300-trang-plugin.jpg`: "Plugin này có tiến trình nghe. Đang chạy ở workflow: don-hang", ô trần giá trị 3 |
| 33 (cài plugin ghi rõ lệnh nghe) | Đạt một phần | Test LN-37. Dòng lệnh thật: `ahw plugin install` in `runs listen ... (kept running while a workflow that uses the plugin runs)`. Hộp cài trong app chỉ có test |
| 34 (plugin giả có chế độ nghe) | Đạt | Test LN-10; dùng nó cho mọi lần bấm thử ở đây |
| 35 (chữ "module", bàn phím, hai theme, cửa sổ hẹp nhất) | Đạt một phần | Test LN-32, LN-38. `g7-light-375-tien-trinh-nghe-thoat.jpg`, `g7-dark-375-dang-cho.jpg`: không tràn mép, canvas cuộn được. Theme sáng chỉ chụp màn canvas; trang plugin và tab trạng thái chỉ chụp ở theme tối. Chưa bấm thử bằng bàn phím trên app |
| 37 (`config` trong stdin) | Đạt | Test LN-09 |
| 38 đến 40 | Đạt | Test LN-02, LN-05, LN-08 |
| 41 đến 44, 52 | Đạt | Test LN-13 đến LN-18 |
| 45, 46 | Đạt | Test LN-22, LN-23 |
| 47 đến 50 | Đạt | Test LN-20, LN-24, LN-27, LN-29, LN-31 |
| 51 (`ahw run` có tiến trình nghe, `ahw step` không) | Đạt | Test LN-11. Dùng `ahw run` thật cho lần thử tiến trình nghe tự thoát |
| N1 (tiến trình nghe hỏng không dừng engine) | Đạt | Test LN-08 |
| N2 (không trùng, không mất job) | Đạt | Test LN-18: giết `ahw run` thật ở ba điểm giữa `job` và `ack` |
| N3 (không sót tiến trình) | Đạt | Test LN-07. LN-M2 trên máy: buộc tắt app lúc tiến trình nghe đang chạy, `tasklist` không còn `ahw-test-plugin.exe` |
| N4 (plugin cũ và test cũ không đổi) | Đạt | 1132 test qua, không sửa test đã khóa nào |
| N5 (bí mật không vào nhật ký) | Đạt | Test LN-05 |

## Kiểm tay (bảng "Tay" của tests.md)

- **LN-M1: đạt một phần.** Đã thấy trên app: tạo job, đỗ, tiến trình nghe tự thoát, theme tối, theme sáng, cửa sổ 375 px. Chưa thấy trên app: job chạy tiếp sau `resume`.
- **LN-M2: đạt.** Buộc tắt app (`taskkill /F`) lúc tiến trình nghe chạy: không còn tiến trình nào của plugin. Chưa thử thoát bằng nút Đóng cửa sổ (nút đó chỉ ẩn cửa sổ) hay menu khay.
- **LN-M3: đạt.** `live_jobs` với 5000 job: 16 ms (test `live_jobs_reads_five_thousand_jobs_quickly`), dưới ngưỡng 50 ms của plan.

## Sửa trong bước này

- **Bảng thuộc tính gọi module nguồn là "CHẠY TOOL"** trong khi thẻ trên canvas gọi là "ĐẦU VÀO" (`g7-dark-1300-bang-thuoc-tinh.jpg` chụp trước khi sửa). Đã sửa `inspector.rs` dùng cùng cách xếp nhóm với thẻ. Chưa chụp lại sau khi sửa.

## Chỗ làm khác plan

1. **K3:** engine biết module thuộc plugin nào qua dịch vụ `plugin.block:<kind>`, không thêm trường vào `BlockType` (37 chỗ trong test đã khóa dựng `BlockType` trực tiếp).
2. **K5:** thêm `state/listen/<plugin>.json`, nhớ module nào bị dừng vì tiến trình nghe thoát, vì không thêm biến thể vào `BlockState`.
3. **K13:** sự kiện `Resumed` có trường `rerun`.
4. **K18:** bản ghi chống trùng bị xóa ngay sau khi gửi `done`, không giữ cờ `done_sent` 7 ngày.
5. **Mục 2 của plan:** `wait` và `cancel` gửi bằng cách quét `state/parked` mỗi 50 ms, không qua `Mutex` dùng chung.
6. **Mục 5 của plan:** chạy lặp 20 lần riêng ba test chập chờn và test mới của L4, không chạy lặp cả bộ (PO yêu cầu ngày 15/12/2026).
7. **Lệnh `ahw status` là lệnh mới.** `tasks.md` ghi như thể nó đã có.

## Chỗ làm khác tests.md

- Plugin giả có thêm các bước ngoài năm bước đã ghi: `stderr`, `stderr_env`, `stderr_bytes`, `spawn_idle`; và chế độ `wait75`.
- LN-06 nằm ở PR của L2 (cần dòng `job`), không ở L1.
- LN-18 giết engine bằng biến môi trường `AHW_G7_DIE_AT`, chỉ có trong bản debug.
- LN-38: ô `max_in_flight` và nút tiếp tục được kiểm tên truy cập ngay trong test LN-33 và LN-35; `a11y.rs` chỉ có test cho ô trần.
- LN-34 "ở thẻ module": test kiểm nhãn (`waiting_mark`), không dựng cả canvas.

## Lỗi tìm ra khi làm, đã sửa

- Khóa `config` kiểu số hoặc bật/tắt của plugin bị từ chối khi đặt giá trị (lỗi có sẵn ở `registry.rs`; L1).
- `runs/listen` hiện thành một job tên "listen" trong danh sách job (L1).
- Hai lỗi tranh chấp khi đếm job đang chạy: quét sót job đang chuyển module; hai module nguồn hoặc hai engine cùng lấy chỗ cuối (L4).
- Hộp cài plugin gọi lệnh nghe là "tab" (L5).

## Nợ, chưa có thẻ

- **Chưa kiểm trên app:** `resume` làm job chạy tiếp; `max_in_flight` và trần giữ job lại; lý do và nút tiếp tục của module dừng vì tiến trình nghe thoát; ngăn Thêm module; hộp cài plugin; đổi ô trần rồi lưu; bàn phím. Lý do: chọn module trên canvas và các bước bấm khác cần chuột thật, công cụ tự động được dùng chuột thật cho vài bước đầu (chọn hai module, mở trang plugin) rồi bị chặn vì app là cửa sổ người dùng đang dùng.
- **Nhãn "Đang chờ" che cổng ra của thẻ phía trên** khi các thẻ xếp sát nhau (`g7-dark-1300-dang-cho.jpg`: nhãn đè lên cổng `tep` của "Đơn mới"). Nhãn lỗi và nhãn "Tắt" sẵn có cũng nằm ở vị trí đó nhưng ngắn hơn.
- **Module đang dừng vì lỗi không hiện nhãn "Đang chờ"** dù có job đỗ: nhãn lỗi được ưu tiên. Lý do dừng chỉ thấy ở tab trạng thái.
- **Tab trạng thái đếm job đỗ là "job đang chạy"** ("0 job chờ · 2 job đang chạy"), như đang làm với job chờ duyệt.
- **LN-20 (hàng đợi 10 000 job) đỏ một lần** trong một lượt chạy cả bộ test (quá hạn chờ 10 giây); chạy riêng 8 lần sau đó đều qua. Chưa tái hiện được, chưa chắc đã hết.
- Dòng "đang chạy ở workflow nào" trên trang plugin không tự cập nhật khi tiến trình nghe bật hay tắt.
- Đổi trần ở trang plugin không vào nhật ký thao tác và không hoàn tác được.
- Mỗi lần module nguồn định cho job ra, engine đọc hàng đợi của cả workflow; chưa đo với hàng nghìn job đang chạy.
- Hai `key` của cùng một module trùng băm FNV 64 bit thì `key` thứ hai bị từ chối.
- Chưa có plugin mẫu có `[listen]` trong `plugins-mau/`.
- `docs/folder-map.json` đã có mục cho tệp mới nhưng `current_phase` vẫn là G2 và artifact chưa xuất bản lại (theo `AGENTS.md`, việc đó làm trên `main` sau khi gộp).
