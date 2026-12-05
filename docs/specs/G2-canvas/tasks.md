# G2: Việc (bước 5) và soát lệch (bước 6)

Mỗi việc là một GitHub issue, một thẻ trên AHWorkflow board, một PR. Giới hạn tự merge là 400 dòng đổi (`merge_policy.auto_max_lines`); việc nào vượt thì dừng chờ người merge, như ở G1. Test của từng việc nằm trong `tests.md` (bước 7); thẻ chỉ vào Ready sau khi `tests.md` được duyệt. Mã việc dùng chữ **V** (V1 đến V39) để không lẫn với mã mục checklist `A1`..`A14` và mã việc `T1`..`T15` của G1.

## Việc

### Nhóm A: lõi (`ahw-core`)

| # | Việc | Story | Phụ thuộc |
|---|------|-------|-----------|
| V1 | `model`: thêm trường tùy chọn `Workflow.name`, `description`, `revision`; `Block.title`, `description`; `Wire.color`. Workflow cũ vẫn đọc được | 2, 6, 7 | |
| V2 | `registry`: kiểu `ConfigField { key, label, help, kind, default, required }` và `FieldKind` (chữ, số, bật tắt, chọn, đường dẫn, biểu thức); `defaults()` để code cũ vẫn chạy | 7 | |
| V3 | Gắn nhãn tiếng Việt cho 7 khối có sẵn và plugin giả; `manual_input` thêm `files_per_job` (`each` hoặc `all`, mặc định `each`); `Engine::trigger` nhận nhiều file | 7, 10 | V2 |
| V4 | `change`: các thao tác trên `Workflow` (thêm, xóa, di chuyển, đổi tên, nối, gỡ, đổi màu dây, đổi cấu hình, đổi thông tin) và đối tượng `Change` đảo ngược được | 14 | V1 |
| V5 | `command`: `Command` sửa luồng; thứ tự kiểm tra, ghi nguyên tử, tăng `revision`, phát `WorkflowChanged`, trả `Change`; sinh mã khối `<loại>-<số>`; từ chối khi khóa engine bị giữ nơi khác | 5, 6, 7, 19 | V1, V2, V4 |
| V6 | `history`: ngăn xếp hoàn tác và làm lại trong bộ nhớ; một lần kéo là một bước; hoàn tác bị chặn thì báo lý do | 14 | V5 |
| V7 | `revision`: chụp mỗi bản vào `state/revisions/<n>.json`; ghi `runs/<job>/revision` khi tạo job; job con thừa hưởng của cha | 15 | V1, V5 |
| V8 | `engine`: mỗi bước của một job lấy khối và dây theo **revision của job đó**. Làm thẻ thử nghiệm trước (xem mục Rủi ro trong `plan.md`), kèm test kill giữa chừng | 15 | V7 |
| V9 | `engine`: nạp lại luồng khi đang chạy; vòng lặp khối thấy khối mới, job mới dùng bản mới, job cũ xong theo bản cũ | 15 | V8 |
| V10 | `guard`: chặn xóa khối hoặc ngắt dây khi còn job dở (hàng đợi, inflight, `gather`) dựa vào chúng theo revision của job; trả lỗi nêu khối và số job; dùng cho cả hoàn tác | 15, 19 | V5, V8 |
| V11 | `catalog`: liệt kê, tạo, đổi tên hiển thị, đưa vào thùng rác (sau một trait nhỏ, bản giả cho test), nhập từ thư mục (chép, tên trùng thêm số); mở workflow hỏng thì trả lý do | 2, 21, 22 | V1 |
| V12 | `settings`: `settings.json` (theme, màu nhấn, lưới, cửa sổ, tab đang mở), `state/view.json` (pan, zoom) theo workflow; lưu nguyên tử; kênh `watch` cho các cửa sổ cùng nghe | 16, 20 | |
| V13 | `snapshot`: trạng thái từng khối, số job chờ, danh sách job (200 mới nhất, tải thêm), nhật ký (500 dòng mới nhất), báo cáo job dạng có cấu trúc (`report.rs` hiện chỉ trả chuỗi) | 11, 12, 13 | |
| V14 | `host`: bắt đầu, dừng, qua 1 nhịp, tạm dừng, bật lại, tạo job; engine chạy trên luồng nền `current_thread`; dừng gọn tối đa 5 giây rồi dừng tiến trình con của plugin; phát hiện khóa bị giữ nơi khác | 9, 17 | V8 |

### Nhóm B: khung ứng dụng (`ahw-app`)

| # | Việc | Story | Phụ thuộc |
|---|------|-------|-----------|
| V15 | Dioxus 0.7.10 mở được cửa sổ; cỡ nhỏ nhất 1000 x 640; `strings.rs`; script Node sinh `assets/app.css` từ CSS của prototype quét class trong `.rs`; thử hai cửa sổ chia sẻ trạng thái qua kênh `watch` | 1, 18 | |
| V16 | Khung 3 vùng lấp đầy chiều cao (thanh tiêu đề, thanh trái chỉ có Workflow, vùng làm việc); cầu nối sự kiện engine thành tín hiệu, gộp theo khung hình; theme tối sáng | 1 | V15, V12 |
| V17 | Tab workflow: danh sách, mở, đóng, trạng thái trống, thẻ lỗi khi không mở được | 2, 21 | V16, V11 |
| V18 | Hộp thoại tạo, đổi tên, xóa (xác nhận, vào thùng rác), Nhập từ thư mục (hộp chọn thư mục `rfd`) | 2, 22 | V17 |

### Nhóm C: canvas

| # | Việc | Story | Phụ thuộc |
|---|------|-------|-----------|
| V19 | Toán canvas thuần: đổi tọa độ màn hình và canvas, pan, zoom 25% đến 300%, bám lưới 10px, xếp cổng trên khối, tìm cổng dưới con trỏ, đường cong dây | 3, 5, 6 | V15 |
| V20 | Vẽ canvas bằng SVG: khối, cổng tô màu theo kiểu, dây, lưới; pan, zoom, căn vừa khung. Thử kéo bằng sự kiện con trỏ và thả file cùng lúc trên WebView2 | 3 | V19, V17 |
| V21 | Bảng khối nhóm theo loại, kéo thả khối vào canvas; nạp `plugins/` lúc khởi động và hiện khối plugin; lỗi nạp thì báo | 4 | V20, V5 |
| V22 | Chọn, kéo khối (lưu vị trí), xóa khối (nút và `Delete`), hiện lý do khi bị chặn | 5, 19 | V20, V5, V10 |
| V23 | Nối dây bằng kéo cổng ra sang cổng vào, lý do khi sai kiểu hoặc tạo vòng; chọn, xóa, đổi màu dây | 6 | V22 |
| V24 | Canvas bằng bàn phím: Tab chọn, mũi tên di chuyển, nối dây bằng `Enter`, `Esc`, `Delete` | 18 | V23 |
| V25 | Nút **Xếp gọn** (căn khối vào lưới, một bước hoàn tác) và **Ẩn hoạt động** | 3 | V22 |

### Nhóm D: Inspector

| # | Việc | Story | Phụ thuộc |
|---|------|-------|-----------|
| V26 | Khung Inspector bên phải: kéo đổi độ rộng; thông tin khối (tên hiển thị, mô tả, mã) | 7 | V20 |
| V27 | Form cấu hình sinh từ `ConfigField` (ô chữ, số, công tắc, chọn, đường dẫn bằng `rfd`, biểu thức), kiểm giá trị, ghi qua `SetBlockConfig` | 7 | V26, V2, V3, V5 |
| V28 | Tab trạng thái: trạng thái khối, lý do dừng, hàng đợi, danh sách job (200, tải thêm), nhật ký sự kiện (500 dòng) thời gian thực | 11, 12 | V26, V13 |
| V29 | Xem một job: đã qua khối nào, đang ở đâu, job con | 13 | V28 |

### Nhóm E: chạy

| # | Việc | Story | Phụ thuộc |
|---|------|-------|-----------|
| V30 | Nút Chạy luồng, Dừng, Qua 1 nhịp (chỉ khi dừng); huy hiệu trạng thái engine; chế độ chỉ xem khi khóa bị giữ nơi khác | 9 | V16, V14, V13 |
| V31 | Công tắc tạm dừng và bật lại trên thẻ khối; huy hiệu trạng thái, tô đỏ kèm số job chờ; nút **Chạy tiếp từ đây**; nút **Mở thư mục** | 8, 11, 12 | V30, V20, V28 |
| V32 | Khối Đầu vào bấm tay: ô chữ, thả file và chọn file, bấm tạo job theo `files_per_job`; khối theo dõi thư mục hiện đường dẫn | 10 | V31, V3 |
| V33 | Chuông thông báo: dòng cho mỗi lần khối dừng vì lỗi và mỗi lỗi nạp plugin; số chưa đọc; bấm tới khối; đánh dấu đã đọc; tối đa 100 dòng | 11 | V16, V31 |

### Nhóm F: Cài đặt

| # | Việc | Story | Phụ thuộc |
|---|------|-------|-----------|
| V34 | Quản lý cửa sổ: mở cửa sổ Cài đặt riêng (`Ctrl + ,`), mở lại thì đưa lên trước, đóng cùng cửa sổ chính; khung có thanh trang | 16 | V16, V12 |
| V35 | Trang **Giao diện** (sáng tối, màu nhấn, lưới canvas) và trang **Lưu trữ** (xem và mở thư mục dữ liệu); lưu ngay, có hoàn tác riêng; cửa sổ chính đổi theme tức thì | 16, 1 | V34, V12 |

### Nhóm G: hoàn thiện

| # | Việc | Story | Phụ thuộc |
|---|------|-------|-----------|
| V36 | Hoàn tác và làm lại ở giao diện: `Ctrl + Z`, `Ctrl + Y`, báo khi bị chặn | 14 | V6, V22 |
| V37 | Một cửa sổ chính (mở lần hai thì đưa cửa sổ đầu lên trước); lưu và khôi phục kích thước, vị trí, tab, pan và zoom | 20 | V12, V17, V34 |
| V38 | Đóng ứng dụng giữa lúc chạy: dừng gọn theo `host`, hiện "Đang dừng...", mở lại chạy tiếp ở đúng khối | 9, 17 | V14, V30 |
| V39 | Rà truy cập: thứ tự Tab, viền focus, `aria` cho khối và dây, `prefers-reduced-motion`, tương phản hai theme | 18 | V24, V27, V35 |

Có 39 việc, 10 tầng phụ thuộc, không có vòng (đã kiểm bằng script). Thứ tự làm được song song: V1, V2, V12, V13, V15 cùng lúc; sau V5 thì V6, V7, V10 cùng nhóm; nhóm B và C chờ nhóm A ở các điểm ghi trong cột phụ thuộc.

## Soát lệch (bước 6)

### Story và tiêu chí nghiệm thu

| Story hoặc tiêu chí | Việc |
|---|---|
| 1 Mở ứng dụng, theme | V15, V16, V35 |
| 2 Nhiều workflow, tab | V1, V11, V17, V18 |
| 3 Xem sơ đồ, Xếp gọn, Ẩn hoạt động | V19, V20, V25 |
| 4 Thêm khối, khối của plugin | V21 |
| 5 Di chuyển khối | V19, V22 |
| 6 Nối và gỡ dây | V1 (màu), V19, V23 |
| 7 Cấu hình khối | V1, V2, V3, V26, V27 |
| 8 Bật tắt khối | V31 |
| 9 Chạy, dừng, qua 1 nhịp | V14, V30, V38 |
| 10 Cho dữ liệu vào | V3, V32 |
| 11 Xem tiến trình, chuông | V13, V28, V31, V33 |
| 12 Khi khối lỗi | V28, V31 |
| 13 Xem một job | V13, V29 |
| 14 Hoàn tác, làm lại | V4, V5, V6, V36 |
| 15 Sửa khi đang chạy | V7, V8, V9, V10 |
| 16 Cài đặt cửa sổ riêng | V12, V34, V35 |
| 17 Không mất gì khi đóng | V14, V38 |
| 18 Bàn phím, cỡ nhỏ nhất | V15, V24, V39 |
| 19 Xóa khối | V10, V22 |
| 20 Mở lại như cũ | V12, V37 |
| 21 Màn hình trống và lỗi | V11, V17 |
| 22 Nhập từ thư mục | V11, V18 |
| Mở 5 mẫu và chạy ra `expected/` | V18, V30, V32 và bước 9 |
| Dựng lại `1-chain` bằng chuột | bước 9 |
| Bố cục lấp đầy chiều cao | V16 và bước 9 |
| Giới hạn (30 khung hình/giây, 200 job, 500 dòng, zoom) | V13, V19, V20, V28 |
| Lớp lệnh chung, giao diện không gọi thẳng engine | V5, V14, và mọi việc nhóm B đến G |

### Chỗ lệch tìm thấy và đã sửa

1. **`revision` phải có sớm hơn kế hoạch.** `plan.md` đặt trường `revision` ở module `revision` (V7), nhưng `Command` ở V5 tăng nó mỗi lần sửa. Đã chuyển trường vào V1.
2. **`report.rs` chỉ trả chuỗi.** `plan.md` ghi `snapshot` dùng "nội dung `report::render` dạng có cấu trúc", nhưng hàm hiện trả `String`. V13 phải thêm bản có cấu trúc, đã ghi trong việc.
3. **Lệnh chạy nằm ở hai nơi trong `plan.md`.** Plan để cả lệnh sửa luồng và lệnh chạy trong `command`. Tasks tách: V5 là lệnh sửa luồng, V14 (`host`) là lệnh chạy. Giữ cách tách này, cập nhật plan khi làm V5.
4. **Chế độ chỉ xem khi khóa bị giữ nơi khác** liên quan cả V5 (từ chối sửa), V14 (phát hiện) và V30 (giao diện). Đã ghi vào cả ba.
5. **Khối theo dõi thư mục hiện đường dẫn** (story 10) không cần việc riêng: đường dẫn là một mục cấu hình, hiện qua form V27. Giữ ở V32 như ghi chú.

### Điểm chưa có người giữ

- Không có việc nào nạp lại `plugins/` khi chạy (chỉ lúc khởi động). Chủ ý: cài và gỡ plugin là G5.
- Không có lệnh hủy job. Đã ghi là giới hạn đã biết ở spec (câu chuyện 15).

Không còn lệch giữa spec, plan và việc sau khi sửa năm điểm trên.
