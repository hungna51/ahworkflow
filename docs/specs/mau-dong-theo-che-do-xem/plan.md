# Kế hoạch: quy tắc màu dòng của bảng đơn

Bước 3 (Plan) của quy trình spec-driven, Tech lead duyệt. Làm theo `spec.md` cùng thư mục. Mọi chỗ ghi `file:dòng` là của `origin/staging` `71c857f` (app) và nhánh `fix/nhom-trung-ngay` `4f4fffb` trên `origin/main` `e308ab2` (plugin) lúc viết.

Tính năng này và `docs/specs/che-do-xem-mac-dinh/` cùng ghi vào `che-do-xem.json` và cùng mở rộng `che-do-xem-luu`. Hai kế hoạch dùng khóa dữ liệu khác nhau nên không xung đột về nội dung, chỉ về tệp: xem "Thứ tự".

## Điều đã kiểm trong code (nền của kế hoạch)

- **Màu dòng tính ở plugin.** `tab_bang_don.rs:361-407`: lấy định dạng dòng (`dinh_dang`) của chế độ xem mặc định của SharePoint, `lay_bieu_thuc` rồi `mau_dong(bt, BoiCanh{bay_gio, toi, cot})` cho từng dòng, kết quả đặt vào `x["color"]` của dòng. Dòng nhóm không có `color`. `cot_cua_dong(r, tên)` (`tab_xem.rs:493`) đọc giá trị cột từ dòng SharePoint trả về.
- **App chỉ tô.** `More.row_color` (`ahw-core/src/plugin_tab.rs`) vào `plugin_table.rs:378` `row_background`, đã trộn màu với nền theo theme (`row_tint_pct` cho dark và light). Màu bất kỳ, kể cả hex tự nhập, đều đã qua bước trộn này nên **không cần tự tính màu chữ**: điều 2.3 của spec đã được `row_background` đáp ứng.
- **Cột ẩn.** `ViewFields` của truy vấn dựng ở `truy_van.rs:389-401` từ cột hiện (`cot_hien`); dòng trả về chỉ có các cột đó. Quy tắc dùng cột không hiện thì dòng không có giá trị để so.
- **Đọc ngày.** `bieu_thuc.rs:248` `doc_ngay` đã đọc các dạng ngày SharePoint trả về (ví dụ `28/09/2026`, ISO). `bay_gio_may()` là giờ máy.
- **Chế độ đã lưu.** `DaLuu` và `SoLuu` ở `che_do_luu.rs`; `ALL` không nằm trong danh sách đã lưu. Lệnh sửa: `tab_bang_don.rs:474` `luu`, trả `ds_che_do_xem` (`ds_che_do` ở `:76`).
- **App.** Nút công cụ là `ToolButton` (`plugin_bang.rs:742`, mẫu Filters), panel bên phải là `FiltersPanel` ở `:810` trong khung `relative flex`. Menu "⋯" và kéo thả có sẵn mẫu ở `plugin_tags.rs` (`oncontextmenu` `:389`, Alt cộng mũi tên đổi chỗ).

## Chỗ lệch với spec cần PO biết

**Điều 3.2** ("đổi quy tắc thì bảng cập nhật màu ngay, không tải lại từ SharePoint") không làm đúng nguyên văn. Màu tính ở plugin trên giá trị cột của dòng SharePoint, và app chỉ giữ chữ của các ô hiện. Nên mỗi lần đổi quy tắc, app **chạy lại truy vấn như khi đổi bộ lọc** (đường `go`, về trang đầu). Người dùng thấy bảng làm mới ngay sau khi bấm lưu quy tắc, không phải đóng mở tab. Muốn "không tải lại" thật thì phải đưa giá trị cột quy tắc xuống app cho từng dòng và so ở app: lớn hơn nhiều, không làm. Nếu PO không chấp nhận thì quay lại bước 1 sửa spec.

## Thiết kế

### Dữ liệu và hợp đồng (plugin)

1. **Quy tắc** `QuyTacMau { cot, dieu_kien, gia_tri, mau }`, JSON: `{"cot": "HAN", "dieu_kien": "truoc_hom_nay", "gia_tri": "", "mau": "#F4B6B6"}`.
   - `dieu_kien`: `truoc_hom_nay`, `sau_hom_nay` (cột ngày); `bang`, `chua` (cột chữ, chọn, nhiều lựa chọn, người). Kiểu cột lấy từ `Cot.kieu`; điều kiện không hợp kiểu bị từ chối.
   - `mau`: `#RRGGBB` (hex 6 ký tự hoa hoặc thường, lưu chuẩn hóa chữ hoa). Tám màu dịu là **bảng chọn của app**, không phải của hợp đồng: plugin chỉ biết hex.
2. **Lưu.** `DaLuu` thêm `mau: Vec<QuyTacMau>` (`#[serde(default)]`); `SoLuu` thêm `mau_all: BTreeMap<list_id, Vec<QuyTacMau>>` cho `ALL`. Tệp cũ đọc được, không cần chuyển dữ liệu. Ghi nguyên tử như cũ.
3. **Đọc.** Mỗi phần tử `ds_che_do_xem` thêm `mau: [..]` (có cả `ALL`).
4. **Lệnh `che-do-xem-luu`** thêm `thao_tac`:
   - `mau_ghi` (`ten` = chế độ xem, `mau` = cả danh sách quy tắc): thay toàn bộ danh sách. Kiểm trước khi ghi: tối đa 10; cột có thật trong danh sách; điều kiện hợp kiểu cột; hex đúng; `gia_tri` không rỗng khi điều kiện `bang` hoặc `chua`. Sai thì lỗi tiếng Việt nêu quy tắc thứ mấy, không ghi gì. Một lệnh ghi cả danh sách để đổi thứ tự, xóa, đưa lên đầu đều là một lần ghi nguyên tử.
   - `luu` nhận thêm `mau` (danh sách quy tắc cho chế độ mới) để "Lưu thành chế độ mới" chép quy tắc (điều 4.5a).
   - `doi_ten` và `xoa` đổi, xóa theo cả quy tắc của chế độ đó.
5. **Tô màu.** Ở `tab_bang_don.rs:393`: gọi `quy_tac_mau(&bang_quy_tac_cua_che_do, r, bay_gio)` trả màu quy tắc đầu tiên khớp.
   - Chế độ đang chạy có từ một quy tắc: màu = quy tắc đầu khớp, **không khớp thì không màu** (bỏ hẳn màu SharePoint, điều 3.3).
   - Không có quy tắc: giữ nguyên đường `mau_dong`.
   - Quy tắc có cột không còn: bỏ qua khi tô; `ds_che_do_xem[].mau[i]` kèm `khong_con: true` để panel chú thích (điều 4.5).
   - Hàm so sánh thuần, đặt ở `teams-graph` (mô-đun mới, ví dụ `quy_tac_mau.rs`): `truoc_hom_nay`/`sau_hom_nay` so **ngày** (không giờ) với ngày hôm nay của máy, dùng `doc_ngay`; ô trống thì không khớp. `bang`: so sau khi bỏ dấu và hạ chữ thường, với cột nhiều giá trị thì khớp nếu **một** phần tử bằng. `chua`: bỏ dấu, hạ chữ thường, tìm chuỗi con trong chữ hiển thị (cột nhiều giá trị: trong chuỗi nối).
6. **Cột ẩn.** `viewxml_them` thêm vào `ViewFields` các cột của quy tắc đang chạy chưa nằm trong `cot_hien`; dòng có giá trị để so, bảng vẫn chỉ hiện `cot_hien`. Thiếu giá trị thì quy tắc không khớp (không lỗi).
7. **Hợp đồng.** Thêm mục "Quy tắc màu" vào `docs/specs/G14-v2/hop-dong.md`, và sửa mục "Chế độ xem" cho khớp (`ds_che_do_xem[].mau`, `mau_ghi`, `luu.mau`).

### App (`hungna51/ahworkflow`)

1. **Lõi** (`ahw-core/src/plugin_mau.rs`, mới, thuần dữ liệu, có test): `Rule`, đọc và ghi JSON của hợp đồng, điều kiện theo kiểu cột (`conditions_for(kind)`), kiểm hex, đổi thứ tự, đưa lên đầu, tối đa 10, câu mô tả điều kiện bằng tiếng Việt ("Nếu HẠN HOÀN THÀNH trước hôm nay"), bảng 8 màu dịu. `ViewDef` thêm `rules: Vec<Rule>`; `views_of` đọc `mau` (vắng = rỗng, tương thích plugin cũ). `ViewOp` thêm `SetRules { name, rules }`; `Save` thêm trường `rules`.
2. **Nút.** `ToolButton` thứ tư cạnh Filters (`plugin_bang.rs:742`), biểu tượng bảng màu (icon mới), `data_role: "orders-colors"`, chú thích "Màu sắc", bật sáng khi chế độ đang xem có quy tắc.
3. **Panel** `ColorPanel` (`ahw-app/src/plugin_mau.rs`, mới), mở trong khung `relative flex` cạnh `FiltersPanel`; chỉ một trong hai panel mở một lúc. Gồm:
   - đầu panel: tên chế độ xem đang xem; danh sách quy tắc theo thứ tự; "+ Thêm quy tắc" (mờ khi đủ 10);
   - mỗi hàng: câu mô tả, ô màu có chữ "Chữ mẫu", nút chọn màu, "⋯" (Sửa, Đưa lên đầu, Xóa);
   - kéo để đổi thứ tự và Alt cộng mũi tên (mẫu ở `plugin_tags.rs`);
   - hộp Sửa/Thêm: chọn cột (hộp chọn có sẵn), điều kiện (theo kiểu cột), giá trị (ô chữ, hoặc chọn từ các giá trị đã thấy như Filters với cột chọn), chọn màu (8 ô và ô nhập hex); báo lỗi ngay trong hộp khi thiếu hoặc hex sai;
   - "Hoàn tác" xóa quy tắc: giữ bản trước trong panel tới khi đóng.
   - mỗi thao tác ghi (`SetRules`) rồi chạy lại truy vấn qua `go` (xem "Chỗ lệch").
4. **Chuỗi** vào `strings.rs`; mọi nhãn tiếng Việt.
5. **Nối với tính năng chế độ xem mặc định**: bộ quy tắc luôn là của `orders.view` đang chạy (điều 3.5, tự đúng khi mở tab vì bảng vào chế độ mặc định). "Lưu thành chế độ mới…" gửi `luu` kèm `rules` của chế độ đang xem (điều 4.5a).

## Thứ tự và PR

| # | Việc | Repo | Phụ thuộc |
|---|------|------|-----------|
| 1 | Test khóa lại (bước 7) | cả hai | spec + checklist duyệt, PO chấp nhận "Chỗ lệch" |
| 2 | Plugin: mô-đun quy tắc, `DaLuu.mau`, `mau_ghi`, `luu.mau`, `ViewFields`, hợp đồng | plugin | 1 |
| 3 | App lõi: `plugin_mau.rs`, `ViewDef.rules`, `ViewOp` | app | 2 (hoặc plugin giả) |
| 4 | App giao diện: nút, panel, hộp sửa, kéo thả | app | 3 |
| 5 | Bước 9: click thử, 2 theme, 375 px | app | 4 |

**Phối hợp với `che-do-xem-mac-dinh`.** Cả hai sửa `che_do_luu.rs`, `ds_che_do`, `ViewOp`, `che-do-xem-luu`. Làm **chế độ xem mặc định trước**, rồi rebase tính năng màu lên; hoặc làm cùng một người cùng đợt. Không để hai nhánh sửa song song cùng hàm. Điều 3.5 và 4.5a của spec màu chỉ kiểm được sau khi spec kia xong.

## Test cần khóa ở bước 7 (QA duyệt)

Plugin (`teams-graph`, `teams-plugin`):
- `quy_tac_mau`: trước/sau hôm nay (ngày không giờ; hôm nay không tính "trước" hay "sau"; ô trống không khớp); `bang` và `chua` bỏ dấu và không phân biệt hoa thường; cột nhiều giá trị.
- Quy tắc đầu khớp thắng; không khớp thì không màu; có quy tắc thì bỏ màu SharePoint; không có quy tắc thì màu SharePoint như cũ.
- `mau_ghi`: lỗi cho quá 10, cột không có, điều kiện sai kiểu, hex sai, giá trị rỗng; lỗi không ghi gì. `ALL` ghi vào `mau_all`.
- `doi_ten`, `xoa` theo kịp quy tắc; `luu` kèm `mau` chép quy tắc; tệp cũ không có khóa vẫn đọc; tệp hỏng không bị ghi đè.
- Cột quy tắc không còn: bỏ qua khi tô, `khong_con: true` trong danh sách.
- `ViewFields` có cột của quy tắc mà không hiện thêm cột vào bảng.

App (`ahw-core`, `ahw-app`, `tools/check-ui.mjs`):
- `plugin_mau`: đọc và ghi JSON, điều kiện theo kiểu cột, kiểm hex, đổi thứ tự, đưa lên đầu, tối đa 10, câu mô tả.
- `views_of` đọc `mau`; plugin cũ không có khóa vẫn chạy.
- Nút và panel: mở, đóng bằng nút và Esc; "+ Thêm quy tắc" mờ ở 10; "⋯" có đúng ba mục; "Đưa lên đầu" ẩn ở quy tắc đầu; xóa rồi hoàn tác.
- Hộp sửa: điều kiện đổi theo kiểu cột; thiếu và hex sai báo lỗi, không ghi.
- `ViewOp::stdin` cho `SetRules` và `Save` kèm quy tắc.

Bước 9 (click thử, không viết thành test): thêm quy tắc, thấy màu; đổi thứ tự thì màu đổi theo; xóa hết quy tắc thì về màu SharePoint; đổi chế độ xem thì màu theo bộ quy tắc của chế độ đó; "Lưu thành chế độ mới" mang theo quy tắc; dark, light, 375 px.

## Rủi ro

- **Chạy lại truy vấn mỗi lần đổi quy tắc** (xem "Chỗ lệch"): với danh sách lớn và nhiều thao tác liên tiếp (kéo thả) sẽ gọi SharePoint nhiều lần. Giảm: kéo thả chỉ ghi khi thả; gộp các thao tác trong 300 ms như ô tìm kiếm (`use_debounced`).
- **Thêm cột quy tắc vào `ViewFields`** làm mỗi trang nặng hơn một chút; chấp nhận. Cột kiểu tra cứu/người trả dạng đối tượng, `o_chu` đã xử lý.
- **Ngày theo vùng:** SharePoint trả ngày theo vùng của site (`28/09/2026`); `doc_ngay` đã xử lý các dạng đang gặp nhưng chưa thử với site vùng khác. Test dùng các dạng có trong test hiện có của `bieu_thuc`.
- **`che-do-xem.json` dùng chung** giữa app thật và bản thử (`%LOCALAPPDATA%`), như ở kế hoạch chế độ xem mặc định: thử trên bản sao.
- **Hai tính năng cùng sửa `che_do_luu.rs`**: xem "Phối hợp".
