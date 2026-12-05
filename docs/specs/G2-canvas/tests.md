# G2: Bộ test khóa (bước 7)

Trạng thái: **ĐÃ DUYỆT** 2026-12-05 (7 nhóm, 200 test). Khóa từ đây.

Mỗi dòng là một test bắt buộc (200 test, 39 việc). Khóa nghĩa là: test phải có, phải qua, và không được xóa hay nới điều kiện để code qua. Robot được thêm test, và được chọn cách viết (tên hàm, API thư viện), miễn là kiểm đúng điều ghi ở đây. Test sai thì quay lại bước 7 và xin duyệt lại.

## Quy ước

- **Vị trí.** Lõi: `crates/ahw-core/tests/v<số>_*.rs`. Giao diện: test đơn vị trong `crates/ahw-app/src/` và test tích hợp trong `crates/ahw-app/tests/`. Mã test là mã việc và số thứ tự (`V5-03`); tên hàm bắt đầu bằng mã đó viết thường (`v5_03_...`).
- **Thư mục tạm.** Mỗi test dùng thư mục tạm riêng (`tempfile`), không đụng `%USERPROFILE%`. Test không ghi ra ngoài thư mục tạm.
- **Bản giả.** Thùng rác, trình mở thư mục, quản lý cửa sổ và đồng hồ đi qua trait nhỏ; test dùng bản giả ghi lại lời gọi. Plugin giả vẫn là `ahw-test-plugin` (`CARGO_BIN_EXE_ahw-test-plugin`).
- **Hiển thị.** Test giao diện in component ra HTML bằng `dioxus-ssr` rồi kiểm cấu trúc, thuộc tính truy cập và chuỗi. Logic thuần (toán canvas, bộ giảm sự kiện, bảng trạng thái nút) kiểm bằng test đơn vị.
- **Tính từ biến màu.** Test tương phản (V39) đọc biến màu từ `assets/app.css` và tính tỉ lệ, không đo trên màn hình.

## Không khóa ở đây (kiểm ở bước 9)

Cần chạy ứng dụng thật nên không có test tự động: kéo thả bằng chuột thật và thả file từ File Explorer; dựng lại mẫu `1-chain` bằng chuột; nối sai kiểu bị từ chối trên canvas thật; bố cục lấp đầy chiều cao ở 1000 x 640 và 1920 x 1080; cảm nhận hai theme; tốc độ kéo từ 30 khung hình/giây với 100 khối và 200 dây. Bằng chứng (ảnh chụp, log) ghi vào `converge.md`.

## Nhóm A: Lõi: model, đăng ký, lệnh sửa luồng

### V1 Trường mới của model
- **V1-01** Workflow cũ (không có trường mới) đọc được; trường mới mang mặc định: `name`, `description`, `title` rỗng, `revision` 0, `color` rỗng.
- **V1-02** Workflow có đủ trường mới ghi ra rồi đọc lại giữ nguyên từng trường.
- **V1-03** File có trường lạ (từ bản mới hơn) vẫn đọc được; `schema_version` vẫn là 1 sau khi ghi.
- **V1-04** Cả 5 workflow trong `examples/` vẫn `validate` được và 100 test G1 vẫn qua.

### V2 Kiểu cấu hình `ConfigField`
- **V2-01** `defaults()` của danh sách trường trả đúng bản đồ khóa sang giá trị mặc định (`null` cho trường bắt buộc).
- **V2-02** Kiểm giá trị theo kiểu: số từ chối chữ, bật tắt từ chối số, chọn từ chối giá trị ngoài danh sách lựa chọn, biểu thức sai cú pháp bị từ chối (dùng `compile_expr`). Lỗi nêu khóa.
- **V2-03** Trường bắt buộc để trống bị từ chối, lỗi nêu khóa.
- **V2-04** Mọi chỗ G1 dùng cấu hình khối vẫn chạy (đọc qua `defaults()`).

### V3 Nhãn cho khối có sẵn, `files_per_job`, tạo job nhiều file
- **V3-01** Mỗi mục cấu hình của 7 khối có sẵn và plugin giả có nhãn tiếng Việt không rỗng và có kiểu.
- **V3-02** `manual_input` có `files_per_job` kiểu chọn {`each`, `all`}, mặc định `each`.
- **V3-03** `trigger` với 3 file, `each`: 3 job, mỗi job một file, cùng chữ đi kèm.
- **V3-04** `trigger` với 3 file, `all`: một job chứa cả 3 file.
- **V3-05** `trigger` chỉ có chữ, không file: một job như G1.

### V4 Thao tác và đối tượng thay đổi
- **V4-01** Với mỗi thao tác (thêm khối, xóa khối, di chuyển, đổi tên, nối, gỡ, đổi màu dây, đổi cấu hình, đổi thông tin workflow): áp rồi áp `inverse` thì workflow bằng đúng bản trước, so từng trường.
- **V4-02** Áp lại `forward` sau `inverse` ra đúng bản sau (làm lại).
- **V4-03** Xóa khối kéo theo gỡ các dây liên quan; `inverse` khôi phục cả khối lẫn dây đúng thứ tự.
- **V4-04** Thao tác lên khối không tồn tại trả lỗi nêu mã khối; workflow không đổi.
- **V4-05** Mỗi thao tác không đụng tới khối và dây không liên quan.

### V5 Lớp lệnh `command`
- **V5-01** Lệnh hợp lệ ghi `workflow.json` nguyên tử (giả lập lỗi giữa chừng thì file cũ còn nguyên), tăng `revision` đúng 1 và trả `Change`.
- **V5-02** Nối sai kiểu bị từ chối, lỗi nêu tên dây và hai kiểu; file và `revision` không đổi.
- **V5-03** Nối tạo vòng bị từ chối, lỗi nêu các khối trong vòng.
- **V5-04** `AddBlock` sinh mã `<loại>-<số>` không trùng, và không dùng lại mã của khối đã xóa nếu `workspaces/<mã>` còn trên đĩa.
- **V5-05** `AddBlock` lấy cổng và cấu hình mặc định từ bộ đăng ký; loại khối lạ bị từ chối.
- **V5-06** `SetBlockConfig` từ chối giá trị sai kiểu theo `ConfigField`, lỗi nêu khóa.
- **V5-07** Khi khóa engine bị tiến trình khác giữ: mọi lệnh sửa bị từ chối với lỗi `LockedElsewhere`; đọc vẫn được.
- **V5-08** Lệnh thành công phát `WorkflowChanged{revision}` đúng một lần tới người nghe; lệnh bị từ chối không phát.
- **V5-09** `RenameBlock` chỉ đổi `title`, giữ `id` và mọi dây.

### V6 Lịch sử hoàn tác
- **V6-01** Làm, hoàn tác, làm lại: workflow về đúng từng trạng thái; `revision` luôn tăng, không lùi.
- **V6-02** Làm thao tác mới sau hoàn tác xóa ngăn xếp làm lại.
- **V6-03** Chuỗi `MoveBlock` của một lần kéo (cùng mã lần kéo) là một bước hoàn tác.
- **V6-04** Hoàn tác bị `guard` chặn trả lý do và giữ nguyên lịch sử (không mất bước).
- **V6-05** Lịch sử riêng từng workflow; đóng workflow rồi mở lại thì trống.
- **V6-06** Lệnh chạy, dừng, tạm dừng, tạo job không vào lịch sử.

## Nhóm B: Lõi: revision, nạp lại, chặn, catalog, cài đặt, snapshot, host

### V7 Snapshot revision
- **V7-01** Mỗi lệnh sửa tạo `state/revisions/<n>.json` đúng nội dung bản sau.
- **V7-02** Tạo job ghi `runs/<job>/revision` bằng revision hiện tại.
- **V7-03** Job con của Chia thừa hưởng revision của job cha dù workflow đã đổi giữa chừng.
- **V7-04** Workflow chưa từng sửa (revision 0, chưa có snapshot): job vẫn chạy và ghi revision 0.

### V8 Engine chạy job theo revision của nó
- **V8-01** Job tạo ở revision 1; sau đó đổi cấu hình khối (revision 2): job vẫn xong theo cấu hình cũ (kiểm bằng đầu ra khác nhau).
- **V8-02** Job tạo sau khi sửa dùng cấu hình mới.
- **V8-03** Job tạo ở revision cũ tới khối mà bản mới đã đổi dây: đi theo dây của bản cũ.
- **V8-04** Kill giữa chừng rồi chạy lại (như T9 của G1): job vẫn dùng revision đã ghim.

### V9 Nạp lại luồng khi đang chạy
- **V9-01** Engine đang chạy: thêm khối và dây mới; job mới đi qua khối mới không cần khởi động lại.
- **V9-02** Engine đang chạy: job đang inflight không bị ngắt khi sửa luồng.
- **V9-03** Khối thêm lúc đang chạy có vòng lặp riêng và nhận job.
- **V9-04** Đổi `concurrency` hoặc `retry` lúc đang chạy: job mới dùng giá trị mới.
- **V9-05** Lệnh sửa bị từ chối không làm engine đổi hành vi.

### V10 Chặn thay đổi làm hỏng cấu trúc
- **V10-01** Xóa khối còn job trong hàng đợi bị chặn; lỗi nêu mã khối và số job.
- **V10-02** Xóa khối có job inflight bị chặn.
- **V10-03** Xóa khối chỉ còn workspace cũ, không job: xóa được, workspace giữ nguyên trên đĩa.
- **V10-04** Gỡ dây mà job dở theo revision cũ còn cần thì bị chặn; gỡ dây không ai cần thì được.
- **V10-05** Xóa Merge gom khi còn gói `gather` chờ bị chặn.
- **V10-06** Hoàn tác "thêm khối" khi khối đã có job bị chặn cùng lý do.
- **V10-07** Lỗi chặn luôn nêu đủ khối và số job.

### V11 Danh mục workflow
- **V11-01** Liệt kê workflow trong `workflows/`: tên hiển thị (`name`, thiếu thì tên thư mục) và số khối; thư mục không có `workflow.json` bị bỏ qua.
- **V11-02** Tạo workflow mới: thư mục mới, `workflow.json` hợp lệ và rỗng; tên thư mục bỏ ký tự cấm, thêm số nếu trùng.
- **V11-03** Đổi tên chỉ đổi `name`; tên thư mục giữ nguyên.
- **V11-04** Xóa gọi trait thùng rác với đúng đường dẫn; nếu trait lỗi thì thư mục còn nguyên (bản giả ghi lại lời gọi).
- **V11-05** Xóa bị từ chối khi khóa engine đang bị giữ.
- **V11-06** Nhập từ thư mục: chép `workflow.json` và file kèm vào `workflows/<tên>`, bỏ `state/`, `workspaces/`, `runs/` của nguồn; tên trùng thêm số; nguồn không đổi.
- **V11-07** Mở workflow hỏng trả lỗi nêu lý do và đường dẫn, không panic: JSON sai; `schema_version` mới hơn (nêu hai số); không qua `validate`.
- **V11-08** Nhập từ thư mục không có `workflow.json` trả lỗi rõ.
- **V11-09** Cả 5 mẫu trong `examples/` nhập được rồi mở được.

### V12 Cài đặt và trạng thái xem
- **V12-01** Chưa có `settings.json`: đọc trả mặc định (tối, màu nhấn mặc định, lưới bật).
- **V12-02** Ghi nguyên tử; giả lập lỗi giữa chừng thì giữ bản cũ.
- **V12-03** File hỏng: dùng mặc định và báo lỗi, không panic.
- **V12-04** Người nghe kênh `watch` nhận giá trị mới sau mỗi lần ghi.
- **V12-05** `state/view.json`: ghi và đọc pan, zoom của từng workflow; không tạo revision.
- **V12-06** Kích thước, vị trí cửa sổ và danh sách tab đang mở ghi và đọc lại đúng.
- **V12-07** Zoom đọc từ file nằm ngoài 25% đến 300% bị kẹp về biên.

### V13 Snapshot cho giao diện
- **V13-01** Trạng thái từng khối khớp `BlockState` (chạy, lỗi kèm lý do, tắt tay).
- **V13-02** Số job chờ mỗi khối đúng, job inflight tính riêng.
- **V13-03** Danh sách job trả tối đa 200 mới nhất kèm cờ còn nữa; với 450 job: trang 200, 200, 50.
- **V13-04** Nhật ký của job trả tối đa 500 dòng mới nhất; dòng cụt giữa chừng bị bỏ qua.
- **V13-05** Báo cáo job dạng có cấu trúc (khối đã qua, khối hiện tại, lý do dừng, job con theo thứ tự số) cùng thông tin với `ahw job`; chuỗi của `ahw job` không đổi.
- **V13-06** Đọc snapshot được khi engine không chạy.

### V14 Chạy engine trong ứng dụng (`host`)
- **V14-01** `Start`: job tạo bằng `Trigger` được xử lý tới cuối mà không cần lệnh nào khác.
- **V14-02** `Stop` khi rảnh: dừng trong chưa tới 1 giây, trạng thái "đã dừng".
- **V14-03** `Stop` khi một job chạy 2 giây: chờ job xong rồi dừng, trong 5 giây.
- **V14-04** `Stop` khi job treo quá 5 giây: sau 5 giây dừng cả tiến trình con của plugin; job còn inflight và chạy lại ở đúng khối khi mở lại (như T9).
- **V14-05** `Step` chỉ chạy được khi engine dừng; gọi khi đang chạy trả lỗi rõ, không treo, không tranh khóa.
- **V14-06** `Pause` và `Resume` qua `host` đổi `BlockState` giống `ahw pause` và `ahw resume`.
- **V14-07** Khóa bị giữ bởi một `ahw run` thật: `Start` trả `LockedElsewhere`, trạng thái báo "nơi khác"; khi tiến trình đó thoát thì phát hiện lại.
- **V14-08** `Trigger` qua `host` tạo đúng số job theo `files_per_job`.
- **V14-09** Engine chạy nền không chặn luồng gọi: các lệnh khác vẫn phản hồi.

## Nhóm C: Khung ứng dụng và danh sách workflow

### V15 Khung Dioxus và CSS
- **V15-01** Bảng chuỗi giao diện không có khóa trùng và không có giá trị rỗng.
- **V15-02** Chạy lại script sinh CSS cho ra đúng `assets/app.css` đã commit; file chứa mọi class dùng trong `.rs`.
- **V15-03** `app.css` có biến màu của prototype cho cả theme tối và sáng (`--bg`, `--accent-c`, ...).
- **V15-04** Cỡ cửa sổ nhỏ nhất là 1000 x 640 (hằng số duy nhất, dùng khi dựng cửa sổ).
- **V15-05** Kênh `watch` giao giá trị cho hai người nghe ở hai luồng khác nhau.

### V16 Khung 3 vùng và cầu nối sự kiện
- **V16-01** Bộ giảm sự kiện: chuỗi sự kiện của engine cho ra đúng trạng thái giao diện (bảng nhiều trường hợp).
- **V16-02** 1000 sự kiện trong một khung hình gộp thành một lần cập nhật, không mất sự kiện cuối.
- **V16-03** HTML khung: có thanh tiêu đề (logo, chuông), thanh trái chỉ có mục Workflow, vùng làm việc.
- **V16-04** Vùng làm việc dùng bố cục giãn theo cửa sổ (`flex-1`, `min-h-0`); không có chiều cao cố định bằng pixel cho canvas hay Inspector.
- **V16-05** `data-theme` theo cài đặt (tối hoặc sáng) và đổi khi cài đặt đổi.

### V17 Tab workflow
- **V17-01** Danh sách tab lấy từ danh mục; mở đặt tab đang chọn; đóng tab chọn tab kề.
- **V17-02** Chưa có workflow: HTML có nút Tạo workflow và Nhập từ thư mục.
- **V17-03** Workflow không mở được: thẻ lỗi nêu lý do và đường dẫn, có nút Mở thư mục, không có nút Chạy.
- **V17-04** Mở cùng workflow hai lần không tạo tab thứ hai.

### V18 Tạo, đổi tên, xóa, nhập
- **V18-01** Tạo: tên rỗng hoặc ký tự cấm bị từ chối kèm lý do; tên hợp lệ gọi danh mục.
- **V18-02** Xóa: hộp xác nhận nêu tên workflow và nói chuyển vào Thùng rác; chọn Hủy thì không gọi danh mục.
- **V18-03** Nhập: gọi danh mục với thư mục đã chọn; hiện tên mới nếu bị thêm số.
- **V18-04** Xóa workflow bị từ chối khi engine của nó đang chạy hoặc khóa bị giữ nơi khác.

## Nhóm D: Canvas

### V19 Toán canvas thuần
- **V19-01** Đổi tọa độ màn hình sang canvas và ngược lại là nghịch đảo của nhau với mọi pan, zoom.
- **V19-02** Zoom quanh con trỏ giữ nguyên điểm đang dưới con trỏ.
- **V19-03** Zoom bị kẹp trong 25% đến 300%.
- **V19-04** Bám lưới 10px: 14 thành 10, 15 thành 20, số âm đúng.
- **V19-05** Cổng vào xếp đều dọc cạnh trái, cổng ra dọc cạnh phải; vị trí cổng ổn định theo thứ tự cổng.
- **V19-06** Tìm cổng dưới con trỏ: trong bán kính trả cổng, ngoài trả không có; nhiều cổng thì chọn gần nhất.
- **V19-07** Căn vừa khung: mọi khối nằm trong khung có lề; workflow rỗng trả zoom 100%.
- **V19-08** Đường cong dây đi từ cổng ra tới cổng vào, đầu mút đúng tọa độ; dây đi ngược vẫn hợp lệ.
- **V19-09** Xếp gọn: mọi vị trí chia hết cho 10, không hai khối đè lên nhau, thứ tự trái sang phải giữ nguyên.

### V20 Vẽ canvas
- **V20-01** HTML canvas: mỗi khối một phần tử có vai trò và tên truy cập gồm tên hiển thị và loại; mỗi dây một `path`.
- **V20-02** Cổng mang thuộc tính kiểu; cùng kiểu cùng màu, khác kiểu khác màu.
- **V20-03** Vị trí khối trong HTML khớp `position` nhân zoom cộng pan.
- **V20-04** Lưới hiện hoặc ẩn theo cài đặt.
- **V20-05** Vẽ 100 khối và 200 dây trong một lần: đúng 100 phần tử khối và 200 `path`, không lỗi.

### V21 Bảng khối và thả khối
- **V21-01** Bảng khối liệt kê đúng các loại trong bộ đăng ký theo 4 nhóm, mỗi nhóm đúng màu nhận diện của prototype.
- **V21-02** Thả khối tại tọa độ màn hình gọi `AddBlock` tại tọa độ canvas đã bám lưới.
- **V21-03** Plugin hợp lệ trong `plugins/` hiện ở nhóm Chạy Tool; plugin lỗi không hiện và trả một mục lỗi cho chuông.
- **V21-04** Thả ngoài canvas thì hủy, không gọi lệnh.

### V22 Chọn, kéo, xóa khối
- **V22-01** Bấm chọn khối; bấm nền bỏ chọn.
- **V22-02** Kéo khối: dịch theo con trỏ chia cho zoom, bám lưới khi thả, chỉ ghi một `MoveBlock` lúc thả (không ghi mỗi lần di chuột).
- **V22-03** `Esc` khi đang kéo: khối về chỗ cũ, không gọi lệnh.
- **V22-04** `Delete` gọi `RemoveBlock`; bị `guard` chặn thì hiện lý do và khối còn nguyên.
- **V22-05** Khóa bị giữ nơi khác: kéo và xóa bị vô hiệu (chỉ xem).

### V23 Nối dây
- **V23-01** Kéo từ cổng ra: có dây tạm theo con trỏ; thả lên cổng vào hợp lệ gọi `Connect`.
- **V23-02** Khi đang kéo, cổng vào không hợp lệ bị làm mờ; thả lên đó không nối và hiện lý do kiểu (tên kiểu tiếng Việt).
- **V23-03** Thả tạo vòng: hiện lý do nêu các khối trong vòng, không nối.
- **V23-04** Thả ngoài cổng thì hủy.
- **V23-05** Chọn dây rồi `Delete` gọi `Disconnect`; đổi màu gọi `SetWireColor` với màu trong bảng màu.

### V24 Canvas bằng bàn phím
- **V24-01** Tab đi qua các khối theo thứ tự đọc (trái sang phải, trên xuống dưới).
- **V24-02** Mũi tên dời khối 10px, Shift cộng mũi tên dời 50px; mỗi lần nhấn một lệnh.
- **V24-03** Nối bằng phím: `Enter` ở cổng ra bắt đầu, mũi tên hoặc Tab chỉ qua các cổng vào hợp lệ, `Enter` nối, `Esc` hủy không gọi lệnh.
- **V24-04** `Delete` xóa khối hoặc dây đang chọn, giống chuột.

### V25 Xếp gọn và Ẩn hoạt động
- **V25-01** Xếp gọn là đúng một bước hoàn tác; hoàn tác về vị trí cũ.
- **V25-02** Ẩn hoạt động ẩn Inspector, nút đổi thành Hiện; trạng thái lưu theo workflow.

## Nhóm E: Inspector

### V26 Khung và thông tin khối
- **V26-01** Chọn khối hiện tên hiển thị, mô tả, loại và mã (mã chỉ đọc).
- **V26-02** Đổi tên hiển thị gọi `RenameBlock`; mã không đổi.
- **V26-03** Kéo đổi độ rộng nằm trong 280 đến 560px và được nhớ giữa các lần mở.
- **V26-04** Chưa chọn gì thì hiện gợi ý chọn khối.

### V27 Form cấu hình sinh từ `ConfigField`
- **V27-01** Mỗi kiểu sinh đúng điều khiển: chữ là ô chữ, số là ô số, bật tắt là công tắc có nhãn, chọn là danh sách đúng các lựa chọn, đường dẫn là ô cùng nút Chọn, biểu thức là ô báo lỗi cú pháp.
- **V27-02** Nhãn và mô tả lấy từ `ConfigField` (tiếng Việt), không hiện khóa thô.
- **V27-03** Giá trị sai hiện lỗi dưới ô và không gọi `SetBlockConfig`.
- **V27-04** Giá trị hợp lệ gọi `SetBlockConfig` đúng khóa và giá trị; gõ liên tục gộp thành một bước hoàn tác.
- **V27-05** Trường bắt buộc để trống bị đánh dấu lỗi.
- **V27-06** Khối plugin thiếu mô tả: suy kiểu từ giá trị mặc định (chuỗi là chữ, số là số, đúng sai là bật tắt).

### V28 Tab trạng thái
- **V28-01** Hiện đúng ba trạng thái khối và lý do dừng khi `PausedError`.
- **V28-02** Danh sách job hiện 200 và nút Tải thêm khi còn; bấm nút tải đúng trang kế.
- **V28-03** Nhật ký hiện tối đa 500 dòng; có dòng mới thì thêm cuối và cuộn theo nếu đang ở cuối, không giật cuộn nếu người dùng đang xem phía trên.
- **V28-04** Nút Mở thư mục trỏ đúng `workspaces/<khối>`.
- **V28-05** Đổi khối đang chọn làm mới toàn bộ dữ liệu.

### V29 Xem một job
- **V29-01** Chọn job hiện các khối đã qua, khối hiện tại, lý do dừng, cùng nội dung với `ahw job`.
- **V29-02** Job có job con liệt kê theo thứ tự số (`.1`, `.2`, `.10`).
- **V29-03** Job không còn dữ liệu nhật ký hiện "không có dữ liệu", không lỗi.

## Nhóm F: Chạy, trạng thái, thông báo

### V30 Điều khiển chạy
- **V30-01** Bảng trạng thái nút. Đã dừng: Chạy luồng và Qua 1 nhịp bật, Dừng tắt. Đang chạy: Dừng bật, Chạy luồng và Qua 1 nhịp tắt (nhịp có chú thích). Đang dừng: mọi nút tắt, nhãn "Đang dừng...". Nơi khác: mọi nút điều khiển và sửa tắt, huy hiệu "đang chạy ở nơi khác".
- **V30-02** Huy hiệu trạng thái engine luôn khớp trạng thái của `host`.
- **V30-03** Chế độ chỉ xem: giao diện không phát được lệnh sửa.
- **V30-04** Chạy luồng khi workflow không qua `validate`: không chạy, hiện lý do.

### V31 Công tắc khối và trạng thái trên thẻ
- **V31-01** Công tắc gọi `Pause` hoặc `Resume` tương ứng; trạng thái hiện sau khi `host` xác nhận.
- **V31-02** Thẻ khối: chạy thì không chip, tắt tay có chip "Tắt", lỗi tô đỏ kèm số job chờ.
- **V31-03** Nút Chạy tiếp từ đây chỉ hiện khi khối đang tạm dừng và gọi `Resume`.
- **V31-04** Nút Mở thư mục gọi trình mở (bản giả) với đường dẫn workspace của khối.

### V32 Khối Đầu vào bấm tay
- **V32-01** Bấm tạo job với chữ gọi `Trigger` một job.
- **V32-02** Thả 3 file: `each` ra 3 job, `all` ra 1 job; chữ kèm theo gắn vào từng job (`each`) hoặc job duy nhất (`all`).
- **V32-03** Không chữ, không file: nút Tạo bị tắt.
- **V32-04** Có file không còn tồn tại: báo lỗi nêu file đó và không tạo job nào.
- **V32-05** Khối theo dõi thư mục hiện đường dẫn đang theo dõi lấy từ cấu hình.

### V33 Chuông thông báo
- **V33-01** Sự kiện `BlockPaused` thêm một dòng đủ workflow, khối, lý do, giờ; số chưa đọc tăng 1.
- **V33-02** Lỗi nạp plugin thêm một dòng.
- **V33-03** Bấm một dòng chọn đúng workflow và khối, đánh dấu dòng đó đã đọc.
- **V33-04** Đánh dấu đã đọc tất cả đưa số chưa đọc về 0.
- **V33-05** Tối đa 100 dòng: dòng thứ 101 đẩy dòng cũ nhất ra.
- **V33-06** Mở lại ứng dụng: danh sách trống nhưng khối đang lỗi vẫn tô đỏ từ `BlockState` trên đĩa.

## Nhóm G: Cài đặt, hoàn tác, đóng ứng dụng, truy cập

### V34 Cửa sổ Cài đặt
- **V34-01** Mở Cài đặt khi chưa có thì tạo cửa sổ; mở lần nữa thì không tạo thêm mà đưa cửa sổ cũ lên trước (bản giả quản lý cửa sổ).
- **V34-02** Đóng cửa sổ chính thì đóng cả Cài đặt.
- **V34-03** Đóng Cài đặt rồi mở lại thì tạo cửa sổ mới.
- **V34-04** `Ctrl + ,` gọi đúng hành động mở Cài đặt.
- **V34-05** Thanh trang liệt kê đúng hai trang (Giao diện, Lưu trữ); chọn trang đổi nội dung; trang đang chọn có `aria-current`.

### V35 Trang Giao diện và Lưu trữ
- **V35-01** Đổi theme, màu nhấn, lưới ghi cài đặt ngay, không có nút Lưu.
- **V35-02** Nút Hoàn tác của Cài đặt trả về giá trị trước và ghi lại.
- **V35-03** Cửa sổ chính nhận giá trị mới qua kênh `watch` và đổi theme tức thì (bộ giảm nhận sự kiện).
- **V35-04** Trang Lưu trữ hiện thư mục dữ liệu và nút Mở thư mục; không có ô sửa đường dẫn.
- **V35-05** Màu nhấn chỉ nhận giá trị hợp lệ trong bảng màu.

### V36 Hoàn tác và làm lại ở giao diện
- **V36-01** `Ctrl + Z` và `Ctrl + Y` gọi lịch sử; khi không còn gì thì phím không làm gì và nút mờ.
- **V36-02** Hoàn tác bị chặn thì hiện lý do.
- **V36-03** Phím tắt không kích hoạt khi con trỏ đang trong ô nhập chữ (để `Ctrl + Z` của chính ô đó).
- **V36-04** Sau hoàn tác, canvas và Inspector khớp workflow.

### V37 Một cửa sổ chính, nhớ trạng thái
- **V37-01** Mở ứng dụng lần hai: tiến trình thứ hai phát hiện tiến trình đầu, báo nó đưa cửa sổ lên trước rồi thoát với mã 0 (kiểm bằng hai tiến trình thật).
- **V37-02** Khôi phục kích thước và vị trí cửa sổ; vị trí nằm ngoài mọi màn hình bị kéo về màn hình chính.
- **V37-03** Khôi phục tab đang mở theo thứ tự; tab của workflow đã bị xóa thì bỏ qua.
- **V37-04** Khôi phục pan và zoom theo từng workflow.

### V38 Đóng ứng dụng giữa lúc chạy
- **V38-01** Đóng cửa sổ khi engine đang chạy: gọi `Stop`, hiện "Đang dừng...", rồi thoát khi dừng xong hoặc sau 5 giây (đồng hồ giả).
- **V38-02** Đóng khi rảnh thì thoát ngay.
- **V38-03** Job đang chạy lúc đóng được chạy tiếp ở đúng khối khi mở lại (kiểm như V14-04).

### V39 Rà truy cập
- **V39-01** Mọi `button`, `input`, `select` ở mọi màn hình có tên truy cập (chữ hoặc `aria-label`).
- **V39-02** Thứ tự Tab trong khung chính theo thứ tự đọc.
- **V39-03** CSS có `:focus-visible` với viền tương phản từ 3:1 trở lên ở cả hai theme (tính từ biến màu).
- **V39-04** Tương phản chữ chính và chữ phụ so với nền từ 4,5:1 trở lên ở cả hai theme (tính từ biến màu).
- **V39-05** CSS tắt chuyển động trong `prefers-reduced-motion`.
- **V39-06** Khối và dây có `aria-label` mô tả (tên, loại, hoặc hai đầu của dây).
