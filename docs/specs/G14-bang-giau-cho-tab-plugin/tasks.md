# G14: Việc (bước 5) và soát lệch (bước 6)

Làm bởi AI ngày 17/12/2026, theo `spec.md` (điều 1 đến 21, N1 đến N4), `plan.md` và `checklist.md` (4 điểm đã chốt). Đọc code AHW `staging` @ `0c83720` và plugin `main` @ `c85a572`, nhánh PR 38 @ `2ffb6ca`.

Mỗi việc là một issue, một nhánh, một PR dưới 1500 dòng. Viết test từ `tests.md` (sau khi PO khóa) trước, thấy đỏ rồi mới viết code. Repo không có CI: mỗi PR dán kết quả `fmt`, `clippy`, `test` chạy ở máy trên commit cuối.

## Bước 5: Việc

| Việc | Repo | Tệp chạm | Điều | Test | Cần trước |
|---|---|---|---|---|---|
| A1 | AHW | `ahw-core/src/plugin_tab.rs` (nhánh `"table"`, `More`), `ahw-core/tests/g14_rich_table.rs` | 1 đến 5, 14 đến 16; N1 | BG-01 đến BG-19 | |
| A2 | AHW | `ahw-app/src/plugin_table.rs` (mới), `plugin_tab.rs` (chỗ vẽ `TabBody::Table`), `plugin_form.rs` (`pill()` thành `pub(crate)`), `strings.rs`, `a11y.rs`, `assets/app.css` | 6 đến 13; N1 đến N4 | BG-20 đến BG-39 | A1 |
| B1 | plugin | `teams-graph/src/bieu_thuc.rs` (mới), `bieu_mau.rs` (tách bảng màu `BANG_MAU` ra hàm dùng chung), `teams-graph/tests/bieu_thuc.rs` | 19; checklist 3, 4 | BG-40 đến BG-58 | |
| B2 | plugin | `teams-graph/src/che_do_xem.rs` (`$select` thêm `CustomFormatter`, `Dong`, `dung_bang`), `teams-plugin/src/tab_don.rs`, `teams-plugin/tests/i_bg.rs`; **sửa** `i_cx_02`, `i_cx_03`, `i_cx_04` và 2 test đơn vị trong `che_do_xem.rs` (xem bước 6, lệch 5) | 17 đến 21; checklist 3 | BG-60 đến BG-77 | A1, B1, **PR 37 và 38 đã gộp vào `main`** |
| C | cả hai | `docs/specs/G14-bang-giau-cho-tab-plugin/converge.md`, ảnh `shots/` | N3, N4; thử tay | BG-M1 đến BG-M5 | A2, B2 |

Thứ tự: A1, rồi A2. B1 làm song song với A. B2 chỉ làm khi A1, B1 xong **và** PR 38 đã gộp (gộp #38 vào nhánh của #37 trước, rồi #37 vào `main`). C làm cuối.

## Bước 6: Soát lệch spec, plan và việc

| # | Lệch | Xử lý |
|---|---|---|
| 1 | **Bàn phím cho dòng dữ liệu.** Plan 3 viết "dòng dữ liệu có `id` và dòng nhóm có `tabindex=0`". Nhưng code G8 hiện nay (`ahw-app/src/plugin_tab.rs`, nhánh `TabBody::Table`) cho dòng dữ liệu bấm bằng chuột ở cả dòng, còn bàn phím đi qua **nút ở ô đầu** (`button`, Enter tự bấm). Đặt `tabindex` lên `tr` sẽ đổi hành vi G8, trái N1 | `RichTable` giữ đúng cách của G8 cho dòng dữ liệu: nút ở ô đầu. Dòng nhóm dùng một `button` có `aria-expanded` (Tab tới được, Enter/Space chạy). Không đặt `tabindex` lên `tr`. Plan 3 coi như được sửa bởi điều này. Test: BG-34, BG-35 |
| 2 | **`@me` thiếu trong plan.** Checklist điểm 3 (đã chốt) bắt plugin hiểu `@me` là email của tài khoản đang chọn ở tab; plan 4 liệt kê phép toán nhưng không có `@me` | B1 thêm `@me` vào bộ tính; bộ tính nhận một ngữ cảnh `{ now, me }`. Test: BG-52, BG-53 |
| 3 | **Múi giờ `@now` (checklist điểm 4)** chốt "giờ của máy"; plan 4 chỉ nói đồng hồ tiêm được, chưa nói đồng hồ trả giờ nào | Đồng hồ tiêm được trả `NaiveDateTime` giờ máy; `Date()` đọc ngày theo giờ máy; so ngày bằng ngày (bỏ giờ) khi cả hai vế qua `toDateString()`. Test: BG-50, BG-51 |
| 4 | **Chữ cho giao diện.** Plan 3 không liệt kê `strings.rs`, nhưng "+N" (điều 14) và tên truy cập của nút thu/mở (N2) là chữ giao diện tiếng Việt | A2 thêm khóa vào `strings.rs`, và `a11y.rs` kiểm tên truy cập. Việc A2 đã ghi `strings.rs` ở bảng trên |
| 5 | **Test khóa của plugin bị chạm (plan 5 chỉ đoán `i_cx_03`).** Đọc `i_cx.rs` @ `2ffb6ca`: <br>• `i_cx_02` (dòng 207): `cells(&r[0])[..2] == ["X", "AB-7"]`; "X" là cột `TT` kiểu Choice, sẽ thành `{pills}`, mà `cells()` đổi mọi ô không phải chuỗi thành `""`.<br>• `i_cx_03` (dòng 217 đến 240): nhận dòng nhóm là "dòng không có `id`" rồi gọi `cells(x)[0]`; `{group}` không có `cells`, `unwrap()` hoảng; và kiểm chữ có "X", "(2)", "(Trống)".<br>• `i_cx_04` (dòng 243 đến 260): `c[1]` là cột người (`NL`, kiểu User → `{people}`), `c[2]` là `TT` (→ `{pills}`); cả hai đọc như chuỗi.<br>• Test đơn vị trong `che_do_xem.rs`: `Dong::Nhom("▼ 28/09/2026 (7)")` (dòng 731) và `Dong::Don { o: Vec<String> }` (dòng 702, 715) nếu `Dong` đổi kiểu ô.<br>`i_cx_01`, `05` đến `15` chỉ đếm dòng, đọc `columns`, `viewxml` hoặc lỗi, không chạm. `i_gd`, `i_kh`, `i_tk` không có chế độ xem nên đi đường bảng cũ (chữ trơn), không chạm | **Xin PO sửa đúng các dòng này** (danh sách từng dòng ở `tests.md`, mục "Quyết định cần PO"): đổi `cells()` thành đọc cả `{text}`, `{pills}`, `{people}`; `i_cx_03` nhận dòng nhóm bằng khóa `group` và kiểm `label`, `count`, `level`; đổi 2 test đơn vị theo `Dong` mới. Ý nghĩa mỗi test giữ nguyên. Không sửa gì trước khi PO đồng ý |
| 6 | **Dòng nhóm có `color`.** Điều 3 chỉ cấm ô và `id` ở dòng nhóm; điều 2 nói `color` là của dòng dữ liệu. Chưa nói dòng nhóm có `color` thì sao | **Đề xuất: bỏ qua `color` ở dòng nhóm** (không từ chối), vì dòng nhóm có nền riêng (điều 10) và plugin không có lý do gửi. Test: BG-14. Xin PO xác nhận khi khóa test |
| 7 | **Đường bảng cũ của tab Đơn (không đọc được chế độ xem)** không nằm trong điều 17 đến 20 | Giữ nguyên chữ trơn (N1, `i_cx_06`). Không thêm nhãn màu ở đường dự phòng. Test: BG-75 |
| 8 | **N4 (500 dòng ô giàu vẽ xong không chậm hơn bảng chữ trơn quá 0,5 giây)** chưa có cách đo; đo thời gian trong test dễ chập chờn (máy 24 GB dựng nặng song song) | Test đo trong cùng một tiến trình, hai lần vẽ liên tiếp (chữ trơn rồi giàu), bản thân hiệu số so với ngưỡng 0,5 giây, bỏ lần vẽ đầu (khởi động). Nếu chập chờn thì chạy lại, không sửa test. Đo chính thức khi thử tay (BG-M5). Test: BG-39 |
| 9 | **`CustomFormatter` qua REST `views`**: plan 4 nói "chỉ thêm trường vào `$select`". Dòng `$select` hiện tại (`che_do_xem.rs` dòng 426) có `ViewQuery` nhưng chưa có `CustomFormatter`; chưa kiểm trên tenant thật rằng REST trả trường này khi chọn trong `$select` | B2 thêm trường vào `$select`; **kiểm bằng đọc thử tenant thật (chỉ đọc)** trước khi viết code B2, và ghi kết quả vào PR. Trường thiếu hoặc không phải JSON thì dòng không có màu, không lỗi (điều 19). Test: BG-62, BG-63 |
| 10 | **`main` của plugin đã đi tiếp** (PR 39, 40 gộp; `main` @ `c85a572`), còn gói đang cài là `main` @ `648cb09` cộng PR 38 | Không ảnh hưởng việc. B2 tạo nhánh từ `main` mới sau khi PR 37, 38 gộp; không cần dựng lại gói cho tới lúc thử C |
| 11 | **Giới hạn 12 khung của G8 và 500 dòng** | Bảng giàu vẫn là một khung `table`; không thêm khung. Dòng nhóm tính vào 500 dòng (điều 15): tab Đơn có 500 đơn và vài nhóm thì plugin cắt ở 500 tính cả dòng nhóm. Test: BG-17, BG-70 |
| 12 | **`More` có thêm ba danh sách mà `Screen` còn được dựng tay trong test cũ** (`a11y.rs`, `plugin_tab.rs`, `More { row_ids, .. }`) | `More` đã có `Default` (đọc từ code); test cũ dựng bằng `..Default::default()` hoặc liệt kê đủ trường. Nếu có chỗ liệt kê đủ trường thì A1 thêm `..Default::default()` chỉ ở chỗ dựng, không đổi điều kiện kiểm. Danh sách chỗ đó A1 ghi vào PR. Test: BG-18 |
