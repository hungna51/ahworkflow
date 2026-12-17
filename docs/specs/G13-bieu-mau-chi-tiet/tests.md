# G13: Bộ test (bước 7)

Trạng thái: **đã duyệt và khóa (PO, 17/12/2026). PO chọn (a): giữ nút "Sửa đơn".** Sau khi khóa: viết test từ bảng này trước, thấy đỏ, rồi mới viết code. **Không sửa bảng này và không sửa test đã khóa để cho code qua.** Mọi test đã khóa trước G13 (G8 của AHW; `i_gd_*`, `i_tl`, `i_ghi` của plugin) giữ nguyên, trừ phần PO cho ở mục "Quyết định cần PO".

Quy ước:

- Cột "Điều" là số điều trong `spec.md` (1 đến 32) hoặc `N1` đến `N5`.
- Test lõi AHW nằm trong `crates/ahw-core/tests/g13_form.rs`.
- Test giao diện AHW nằm trong `crates/ahw-app/src/plugin_form.rs`, `plugin_tab.rs` và `a11y.rs`; HTML dựng bằng `dioxus_ssr` như G8.
- Test plugin dùng server Graph/SharePoint giả (như `i_tl`), dữ liệu tự đặt. Không chép dữ liệu tenant thật (N5).

## Quyết định cần PO (khi duyệt bảng này)

- **Nút "Sửa đơn" (soát lệch số 4 ở `tasks.md`).** Đề xuất (a): **giữ nút "Sửa đơn"** ở cuối màn chi tiết; không sửa test khóa `i_gd_02`, `i_gd_02b`, `i_gd_02c`. Điều 24 khi đó chỉ bỏ khung chữ "Thông tin & Sửa đơn" và bảng "Cột của đơn". BM-93 viết theo (a).

## A1: lõi AHW (`g13_form.rs`)

| Mã | Điều | Cho thấy |
|---|---|---|
| BM-01 | 1, 2 | Màn hình `"view":"form"` có `header`, 2 mục, đủ 10 kiểu ô (`text`, `multiline`, `number`, `date`, `datetime`, `choice`, `multichoice`, `person`, `link`, `files`) đọc thành `TabBody::Form` với đúng tên, nhãn, kiểu, giá trị, lựa chọn, màu |
| BM-02 | 1 | `form` dùng được làm một khung trong `sections`, cạnh `thread` và `table` |
| BM-03 | 2 | Không khai `editable` thì là `false`; không khai `placeholder` thì là "Nhập giá trị"; không khai `icon` thì là biểu tượng mặc định của kiểu |
| BM-04 | 15 | Mỗi lỗi sau làm màn hình bị từ chối và thông báo nêu tên ô: thiếu `name`; `name` trùng; `kind` lạ; `value` sai kiểu (chữ cho `number`, ngày sai dạng cho `date`, `datetime`); màu không phải `#rrggbb` |
| BM-05 | bước 2 câu 3, 30 | `header.link` bắt đầu bằng `https://` thì nhận; `http://` hoặc `file:` thì màn hình bị từ chối |
| BM-06 | 14 | 25 mục, 250 ô, 300 lựa chọn: giữ 20 mục, 200 ô, 200 lựa chọn mỗi ô; `truncated` bật |
| BM-07 | 16 | Giá trị bí mật của plugin nằm trong `label`, `value`, lựa chọn và `header.title`: thành `***` ở mọi chỗ |
| BM-08 | 11, 12 | `save.command` và `open.command` ra ngoài thư mục plugin và `PATH` thì bị từ chối, như nút của G8 |
| BM-09 | 27 | `required: true` được đọc. Không khai thì là `false` |
| BM-10 | 31 | Biểu mẫu không có `save` mà có ô `editable: true`: đọc được, mọi ô coi như không sửa được |
| BM-11 | N1 | Màn hình `table`, `list`, `text`, `thread`, `sections` cũ đọc y như trước. Toàn bộ test G8 xanh |
| BM-12 | 25 | `datetime` nhận `2026-12-17T09:30`; nhận `null` là ô trống |

## A2: giao diện chỉ xem

| Mã | Điều | Cho thấy |
|---|---|---|
| BM-20 | 3 | Có `header`: dải đầu có `subtitle` và `title`, nền là `color`. Không có `color` thì nền là biến màu nhấn của theme |
| BM-21 | 4 | Lưới dùng lớp container query cho 1, 2, 3 cột; không có chiều rộng cố định bằng px |
| BM-22 | 5 | Ô `multiline` và `files` có lớp chiếm cả hàng |
| BM-23 | 6 | `choice` và `multichoice` hiện mỗi giá trị là một nhãn với nền đúng `color` của lựa chọn. Giá trị không có trong `choices` hiện nhãn màu trung tính |
| BM-24 | 7 | `pill_colors`: nền tối thì chữ sáng; nền sáng thì chữ tối; tương phản chữ/nền ≥ 4,5. Nền gần `--surface` của theme (tương phản < 1,5) thì có viền. Kiểm ở cả hai theme |
| BM-25 | 6 | `person` hiện chữ cái đầu và tên của mỗi người |
| BM-26 | 6, 25 | `date` và `datetime` hiện theo định dạng ngày đã cài trong ứng dụng; `multiline` giữ xuống dòng |
| BM-27 | 6 | `link` hiện chữ bấm được, mở bằng trình duyệt mặc định; `files` hiện danh sách tên tệp |
| BM-28 | 6 | Ô trống hiện `placeholder` bằng lớp chữ mờ |
| BM-29 | 8 | Nhãn dài có lớp cắt "…" và `title` chứa đủ chữ |
| BM-30 | bước 2 câu 3 | Có `header.link` thì có nút "Sao chép liên kết", có tên truy cập. Không có thì không có nút |
| BM-31 | N2, N3 | Mọi nút và ô có tên truy cập (`a11y::assert_controls_named`). Biến màu mới có cho cả hai theme. `app.css` dựng lại khớp |

## A3: sửa, lưu, mở tệp

| Mã | Điều | Cho thấy |
|---|---|---|
| BM-40 | 9 | Bấm ô `editable` thì ô đó thành ô nhập đúng kiểu: `text`, `multiline`, `number`, `date`, `datetime` (ô ngày cộng ô giờ), `choice` (chọn một), `multichoice` (hộp chọn), `person` (ô lọc cộng danh sách). Ô không `editable`, `link` và `files` không mở được |
| BM-41 | 10 | Có ô sửa được thì có nút "Sửa tất cả"; bấm thì mọi ô sửa được mở cùng lúc |
| BM-42 | 31 | Không có `save` thì không có "Sửa tất cả", bấm ô không mở được |
| BM-43 | 11 | Có ô đang mở thì có nút Lưu và Hủy. Chưa đổi giá trị nào thì Lưu bị khóa |
| BM-44 | 11 | Đổi 2 trong 5 ô rồi Lưu: lệnh `save.command` chạy với stdin `{"inputs":{…}}` chỉ gồm 2 ô đó. `multichoice` và `person` gửi mảng |
| BM-45 | 26 | Làm trống một ô có giá trị rồi Lưu: stdin gửi `null` cho ô đó |
| BM-46 | 27 | Ô `required` để trống: Lưu bị chặn, lời báo hiện ngay tại ô, không chạy lệnh. Nhãn ô có `*` |
| BM-47 | 11 | Trong lúc lệnh Lưu chạy: biểu mẫu còn, các nút bị khóa (G8 điều 10) |
| BM-48 | 11 | Lệnh Lưu thành công: màn hình nó trả về thay biểu mẫu |
| BM-49 | 11 | Lệnh Lưu lỗi: biểu mẫu giữ đúng giá trị đang sửa, lỗi hiện tại chỗ; bấm Lưu lại thì gửi lại đúng các giá trị đó |
| BM-50 | 11 | Hủy: mọi ô về giá trị ban đầu, đóng hết ô đang mở |
| BM-51 | 11, N2 | Esc là Hủy, Ctrl+Enter là Lưu. Tab đi qua các ô sửa được và các nút. Enter hoặc Space mở ô đang chọn |
| BM-52 | 12 | Bấm một tệp của ô `files` có `open`: chạy lệnh `open.command` với stdin `{"file":"<value>"}`. Kết quả có đường dẫn thì mở trong khung Files (G8 điều 40) |
| BM-53 | 13 | Rời tab khi đang sửa rồi quay lại: không còn ô nào đang mở, giá trị là của màn hình mới |

## B1: plugin đọc định dạng SharePoint (`teams-graph/tests/bieu_mau.rs`)

| Mã | Điều | Cho thấy |
|---|---|---|
| BM-60 | 18 | Có `ClientFormCustomFormatter`: các mục và thứ tự ô theo `bodyJSONFormatter.sections`; tên hiển thị được đổi thành tên trong của cột |
| BM-61 | 18 | Tên hiển thị trong mục không khớp cột nào thì bỏ ô đó, không lỗi |
| BM-62 | 18 | Không có định dạng biểu mẫu: một mục gồm mọi cột không ẩn và không phải cột hệ thống chỉ đọc, theo thứ tự REST trả |
| BM-63 | 18, 32 | Đầu biểu mẫu: màu nền lấy từ `style.background-color`; chữ nhỏ thành `subtitle`; biểu thức `='No. ' + [$Title]` thành `title` với giá trị của đơn; `img` bị bỏ |
| BM-64 | 32 | Biểu thức nhắc cột trống thì phần đó thành chuỗi rỗng. `title` trống thì dùng Title; Title trống thì dùng mã mục. Biểu thức dạng lạ (`if`, hàm) thì bỏ phần tử đó, không lỗi |
| BM-65 | 19 | `Choice` dùng mẫu `BgColorChoicePill`: mỗi giá trị nhận màu từ bảng `sp-css-backgroundColor-Bg<Tên>`. `MultiChoice` (`forEach`, `[$__INTERNAL__]`) cũng vậy |
| BM-66 | 19 | Lớp màu lạ, hoặc cột không có `CustomFormatter`: màu trung tính |
| BM-67 | 19 | Cột người có `style.background-color` dạng `#hex` ở phần tử gốc: dùng làm màu thẻ người |
| BM-68 | 20, 25 | Kiểu cột thành kiểu ô: `Text` → `text`, `Note` → `multiline`, `Number` → `number`, `DateTime` chỉ ngày → `date`, `DateTime` có giờ → `datetime`, `Choice` → `choice`, `MultiChoice` → `multichoice`, `User` và `UserMulti` → `person`, `URL` → `link` |
| BM-69 | 28 | Cột `Note` có `RichText`: HTML thành chữ thường (bỏ thẻ, `<br>` và `</p>` thành xuống dòng, thực thể HTML được giải mã), ô không sửa được |
| BM-70 | N4 | Gọi đọc định dạng hai lần trong 10 phút: server giả nhận REST đúng một lần. Sau 10 phút (đồng hồ giả): đọc lại |
| BM-71 | N4 | Sau khi gọi hàm xóa nhớ của danh sách: lần đọc kế tiếp gọi lại REST |

## B2: màn chi tiết đơn (`teams-plugin/tests/i_bm.rs`)

| Mã | Điều | Cho thấy |
|---|---|---|
| BM-80 | 17 | Mở chi tiết một đơn: khung đầu tiên của `sections` là `form`; khung tệp và chuỗi tin vẫn ở dưới |
| BM-81 | 18, 20 | Ô trong biểu mẫu khớp mục, thứ tự và kiểu theo định dạng trên server giả; giá trị là của đơn |
| BM-82 | 19 | Ô lựa chọn mang `color` đúng theo định dạng cột |
| BM-83 | 21 | Tài khoản có quyền sửa: ô của cột không chỉ đọc có `editable: true`; cột chỉ đọc là `false` |
| BM-84 | 21 | Tài khoản không có quyền sửa, hoặc đọc quyền lỗi: mọi ô `editable: false`; màn hình có dòng nêu lý do |
| BM-85 | 21 | Lựa chọn của ô người là thành viên của nhóm (cùng nguồn với "Tag người") |
| BM-86 | 27 | Cột bắt buộc trên SharePoint thành ô `required: true` |
| BM-87 | bước 2 câu 3, 30 | `header.link` là `<list_url>/DispForm.aspx?ID=<id>` |
| BM-88 | 22, 29 | `tab chi-tiet luu`: gửi PATCH chỉ gồm các cột có trong `inputs`, ghi nhãn tài khoản như "Sửa đơn"; ô người gửi `LookupId`; nhiều lựa chọn gửi mảng |
| BM-89 | 26 | `luu` với giá trị `null`: cột được ghi trống |
| BM-90 | 22, N4 | Sau `luu` thành công: màn hình trả về là chi tiết dựng lại từ SharePoint (server giả nhận lại GET mục, định dạng đọc lại không qua bộ nhớ đệm) |
| BM-91 | 22 | `luu` bị SharePoint từ chối (400): lệnh thoát lỗi kèm thông báo của SharePoint; không ghi gì khác |
| BM-92 | 23 | `tab chi-tiet mo-tep` với một tệp: tải về thư mục tải tệp rồi trả đường dẫn. Lần thứ hai với tệp đó: không tải lại |
| BM-93 | 24 | Không còn khung chữ "Thông tin & Sửa đơn" và bảng "Cột của đơn". Nút "Sửa đơn" còn (quyết định (a)). `i_gd_02`, `i_gd_02b`, `i_gd_02c` xanh, không sửa |
| BM-94 | N4 | Bấm "Làm mới" ở màn chi tiết: định dạng được đọc lại, không qua bộ nhớ đệm |
| BM-95 | N5 | `node tools/scan-private.mjs` sạch; dữ liệu test chỉ dùng tên, host và id tự đặt |

## Thử tay (bước 9)

| Mã | Điều | Làm | Thấy |
|---|---|---|---|
| BM-M1 | 17 đến 19 | Mở chi tiết một đơn thật trên tenant thật | Đầu biểu mẫu, mục, thứ tự ô, màu nhãn giống ô xem mục trên Teams |
| BM-M2 | N3 | Như BM-M1 ở theme sáng, theme tối, cửa sổ 375 px | Không cuộn ngang, chữ trên nhãn đọc được, 1 cột ở 375 px |
| BM-M3 | 9 đến 11, 22 | Sửa 2 ô (một lựa chọn, một người) rồi Lưu | Teams và Lists thấy giá trị mới; người ghi là tài khoản đang chọn |
| BM-M4 | 26, 27 | Làm trống một ô thường, rồi một ô bắt buộc | Ô thường lưu trống được; ô bắt buộc bị chặn và có lời báo |
| BM-M5 | N2 | Chỉ dùng bàn phím: mở ô, sửa, Ctrl+Enter, Esc | Làm được hết, thấy vòng focus |
| BM-M6 | N4 | Đơn có 30 cột, 20 tệp: đo thời gian mở chi tiết, so với bản trước G13 | Chậm hơn không quá 1 giây |
