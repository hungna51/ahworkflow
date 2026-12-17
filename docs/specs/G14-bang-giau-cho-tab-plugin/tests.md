# G14: Bộ test (bước 7)

Trạng thái: **đã duyệt và khóa (PO, 17/12/2026). PO đồng ý cả 5 đề xuất ở mục "Quyết định cần PO".** Sau khi khóa: viết test từ bảng này trước, thấy đỏ, rồi mới viết code. **Không sửa bảng này và không sửa test đã khóa để cho code qua.** Mọi test đã khóa trước G14 (G8, G13 của AHW; `i_cx_*`, `i_gd_*`, `i_kh`, `i_tk`, `i_tl`, `i_ghi` của plugin) giữ nguyên, trừ phần PO cho ở mục "Quyết định cần PO".

Quy ước:

- Cột "Điều" là số điều trong `spec.md` (1 đến 21) hoặc `N1` đến `N4`.
- Test lõi AHW nằm trong `crates/ahw-core/tests/g14_rich_table.rs`.
- Test giao diện AHW nằm trong `crates/ahw-app/src/plugin_table.rs` (và `a11y.rs`); HTML dựng bằng `dioxus_ssr` như G8 và G13.
- Test bộ tính biểu thức nằm trong `crates/teams-graph/tests/bieu_thuc.rs`; test tab Đơn nằm trong `crates/teams-plugin/tests/i_bg.rs`, dùng server Graph/SharePoint giả (như `i_cx`), dữ liệu tự đặt. Không chép dữ liệu tenant thật; tên người, mã đơn, trạng thái đều do test tự đặt.
- Test dùng ngày cố định (ví dụ năm 2000 và 2099) hoặc đồng hồ tiêm được, không phụ thuộc ngày chạy.

## Quyết định cần PO (đã đồng ý cả 5)

1. **Sửa 3 test khóa và 2 test đơn vị của plugin (`tasks.md`, lệch 5).** Đề xuất, giữ nguyên ý nghĩa từng test:
   - `crates/teams-plugin/tests/i_cx.rs`, hàm `cells()` (dòng 133 đến 140): đọc ô là chuỗi, hoặc `{text}`, hoặc `{pills}` / `{people}` thì nối các nhãn bằng ", ". Nhờ vậy `i_cx_02` (dòng 207) và `i_cx_04` (dòng 250 đến 259) **không cần sửa dòng nào** ngoài hàm này.
   - `i_cx_03` (dòng 217 đến 240): nhận dòng nhóm bằng khóa `group` thay vì "không có `id`" (dòng 229); đọc `label`, `count`, `level` thay cho chữ có "(2)", "(1)", "(Trống)" (dòng 231 đến 234); dòng 238 đổi `r[0].get("id").is_none()` thành `r[0].get("group").is_some()`. Vẫn kiểm: 3 nhóm, đúng số đếm, dòng nhóm đứng trước đơn của nó, một nhóm trống.
   - `crates/teams-graph/src/che_do_xem.rs`: test `a_group_uses_the_size_and_text_sharepoint_sends` (dòng 731) kiểm `Dong::Nhom { label: "28/09/2026", count: 7, level: 1 }` thay cho chữ "▼ 28/09/2026 (7)"; test `the_title_column_is_read_from_title` và `a_long_multi_line_cell_becomes_one_short_line` (dòng 702, 715) đổi kiểu `o` theo `Dong::Don` mới nếu kiểu ô đổi. Chữ "▼" bỏ khỏi `dung_bang` (dòng 671).
   - Chỉ sửa sau khi PO đồng ý, và chỉ ở những dòng nêu trên (B2).
2. **Dòng nhóm có `color`** (lệch 6): đề xuất bỏ qua, không từ chối (BG-14).
3. **Ô quá 20 nhãn** (BG-12): đề xuất ghi số bị bỏ ở ô, **không** bật cờ `truncated` của màn hình (cờ đó dành cho dòng, mục, chữ bị cắt).
4. **Ngày** (BG-51): `Date()` lấy phần ngày của chuỗi như SharePoint gửi (`2026-12-17T00:00:00Z` là ngày 17), không đổi múi giờ, để cột ngày không nhảy sang hôm trước. `@now` là giờ của máy (checklist 4).
5. **Nhãn không có màu** (BG-60): plugin không gửi `color`; AHW vẽ nhãn màu trung tính như ở biểu mẫu (G13 BM-23).

## A1: lõi AHW (`g14_rich_table.rs`)

| Mã | Điều | Cho thấy |
|---|---|---|
| BG-01 | 1 | Một dòng có đủ bốn dạng ô: chuỗi, `{"text"}`, `{"pills": [...]}`, `{"people": [...]}`. `More.cells` giữ đúng loại, nhãn và màu; `rows` giữ chữ trơn (nhãn nối bằng ", "). `{"pills": []}` là ô trống |
| BG-02 | 1, 2, 3 | Bảng trộn ba dạng dòng: mảng ô trần, `{id, cells, color}`, `{group}`. Cả ba đọc được cùng nhau; `rows`, `row_ids`, `cells`, `row_color`, `group` đều có đúng một phần tử cho mỗi dòng |
| BG-03 | 1 | `color` của nhãn và người có thể vắng: đọc thành không màu. Có thì dạng `#rrggbb` (chữ hoa hay thường đều nhận) |
| BG-04 | 2 | `color` của dòng `#rrggbb` đọc vào `row_color`; dòng không khai thì không màu |
| BG-05 | 3 | Dòng nhóm `{"group": {"label": "A", "count": 7, "level": 1}}` đọc thành `GroupRow { label, count, level }`. `rows` có chữ `["A (7)", "", ...]` đủ số cột |
| BG-06 | 3, 12 | Dòng nhóm không có `id` (`row_ids` rỗng ở dòng đó) |
| BG-07 | 3, 16 | Dòng nhóm có `cells` hoặc `id` thì cả màn hình bị từ chối, thông báo nêu số dòng |
| BG-08 | 3, 16 | Dòng nhóm thiếu `label`, thiếu hoặc âm `count`, `level` khác 1 và 2 (0, 3, chữ) bị từ chối, nêu số dòng và tên trường |
| BG-09 | 16 | Ô có kiểu lạ (`{"icon": ...}`, hai khóa cùng lúc như `{"text", "pills"}`) bị từ chối, thông báo nêu **dòng và cột** (ví dụ "row 2, column 3") |
| BG-10 | 16 | Màu sai dạng (`red`, `#fff`, `#GGGGGG`, `#12345678`, số) ở nhãn, người và dòng đều bị từ chối, nêu dòng và cột |
| BG-11 | 16 | Số ô khác số cột bị từ chối như G8; dòng nhóm không bị kiểm số ô |
| BG-12 | 14 | Ô có 25 nhãn giữ 20, ghi `hidden = 5`; ô có 25 người cũng vậy; ô 20 nhãn thì `hidden = 0`. Cờ `truncated` của màn hình không bật vì lý do này |
| BG-13 | 14 | Chữ trơn trong `rows` của ô bị cắt chỉ có 20 nhãn đầu, không có 5 nhãn bỏ |
| BG-14 | 3 (lệch 6) | Dòng nhóm có `color`: bỏ qua (`row_color` ở dòng đó không màu), màn hình không bị từ chối |
| BG-15 | 5, N1 | Bảng cũ (ô là chuỗi, không `color`, không nhóm) đọc ra đúng như trước: `More.cells`, `row_color`, `group` đều rỗng |
| BG-16 | 16 | Giá trị bí mật của plugin nằm trong nhãn, tên người, nhãn nhóm: thành `***` ở `cells`, `rows` và `group` |
| BG-17 | 15 | 600 dòng gồm 3 dòng nhóm: giữ đúng 500 dòng tính cả dòng nhóm, `truncated` bật; `rows`, `row_ids`, `cells`, `row_color`, `group` cùng độ dài 500 |
| BG-18 | N1 | `More::default()` có ba danh sách mới rỗng. Toàn bộ test G8 (`pl15`, `tb*`) và G13 (`g13_form`) của AHW xanh không sửa |
| BG-19 | 1 đến 3 | Bảng giàu dùng làm một khung trong `sections`, cạnh `thread` và `text`: dữ liệu giàu của khung nào theo khung đó, không lẫn |

## A2: giao diện (`plugin_table.rs`)

| Mã | Điều | Cho thấy |
|---|---|---|
| BG-20 | 6 | Tiêu đề cột có lớp chữ nhỏ (`text-xs`), in hoa (`uppercase`), màu mờ (`--text-muted`), không xuống dòng và cắt "…"; `title` giữ tên đủ |
| BG-21 | 7 | Ô dòng dữ liệu có `whitespace-nowrap` và `truncate`; `title` là chữ đủ; không có lớp cho phép xuống dòng |
| BG-22 | 8 | Nhãn trong bảng và nhãn trong biểu mẫu (G13) cùng một hàm `pill()`: cùng nhãn, cùng màu thì HTML của hai nhãn giống nhau |
| BG-23 | 8 | Thẻ người có chấm tròn màu trước tên. Không có `color` thì chấm màu trung tính. Chấm không là chữ cái đầu |
| BG-24 | 8 | Màu chữ nhãn do `pill_colors` quyết định như G13 (BM-24): nền tối thì chữ sáng; nền gần `--surface` thì có viền; kiểm ở cả hai theme trên nhãn trong bảng |
| BG-25 | 14 | Ô có `hidden = 5` hiện thêm "+5" có `title` đủ nghĩa; `hidden = 0` thì không có |
| BG-26 | 9 | Dòng có `color` có nền `color-mix(in srgb, <màu> 35%, var(--surface))` (hoặc tỉ lệ hạ ở BG-27); dòng không có `color` không có nền riêng |
| BG-27 | 9 | `row_tint_ok`: với bộ 16 màu (gồm `#000000`, `#ffffff`, `#ff0000`, `#0000ff`, `#ffff00` và 11 màu pastel hay đậm do test tự đặt) và mỗi theme, màu pha thực sự (theo đúng công thức `color-mix` với `--surface` của theme đó) cho chữ thường (`--text`) tương phản ≥ 4,5; nếu 35% không đạt thì 20% phải đạt |
| BG-28 | 9 | HTML của dòng mang tỉ lệ pha của từng theme (hai biến CSS), nên mỗi theme tự đạt BG-27 |
| BG-29 | 10 | Dòng nhóm là một `td` có `colspan` bằng số cột, nền `--surface-2`, có mũi tên ▾, nhãn nhóm và số đếm trong huy hiệu `rounded-full` |
| BG-30 | 10 | Nhóm cấp 2 có thụt vào (`pl-6`); cấp 1 không |
| BG-31 | 11 | Lúc đầu mọi nhóm mở: mọi dòng dữ liệu có mặt, mọi nút nhóm `aria-expanded="true"` |
| BG-32 | 11 | Thu một nhóm: dòng của nhóm đó không còn trong HTML, mũi tên ▸, `aria-expanded="false"`; nhóm khác không đổi |
| BG-33 | 11 | Thu nhóm cấp 1: ẩn cả nhóm cấp 2 bên trong và dòng của chúng; thu nhóm cấp 2: chỉ ẩn dòng của nó. Nhóm cấp 1 kế tiếp không bị ảnh hưởng. Dựng lại màn hình thì mọi nhóm mở (tạo lại trạng thái) |
| BG-34 | 12, N2 | Bấm dòng dữ liệu có `id`: chạy `Target::Row(id)` như G8; bàn phím đi qua nút ở ô đầu như G8, không có `tabindex` trên `tr`. Dòng nhóm không có `data-row`; bấm không chạy lệnh nào |
| BG-35 | 11, N2 | Dòng nhóm có một `button` kiểu `button`, `aria-expanded`, tên truy cập là nhãn nhóm và số đếm; mọi nút và ô của bảng giàu qua `a11y::assert_controls_named`. Không có phần tử bấm được nào không có tên |
| BG-36 | 13, N3 | Khung bảng có `overflow-x-auto` và `max-w-full`, nên trang không cuộn ngang. Ô đầu của mỗi dòng dữ liệu có `sticky left-0` và nền đặc: bằng đúng nền của dòng đó (cùng chuỗi `color-mix` nếu có `color`, `var(--surface)` nếu không), không trong suốt. Ô dòng nhóm không sticky |
| BG-37 | N3 | Biến CSS và lớp mới có đủ cho hai theme; `node tools/app-css/build.mjs --check` xanh |
| BG-38 | N1, 5 | Màn hình không có phần giàu (cả ba danh sách rỗng) vẽ qua đường cũ: HTML giống từng chữ với trước G14 (so với kết quả dựng của test G8 đã khóa) |
| BG-39 | N4 | 500 dòng, mỗi dòng 3 ô nhãn và 1 ô người: thời gian vẽ SSR không quá thời gian vẽ 500 dòng chữ trơn cộng 0,5 giây (đo hai lần liên tiếp trong cùng tiến trình, bỏ lần đầu). Test này chạy lại nếu chập chờn, không sửa |

## B1: bộ tính biểu thức (`bieu_thuc.rs`)

Biểu thức là JSON `{"operator": "...", "operands": [...]}` như SharePoint. Bộ tính nhận ngữ cảnh `{ now, me }` và một hàm tra giá trị cột; trả kết quả hoặc "không tính được".

| Mã | Điều | Cho thấy |
|---|---|---|
| BG-40 | 19 | Biểu thức là chuỗi trần `"sp-css-backgroundColor-BgGold"` trả về chính chuỗi đó |
| BG-41 | 19 | `:` ba ngôi: điều kiện đúng thì nhánh một, sai thì nhánh hai; lồng nhau 3 tầng |
| BG-42 | 19 | `==` và `!=` trên chuỗi và số; `[$TT]` lấy giá trị cột |
| BG-43 | 19 | `<`, `>`, `<=`, `>=` trên số (kể cả `-1`) |
| BG-44 | 19 | `&&`, `||`, `!` đủ bảng chân trị |
| BG-45 | 19 | `indexOf` trên cột nhiều lựa chọn: có chứa thì trả vị trí, không có thì `-1`; dùng được với `!=` `-1` |
| BG-46 | 19 | `toLowerCase`, `toString` |
| BG-47 | 19 | Cột không có trong đơn: "không tính được", không hoảng |
| BG-48 | 19 | Phép không hỗ trợ (ví dụ `+`, `Number`, `cos`): "không tính được", không hoảng |
| BG-49 | 19 | Giới hạn: lồng quá 32 tầng, hoặc hơn 64 toán hạng, hoặc chuỗi quá 100 000 ký tự thì "không tính được"; dữ liệu rác (số, `null`, mảng, đối tượng, `true` ở mọi vị trí toán hạng) không bao giờ làm hoảng hay tràn ngăn xếp |
| BG-50 | 19; checklist 4 | `@now` lấy từ đồng hồ tiêm được (giờ máy). `[$HAN] < @now` đúng với `HAN` năm 2000 và sai với `HAN` năm 2099, khi đồng hồ là 17/12/2026 10:00 |
| BG-51 | 19 | `Date()` và `toDateString()`: hai giờ khác nhau cùng một ngày so bằng nhau sau `toDateString()`; `Date("2026-12-17T00:00:00Z")` là ngày 17, không nhảy ngày dù đồng hồ ở múi giờ nào |
| BG-52 | checklist 3 | `@me` là email của tài khoản đang chọn: `[$NL.email] == @me` đúng khi trùng (không phân biệt hoa thường), sai khi khác |
| BG-53 | checklist 3 | Không có tài khoản đang chọn: biểu thức dùng `@me` "không tính được"; biểu thức không dùng `@me` tính bình thường |
| BG-54 | 19 | `[$NL.title]` và `[$NL.email]` lấy tên và email người; nhiều người thì `indexOf` thấy trong chuỗi nối |
| BG-55 | 19 | Đổi lớp ra màu: `sp-css-backgroundColor-Bg<Tên>` thành mã màu theo bảng màu chung; tên lạ hoặc kết quả không phải lớp nền thì không màu; chuỗi nhiều lớp lấy lớp `sp-css-backgroundColor-Bg…` |
| BG-56 | 17, 19 | Bảng màu chỉ được định nghĩa một nơi: màu của một tên (`BgGold`) qua `bieu_mau` (nhãn lựa chọn) và qua `bieu_thuc` (dòng) là cùng một mã. Test G13 B1 (`BM-60` đến `BM-71`) xanh không sửa |
| BG-57 | 19 | Lấy `additionalRowClass` từ chuỗi `CustomFormatter`: JSON hợp lệ có khóa thì trả biểu thức; JSON sai, không có khóa, hoặc `null` thì không có biểu thức |
| BG-58 | 19 | Một biểu thức tự đặt cùng dạng với dữ liệu thật (đang check thì vàng; đang triển khai và chưa quá hạn thì xanh; có hạn trước hôm nay thì hồng), 6 đơn mẫu, đồng hồ 17/12/2026: ra đúng lớp từng đơn |

## B2: tab Đơn (`i_bg.rs`)

| Mã | Điều | Cho thấy |
|---|---|---|
| BG-60 | 17 | Cột lựa chọn và nhiều lựa chọn gửi `{"pills": [{"label", "color"}]}`; màu từ định dạng cột (G13 B1); lựa chọn không có màu thì không gửi `color` |
| BG-61 | 17 | Cột nhiều lựa chọn có 3 giá trị gửi 3 nhãn, giữ thứ tự |
| BG-62 | 18 | Cột người gửi `{"people": [{"name", "color"}]}`; màu từ định dạng cột người nếu có, không thì không gửi; **không có email** ở bất cứ chỗ nào của đầu ra |
| BG-63 | 19 | Lời gọi REST `views` có `CustomFormatter` trong `$select` (kiểm trên yêu cầu server giả nhận) |
| BG-64 | 19 | Chế độ xem có `additionalRowClass`: mỗi đơn có `color` đúng theo biểu thức (4 đơn, 3 màu và 1 không khớp thì không có `color`). Dùng ngày năm 2000 và 2099 cho cột hạn |
| BG-65 | 19 | Biểu thức có phép không hỗ trợ: không đơn nào có màu; màn hình vẫn có đủ đơn; không có thông báo lỗi |
| BG-66 | 19 | `CustomFormatter` rỗng, `null` hoặc JSON sai: không đơn nào có màu, không lỗi |
| BG-67 | 19 | Cột mà biểu thức dùng nhưng chế độ xem không hiện (nằm ngoài `columns`) vẫn được tra từ dữ liệu của đơn |
| BG-68 | 20 | Nhóm của chế độ xem gửi dòng `{"group": {"label", "count", "level"}}`; `count` lấy từ `.COUNT.group` như hiện nay, `label` lấy từ `.groupdisp`; không còn chữ "▼" hay "— " trong nhãn |
| BG-69 | 20 | Nhóm trống có nhãn "(Trống)"; chế độ xem hai cấp nhóm gửi `level` 1 và 2 đúng thứ tự; dòng nhóm không có `id` và không có `cells` |
| BG-70 | 15 | 600 đơn và 3 nhóm: đúng 500 phần tử (tính cả dòng nhóm), thông báo cắt như hiện nay |
| BG-71 | checklist 3 | `@me` là email của tài khoản chọn ở tab: đổi tài khoản thì màu của đơn có `@me` đổi theo |
| BG-72 | 21 | Chế độ xem tự tạo trong app dùng `additionalRowClass` của chế độ xem mặc định của danh sách; chế độ xem mặc định không có định dạng thì không màu |
| BG-73 | 21 | Chế độ xem SharePoint có định dạng riêng dùng định dạng của nó, không dùng của chế độ xem mặc định |
| BG-74 | N1 | Cột chữ, số, ngày vẫn là chuỗi trong `cells` như hiện nay (giữ cách `i_cx_04` đọc `c[0]` và `c[3]`) |
| BG-75 | N1; lệch 7 | Không đọc được chế độ xem: đường bảng cũ chữ trơn, không `color`, không `group`. `i_cx_06`, `i_gd_*`, `i_kh`, `i_tk` xanh không sửa |
| BG-76 | N1 | Sau khi PO duyệt sửa: `i_cx_02`, `i_cx_03`, `i_cx_04` và hai test đơn vị trong `che_do_xem.rs` (mục "Quyết định cần PO", số 1) xanh; các test `i_cx_01`, `05` đến `15` xanh không sửa |
| BG-77 | 12 (G8) | Dòng đơn vẫn có `id` và `row_action` mở chi tiết như trước; dòng nhóm không có |

## Thử tay (C, trên tenant thật, chỉ đọc)

| Mã | Điều | Cho thấy |
|---|---|---|
| BG-M1 | 6 đến 8, 17, 18 | Mở tab Đơn của chế độ xem đang dùng: tiêu đề cột, nhãn màu, thẻ người giống ảnh OHTA Teams; so ở hai theme |
| BG-M2 | 9, 19 | 6 đơn đang check, đang triển khai, quá hạn: màu dòng giống Teams; chữ đọc được ở hai theme |
| BG-M3 | 10, 11, 20 | Nhóm: số đếm đúng, thu/mở bằng chuột và bàn phím, nhóm cấp 2 thụt vào; "Làm mới" mở lại mọi nhóm |
| BG-M4 | 13, N3 | Cửa sổ 375 px: bảng cuộn ngang trong khung, cột mã cố định, trang không cuộn ngang |
| BG-M5 | N4 | 500 đơn thật: vẽ xong không thấy khựng; ghi thời gian vào `converge.md` |
