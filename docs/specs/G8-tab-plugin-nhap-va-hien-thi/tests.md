# Tests G8, Tab của plugin: ô nhập và kiểu hiển thị mới (bước 7, đã khóa)

Trạng thái: **đã duyệt và khóa (PO, 2026-12-16).** Sau khi khóa: người làm viết test code từ bảng này trước, rồi mới viết code; **không sửa bảng này và không sửa test để cho code qua**. Nếu một test cũ đỏ vì G8 thì dừng, lập danh sách test thật sự đỏ và báo PO.

Quy ước chung:

- **Plugin giả** `ahw-test-plugin`: chế độ `tab <json>` (đã có) in nguyên JSON; chế độ mới `tab-echo` in một màn hình `text` chứa stdin nó nhận và các biến `AHW_SETTING_*` nó thấy. Không gọi mạng.
- Thư mục plugin và thư mục dữ liệu tạm; kho khóa trong bộ nhớ.
- "Màn hình bị từ chối" nghĩa là `TabError::Shape` có lý do nêu đúng chỗ sai (ví dụ `actions[1].inputs[0]`).
- Cột "Điều" là số điều trong `spec.md` (1 đến 43) hoặc N1 đến N4.
- Test lõi ở `ahw-core/tests/`. Test giao diện là test đơn vị trong `ahw-app/src/`, dựng HTML rồi so.

## B1: chạy lệnh với stdin, cài đặt, ô nhập (lõi)

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| TB-01 | 1 | `tb01_env.rs` | `run_screen` với môi trường có `AHW_SETTING_TEN` và một mục bí mật: lệnh thấy cả hai. `process_env` của một plugin đã cài trả đúng các biến đó, gồm giá trị mặc định của cài đặt chưa lưu. Plugin không khai cài đặt: môi trường rỗng. |
| TB-02 | 2, N2 | `tb01_env.rs` | Lệnh in giá trị bí mật trong một ô bảng, một nhãn nút và trên stderr rồi thoát lỗi: ô bảng và nhãn nút hiện `***`; thông báo lỗi có `***`, không có giá trị bí mật. |
| TB-03 | 43 | `tb01_env.rs` | Bí mật là `"` (một ký tự cú pháp JSON): màn hình bị từ chối là JSON sai; thông báo lỗi không chứa bí mật ở dạng lộ nghĩa. Bí mật rỗng: không che gì, màn hình đọc được. |
| TB-04 | 5, 7, N4 | `tb04_stdin.rs` | stdin `{"inputs":{"a":"x","b":""}}` tới lệnh đúng nguyên văn; stdin `{}` khi không truyền gì. Giá trị có dấu cách, dấu nháy, `&`, xuống dòng và chữ tiếng Việt tới lệnh không đổi, và **không** xuất hiện trong dòng lệnh của tiến trình (lệnh in lại các tham số nó nhận). |
| TB-05 | 3, 4 | `tb05_inputs.rs` | Một nút khai năm ô `text`, `multiline`, `choice`, `date`, `file` với `label`, `default`, `required`: `More` giữ đủ, đúng thứ tự, đúng kiểu. Nút không có `inputs`: danh sách ô rỗng. |
| TB-06 | 8, 30 | `tb05_inputs.rs` | `choices` dạng chuỗi trần và dạng `{value, label}` đều đọc được. `choices` rỗng: nhận. `default` không nằm trong `choices`: màn hình bị từ chối. |
| TB-07 | 25, 29 | `tb05_inputs.rs` | Mỗi trường hợp sau làm màn hình bị từ chối, lý do nêu đúng nút và ô: `kind` lạ; `name` rỗng; hai ô trùng `name`; 21 ô trong một nút; `inputs` không phải danh sách. 20 ô: nhận. |
| TB-08 | 31 | `tb05_inputs.rs` | Ô `date` có `default` `2026-12-16`: nhận. `default` là `16/12/2026` hoặc `2026-13-40`: màn hình bị từ chối. |
| TB-09 | 9, 25 | `tb09_timeout.rs` | `timeout_s` 1, 120, 600: `More` giữ đúng. Không khai: không có thời hạn riêng (người gọi dùng 30 giây). 0, 601, -5, `"x"`: màn hình bị từ chối. Lệnh ngủ 2 giây chạy với thời hạn 1 giây: `TabError::Timeout`. |
| TB-10 | 6, 31 | `tb05_inputs.rs` | `InputDecl::check`: ô `required` nhận chuỗi rỗng hoặc toàn dấu cách thì lỗi; ô không `required` thì qua. Ô `date` nhận `2026-02-30` hoặc `abc` thì lỗi; `2026-02-28` qua; rỗng qua khi không `required`. Ô `choice` nhận giá trị ngoài `choices` thì lỗi. |
| TB-11 | 33 | `tb05_inputs.rs` | Hàm cắt độ dài: chuỗi 100 001 ký tự thành 100 000; chuỗi có ký tự nhiều byte bị cắt đúng ranh giới ký tự; chuỗi ngắn hơn không đổi. |
| TB-12 | 24, N1 | `tb04_stdin.rs` | `run_tab` cũ trên một lệnh trả `table`, `list`, `text` và nút không có ô: kết quả y như trước G8. `run_tab` trên một lệnh trả nút có `inputs`: `TabView` có nút đó với `label` và `command`. |

## B2: dòng bấm được, thread, sections (lõi)

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| TB-13 | 12, 14 | `tb13_rows.rs` | Bảng có dòng dạng mảng lẫn dòng dạng `{id, cells}`: `rows` giữ các ô như nhau; `More` giữ `id` của từng dòng (rỗng với dòng dạng mảng) và lệnh của `row_action`. Bảng không có `row_action`: không có lệnh. Dòng dạng `{id, cells}` có số ô khác số cột: màn hình bị từ chối như hôm nay. |
| TB-14 | 37 | `tb13_rows.rs` | `row_action` trỏ tới chương trình ngoài thư mục plugin (đường dẫn tuyệt đối lạ, hoặc có `..`): bảng đọc được, không có lệnh bấm dòng. Trỏ tới tệp trong thư mục plugin: có lệnh. |
| TB-15 | 13 | `tb13_rows.rs` | Chạy lệnh của `row_action` với stdin `{"row":"7"}`: lệnh nhận đúng nguyên văn; `id` có dấu nháy và dấu cách tới lệnh không đổi. |
| TB-16 | 15, 18, 38 | `tb16_thread.rs` | `thread` ba tin: thứ tự giữ nguyên; người gửi, giờ, nội dung đúng; nội dung có `<b>x</b>` và xuống dòng được giữ nguyên văn. Tin không có trường nào ngoài một ảnh: nhận. `messages` không phải danh sách: màn hình bị từ chối. |
| TB-17 | 19, 38 | `tb16_thread.rs` | 501 tin: còn 500, `truncated` bật. Tổng chữ 1,5 MB: các tin sau mốc 1 MB bị cắt, `truncated` bật. |
| TB-18 | 16, 25 | `tb16_thread.rs` | Ảnh `png`, `jpg`, `jpeg`, `gif`, `webp` (đuôi viết hoa cũng được) ở một thư mục ngoài thư mục plugin: nhận. Mỗi trường hợp sau làm màn hình bị từ chối, lý do nêu tin và ảnh: đường dẫn tương đối; tệp không tồn tại; là thư mục; đuôi `.exe` hoặc `.svg`; tệp 10 MB + 1 byte; chuỗi bắt đầu bằng `http://`. Tệp đúng 10 MB: nhận. |
| TB-19 | 17, 40 | `tb16_thread.rs` | Tệp kèm có `name` và `path` tuyệt đối: nhận, kể cả khi tệp không tồn tại. Chỉ có `name`: nhận, không có đường dẫn. `path` tương đối: màn hình bị từ chối. |
| TB-20 | 20, 23 | `tb20_sections.rs` | `sections` có bốn phần `table`, `list`, `text`, `thread`, mỗi phần có tiêu đề và nút riêng (một nút có ô nhập), cùng `actions` chung: mọi phần giữ đúng thân, tiêu đề, nút và `More` của riêng nó; nút chung nằm ở màn hình. Phần không có tiêu đề: nhận. |
| TB-21 | 21, 22, 25 | `tb20_sections.rs` | Phần có `view` là `sections`: màn hình bị từ chối, lý do nêu phần đó. 13 phần: bị từ chối; 12 phần: nhận. Phần có `view` lạ: bị từ chối. |
| TB-22 | 22, 41 | `tb20_sections.rs` | Hai phần bảng, một phần có 600 dòng: phần đó còn 500 dòng, phần kia nguyên vẹn, `truncated` của màn hình bật. |

## B3: ô nhập, nút đang chạy, lỗi giữ màn hình (giao diện)

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| TB-23 | 5, 35 | `plugin_tab.rs` | Màn hình có hai nút, mỗi nút hai ô: HTML có hai nhóm, mỗi nhóm chứa đúng các ô và nút của nó; ô hiện sẵn, không có hộp thoại. Nút không có ô vẫn nằm ở hàng nút như hôm nay. |
| TB-24 | 4, 30, 32 | `plugin_tab.rs` | Năm kiểu ô dựng đúng điều khiển: ô chữ một dòng, vùng chữ nhiều dòng, ô chọn (có mục "Chưa chọn" khi không có `default`; "Chưa có lựa chọn" khi `choices` rỗng), ô ngày, và ô tệp gồm nút chọn tệp, tên tệp đã chọn và nút bỏ chọn. `default` hiện sẵn trong ô. |
| TB-25 | 5, 34 | `plugin_tab.rs` | Bấm nút của một nhóm: `on_run` nhận đúng nút đó và giá trị các ô của nhóm đó, không lẫn ô của nhóm khác. Enter trong ô `text` và ô `date` gọi `on_run` của nhóm đó; Enter trong ô `multiline` thì không. |
| TB-26 | 6, 31 | `plugin_tab.rs` | Ô `required` trống, hoặc ô ngày sai dạng: bấm nút không gọi `on_run`; ô đó được đánh dấu lỗi (`aria-invalid`) kèm một dòng báo có `role="alert"`. Điền đúng rồi bấm: gọi `on_run`, dấu lỗi mất. |
| TB-27 | 10 | `plugin_tab.rs` | `Panel` đang chạy lệnh của một nút: nút đó có chữ "đang chạy" và mọi nút, mọi dòng bấm được của màn hình đều `disabled`; màn hình và chữ trong các ô vẫn hiện. Chạy xong: hết `disabled`. |
| TB-28 | 11 | `plugin_tab.rs` | Lệnh của nút lỗi: `Panel` giữ nguyên màn hình cũ, có `notice` mang lý do; HTML có màn hình cũ cùng dòng lỗi `role="alert"` phía trên; không có nút "Thử lại" toàn vùng. Lệnh mở đầu lỗi: như hôm nay (lỗi toàn vùng và "Thử lại"). Lệnh kế tiếp chạy được: `notice` mất. |
| TB-29 | 9, T14, Q5 | `plugin_tab.rs` | `Panel` gọi hàm chạy với thời hạn của nút (120 giây khi nút khai 120; 30 giây khi không khai; 30 giây cho lệnh mở đầu) và với stdin đúng dạng. Lệnh của nút chạy được: màn hình mới thay màn hình cũ, các ô về `default` của màn hình mới. |
| TB-30 | 26, 27 | `a11y.rs`, `plugin_tab.rs` | Mọi ô nhập có nhãn; nút chọn tệp và nút bỏ chọn có tên truy cập; thứ tự Tab trong một nhóm là các ô rồi tới nút. Không khóa chữ mới nào của G8 chứa "khối". |
| TB-31 | 42 | `plugin_tab.rs` | Một lần chạy cũ trả kết quả sau khi đã có lần chạy mới hơn: kết quả cũ bị bỏ, `Panel` không đổi. |

## B4: bấm dòng, thread, sections, mở tệp (giao diện)

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| TB-32 | 13, 14 | `plugin_tab.rs` | Bảng có `row_action`: dòng có `id` có một `<button>` trong ô đầu mang chữ của ô đó; bấm thì `on_run` nhận đúng `id`. Dòng không có `id`, và mọi dòng của bảng không có `row_action`: không có nút, HTML như hôm nay. |
| TB-33 | 15, 18 | `plugin_tab.rs` | `thread`: mỗi tin hiện người gửi, giờ, nội dung; nội dung `<b>x</b>` hiện thành chữ đã thoát (`&lt;b&gt;`), không thành thẻ; xuống dòng được giữ. Tin không có người gửi và giờ vẫn có khung. `thread` rỗng: hiện dòng "chưa có gì" như danh sách rỗng. |
| TB-34 | 16, 39 | `plugin_tab.rs` | Ảnh hiện bằng `<img>` có `src` bắt đầu `data:image/` và `alt` là tên tệp. Ảnh đã bị xóa sau khi đọc JSON: hiện tên tệp, không có `<img>`, không báo lỗi. |
| TB-35 | 16 | `plugin_tab.rs` | Bốn ảnh 9 MB trong một màn hình: ba ảnh đầu là `<img>`, ảnh thứ tư (vượt 30 MB) hiện tên tệp. |
| TB-36 | 20, 23 | `plugin_tab.rs` | `sections`: các phần hiện từ trên xuống đúng thứ tự, mỗi phần có tiêu đề (là tiêu đề cấp dưới tiêu đề tab) và nút riêng nằm trong phần đó; nút chung nằm sau phần cuối. Bấm nút của phần 2: `on_run` nhận đúng phần 2. |
| TB-37 | 17 | `files_dock.rs`, `files_model.rs` | `FilesOpen` với một tệp nằm trong gốc đang có: tệp mở thành tab, không thêm gốc. Với tệp ngoài mọi gốc: thư mục chứa nó thành gốc mới và được chọn, tệp mở thành tab. Gọi lần hai với cùng tệp: không thêm gốc thứ hai, không thêm tab thứ hai. |
| TB-38 | 17, 40 | `plugin_tab.rs` | Tệp kèm có `path`: là một `<button>` mang tên tệp; bấm thì yêu cầu mở khung Files được đặt với đúng đường dẫn. Tệp kèm không có `path`: chỉ là chữ. Tệp không còn lúc bấm: không đặt yêu cầu, `notice` báo lỗi, màn hình giữ nguyên. |
| TB-39 | 41 | `plugin_tab.rs` | `sections` có một phần bị cắt: đúng một dòng báo đã cắt cho cả màn hình. |
| TB-40 | 26 | `a11y.rs` | Màn hình `sections` đủ bốn kiểu, có dòng bấm được, tệp kèm và ô nhập: mọi điều khiển có tên truy cập; thứ tự Tab theo thứ tự đọc. |
| TB-41 | 36 | `plugin_tab.rs` | Bấm dòng: `Panel` gọi hàm chạy với stdin `{"row":"<id>"}` và thời hạn 30 giây. |

## B5: plugin mẫu

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| TB-42 | 28 | `tb42_sample.rs` | `plugins-mau/tab-mau` nạp được; lệnh tab của nó trả một màn hình có ít nhất một nút có ô nhập, một bảng có `row_action`; bấm dòng (chạy lệnh với `{"row":...}`) trả một màn hình `sections` có một phần `thread`. `pl27_sample.rs` (plugin `don-mau`) vẫn qua, không sửa. |

## Tay (bước 9)

| Mã | Điều | Việc | Thì |
|---|---|---|---|
| TB-M1 | 26, 28 | Cài `tab-mau`; nhập vào từng kiểu ô rồi bấm nút; bấm một dòng; mở một tệp kèm; cho một nút lỗi | Mọi phần hiện đúng và dùng được ở theme sáng, theme tối và cửa sổ 375 px |
| TB-M2 | 4, plan mục 7 | Ô ngày và ô tệp trên ứng dụng thật | Ô ngày cho chọn ngày và gửi `YYYY-MM-DD`; hộp chọn tệp mở và trả đường dẫn |
| TB-M3 | 16, plan mục 6 | Màn hình `thread` có 20 ảnh 1 MB | Ghi lại thời gian mở; giao diện không đứng |

## Đối chiếu điều với test

| Điều | Test |
|---|---|
| 1, 2, 43 | TB-01, TB-02, TB-03 |
| 3 đến 8 | TB-04 đến TB-08, TB-10, TB-23 đến TB-26 |
| 9 đến 11 | TB-09, TB-27, TB-28, TB-29 |
| 12 đến 14 | TB-13, TB-14, TB-15, TB-32, TB-41 |
| 15 đến 19 | TB-16 đến TB-19, TB-33, TB-34, TB-35, TB-38 |
| 20 đến 23 | TB-20, TB-21, TB-22, TB-36, TB-39 |
| 24, 25 | TB-12; TB-07, TB-09, TB-18, TB-21 |
| 26, 27, 28 | TB-30, TB-40, TB-M1; TB-30; TB-42 |
| 29 đến 35 | TB-07, TB-06, TB-08, TB-10, TB-24, TB-11, TB-25, TB-23 |
| 36 đến 42 | TB-41, TB-14, TB-16, TB-17, TB-34, TB-19, TB-38, TB-22, TB-39, TB-31 |
| N1 đến N4 | TB-12 và cả bộ test hiện có; TB-02; không có test riêng (xem dưới); TB-04 |

## Không có test

- **N3** (lệnh treo không làm đứng giao diện): lệnh đã chạy ngoài luồng giao diện từ G5b và G8 không đổi chỗ đó; TB-09 kiểm thời hạn dừng được lệnh. Việc giao diện không đứng xem ở TB-M3.
- **Điều 33, phần giao diện** (ô chữ bỏ phần thừa khi dán): test dựng HTML không mô phỏng được việc dán; TB-11 kiểm hàm cắt, TB-M1 thử tay.
- **Hộp chọn tệp của Windows** (điều 32): không bấm được trong test; TB-24 kiểm phần hiện tên và nút bỏ chọn, TB-M2 thử tay.
- **Câu chữ chính xác** trên giao diện: bảng này khóa nội dung phải có, không khóa cả câu. Hai nhãn "Chưa chọn" và "Chưa có lựa chọn" là ngoại lệ, khóa nguyên văn.
