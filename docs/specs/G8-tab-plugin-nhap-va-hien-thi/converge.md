# G8: Tab của plugin, ô nhập và kiểu hiển thị mới, converge (bước 9)

Trạng thái: **AI làm ngày 16/12/2026.** So code với `spec.md` (điều 1 đến 43, N1 đến N4) và bấm thử trên ứng dụng debug dựng từ nhánh `feat/g8-buoc-9-converge`, plugin mẫu `plugins-mau/tab-mau` cài vào một hồ sơ thử riêng.

"Đạt (test)" nghĩa là có test tự động kiểm và test đó xanh. "Đã thấy" nghĩa là AI nhìn thấy trên ứng dụng thật, qua ảnh chụp cửa sổ. Hai cột này độc lập: một điều có test mà chưa thấy trên ứng dụng thì ghi rõ.

## Code đã gộp

| Việc | PR | Test |
|---|---|---|
| B1 lõi: stdin, cài đặt, ô nhập | #433 | TB-01 đến TB-12 |
| B2 lõi: dòng có id, `thread`, `sections` | #437 | TB-13 đến TB-22 |
| B3 giao diện: ô nhập, nút đang chạy, lỗi giữ màn hình | #440 | TB-23 đến TB-31 |
| B4 giao diện: bấm dòng, vẽ `thread` và `sections`, mở tệp kèm | #443 | TB-32 đến TB-41 |
| B5 plugin mẫu `tab-mau`, tài liệu JSON | #445 | TB-42 |

## Lỗi tìm ra khi bấm thử, đã sửa trong PR này

- **Tiêu đề tab biến mất khi màn hình dài hơn vùng hiển thị.** Vùng tab là một cột cuộn được; tiêu đề (`<h2>` có `truncate`, tức ẩn phần tràn) bị ép chiều cao về 0 khi nội dung dài. Khung bảng (cuộn ngang) có cùng nguy cơ. Sửa: thêm `shrink-0` cho cả hai, kèm test `g8_the_title_and_the_table_card_are_not_squeezed_by_a_long_screen`. Sau khi sửa đã thấy tiêu đề hiện lại trên ứng dụng (ảnh `sang-2-sections-thread.jpg`). Ảnh `toi-2`, `toi-4`, `toi-5` chụp **trước** khi sửa nên không có tiêu đề.

## Các điều của spec

| Điều | Nội dung | Test | Trên ứng dụng |
|---|---|---|---|
| 1, 2, 43 | Lệnh tab nhận cài đặt của plugin; bí mật thành `***` | Đạt (TB-01 đến TB-03) | Chưa thấy: plugin mẫu không có cài đặt |
| 3, 4, 8 | Nút khai `inputs`, năm kiểu ô, `choice` từ JSON | Đạt (TB-05, TB-06, TB-24) | Đã thấy ô chữ, ô chọn, ô ngày, ô nhiều dòng, ô tệp hiện đúng. **Chưa** chọn một mục của ô chọn, chưa mở hộp chọn ngày |
| 5, 35 | Ô luôn hiện cạnh nút, mỗi nút một nhóm | Đạt (TB-23) | Đã thấy |
| 6, 31 | Ô bắt buộc trống hoặc ngày sai: không chạy, báo tại ô | Đạt (TB-08, TB-10, TB-26) | Đã thấy với ô bắt buộc ("Cần nhập ô này."); gõ vào thì dòng báo mất. Ngày sai: chưa thấy |
| 7, 24 | Nút không có ô và ba kiểu cũ chạy như trước | Đạt (TB-04, TB-12, `pl15_tab`, `pl27_sample`, các test `pl23`) | Đã thấy nút "Hiện tất cả", "Quay lại danh sách" |
| 9, 36 | `timeout_s` 1 đến 600, mặc định 30 giây; bấm dòng 30 giây | Đạt (TB-09, TB-29, TB-41) | Chưa thấy (không chờ lệnh quá hạn) |
| 10 | Lệnh đang chạy: nút hiện "đang chạy", mọi nút khóa, màn hình còn | Đạt (TB-27) | Đã thấy: "Tìm (đang chạy)", "Gửi (đang chạy)", các ô và nút mờ đi |
| 11 | Lệnh lỗi: màn hình và chữ đã nhập giữ nguyên, có dòng báo | Đạt (TB-28) | Đã thấy: đổi tên script của plugin rồi bấm "Quay lại danh sách", dòng báo hiện phía trên, màn hình cũ còn (ảnh `toi-5`) |
| 12, 13, 14, 37 | `row_action`, dòng bấm được, dòng không có `id` | Đạt (TB-13 đến TB-15, TB-32, TB-41) | Đã thấy: bấm nút trong ô đầu của dòng thì ra màn hình của đơn đó. **Chưa** bấm bằng chuột vào chỗ khác của dòng; chưa thử phím |
| 15, 18, 38 | `thread`, chữ thuần, trường vắng | Đạt (TB-16, TB-33) | Đã thấy: `<b>thẻ</b>` hiện nguyên văn; tin vừa gửi có `<i>` cũng hiện nguyên văn |
| 16, 39 | Ảnh trên máy, 10 MB mỗi ảnh, 30 MB mỗi màn hình, ảnh mất hiện tên | Đạt (TB-18, TB-34, TB-35) | Đã thấy một ảnh nhỏ hiện đúng. Giới hạn và ảnh mất: chỉ có test |
| 17, 40 | Tệp kèm mở thành tab trong khung Files; ngoài mọi gốc thì thêm gốc; tệp mất báo tại chỗ | Đạt (TB-19, TB-37, TB-38) | Đã thấy: bấm `plugin.toml` thì khung Files mở tab của tệp đó (ảnh `toi-2`); tệp chỉ có tên hiện là chữ. **Chưa thấy** trường hợp thêm gốc mới (tệp mẫu nằm dưới gốc dữ liệu) và trường hợp tệp đã mất |
| 19, 22, 41 | Cắt 500 tin, 1 MB, 12 phần; một dòng báo đã cắt | Đạt (TB-17, TB-21, TB-22, TB-39) | Chưa thấy (mẫu không đủ dài) |
| 20, 21, 23 | `sections`, không lồng, nút chung ở cuối | Đạt (TB-20, TB-21, TB-36) | Đã thấy ba phần có tiêu đề, nút "Gửi" trong phần "Trao đổi", nút chung ở cuối |
| 25 | JSON sai bị từ chối, nêu đúng chỗ | Đạt (TB-07, TB-09, TB-18, TB-19, TB-21) | Chưa thấy |
| 26 | Bàn phím, tên truy cập, hai theme, 375 px | Đạt phần tên và thứ tự (TB-30, TB-40) | Đã thấy theme tối và sáng ở cửa sổ rộng; 375 px: bảng ở cả hai theme, màn hình nhiều phần ở theme sáng. **Chưa** thử phím Tab, Enter trên ứng dụng |
| 27 | Chữ dùng "module" | Đạt (TB-30) | Không có chữ mới nào nói về thứ trên canvas |
| 28 | Plugin mẫu `tab-mau` | Đạt (TB-42) | Đã cài bằng `ahw plugin install` và dùng để bấm thử |
| 29, 30, 32, 33 | Tên ô trùng, quá 20 ô, `default` sai, cắt 100 000 ký tự | Đạt (TB-06, TB-07, TB-11) | Chưa thấy |
| 34 | Enter trong ô một dòng và ô ngày gửi nhóm | Chỉ kiểm cấu trúc (TB-25: ô nằm trong `<form>`, nút `type="submit"`) | **Chưa thấy** |
| 42 | Kết quả của lần chạy cũ bị bỏ | Đạt (TB-31) | Chưa thấy |
| Q5 | Màn hình mới thì ô về mặc định | Đạt một phần (TB-29 kiểm `shown` đổi) | Đã thấy: gửi tin xong ô "Nội dung" trống lại; tìm "beta" xong ô tìm còn "beta" vì plugin mẫu đặt nó làm mặc định |
| N1 | Không thêm trường vào kiểu đã khóa | Đạt: mọi test đã khóa biên dịch và qua, không sửa | |
| N2 | Bí mật không lộ | Đạt (TB-02, TB-03) | Chưa thấy |
| N3 | Không tải ảnh từ mạng | Đạt theo cách làm: ảnh chỉ đọc từ đường dẫn tuyệt đối trên máy | |
| N4 | Chữ người dùng chỉ đi qua stdin | Đạt (TB-04, TB-25, TB-29) | |

## Lệch và nợ

- **TB-33:** bảng test ghi chữ đã thoát là `&lt;b&gt;`; bộ dựng HTML trong test viết `&#60;b&#62;`. Test nhận cả hai, vẫn kiểm không có thẻ `<b>`.
- **Điều 28:** plugin mẫu viết bằng Node.js (máy phát triển không có Python); TB-42 cần `node` trên PATH. CI có Node (PR #445 xanh).
- **Điều 34 (Enter)** và phím Tab chưa được thử trên ứng dụng; test chỉ kiểm cấu trúc HTML.
- **Hộp chọn tệp của hệ thống** (ô kiểu `file`) và nút "Bỏ chọn" chưa bấm thử: công cụ điều khiển ứng dụng ở nền không mở được hộp thoại của hệ thống.
- **Ảnh được đọc lại mỗi lần phần thân vẽ lại** (`shortcut:` trong `ahw-app/src/plugin_tab.rs`). Chưa đo với màn hình gần 30 MB ảnh.
- **Ô ngày hiện `mm/dd/yyyy`** vì WebView chạy với ngôn ngữ `en-US`; giá trị gửi đi vẫn là `YYYY-MM-DD`. Cài đặt "định dạng ngày" của ứng dụng không áp cho ô này.
- **Chỗ nối `FilesOpen` trong `main.rs`** không có test tự động; đã thấy chạy đúng một lần trên ứng dụng.
- `cargo test --workspace` chưa chạy trọn trên máy phát triển trong suốt G8 (thiếu bộ nhớ khi nhiều phiên cùng build); mỗi PR dựa vào CI.
- Test `qa_lowering_concurrency_applies_to_new_takes` (đã biết là chập chờn) hỏng ở lần chạy đầu của CI trên #440 và #443, qua ở lần chạy lại. Chưa tìm nguyên nhân.

## Ảnh (`shots/`)

| Tệp | Cho thấy |
|---|---|
| `toi-1-bang-va-o-nhap.jpg` | Theme tối: bảng bấm được dòng, nhóm ô của nút "Tìm" |
| `toi-2-sections-thread-files.jpg` | Màn hình nhiều phần, luồng tin có ảnh và tệp kèm; khung Files mở `plugin.toml` |
| `toi-3-o-bat-buoc.jpg` | Ô bắt buộc trống: dòng báo tại ô |
| `toi-4-da-gui.jpg` | Tin vừa gửi hiện trong màn hình mới, ô nhập trống lại |
| `toi-5-loi-giu-man-hinh.jpg` | Lệnh lỗi: dòng báo phía trên, màn hình cũ còn |
| `sang-1-bang-va-o-nhap.jpg`, `sang-2-sections-thread.jpg` | Theme sáng (sau khi sửa lỗi tiêu đề) |
| `sang-375-1-bang.jpg`, `sang-375-2-sections.jpg` | Cửa sổ 375 px, theme sáng |
| `toi-375-1-bang.jpg` | Cửa sổ 375 px, theme tối |
