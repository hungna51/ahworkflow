# Kế hoạch: chế độ xem mặc định của bảng đơn

Bước 3 (Plan) của quy trình spec-driven, Tech lead duyệt. Làm theo `spec.md` cùng thư mục. Mọi chỗ ghi `file:dòng` là của `origin/staging` `71c857f` (app) và `origin/main` `e308ab2` (plugin) lúc viết.

## Điều đã kiểm trong code (nền của kế hoạch)

- **Lần chạy đầu của tab đơn không gửi `che_do_xem`**: `first_stdin()` trả `{"truy_van": {}}` (`ahw-core/src/plugin_bang.rs:616`). Plugin tự chọn chế độ: `tab_bang_don.rs:162` lấy `ALL` khi vắng. Nên điều 3 (tự chuyển) chỉ cần plugin đổi "mặc định khi vắng" từ `ALL` sang chế độ mặc định đã lưu; app mở tab không phải sửa gì ở đường này.
- **`Tiến độ` dựng sẵn ở plugin**: `che_do_luu.rs:15` (`TIEN_DO`), `tien_do()` ở `:173`, `ds_che_do` ở `tab_bang_don.rs:76`, chọn chế độ ở `tab_bang_don.rs:162-188`, tên giữ chỗ ở `che_do_luu.rs:111` và `:165`.
- **Chế độ đã lưu**: `SoLuu { danh_sach: Map<list_id, Vec<DaLuu>> }` trong `che-do-xem.json`, ghi nguyên tử (`ghi_nguyen_tu`). Tệp hỏng: `SoLuu::doc` trả lỗi, tab báo `ghi_chu`, không ghi đè.
- **App**: menu chế độ xem là `view_options` (`ahw-app/src/plugin_bang.rs:176`) dựng từ `Orders.views: Vec<ViewDef { name, built_in, query }>`. Hộp chọn `listbox.rs` đã có `on_context` (chuột phải và phím Menu) và mẫu dùng ở `plugin_tags.rs:389`. `Orders.applied` là bộ ba đang chạy, `ViewDef.query` là bộ ba của chế độ: so hai cái này để biết "đã đổi".
- **Lệnh sửa chế độ**: `ViewOp { Save, Rename, Delete }` (`ahw-core/src/plugin_bang.rs:631`) gọi `tab che-do-xem-luu`.

## Thiết kế

### Plugin (`hungna51/ahw-plugin-teams`)

1. **Bỏ `Tiến độ`.** Xóa `TIEN_DO`, `tien_do()` và nhánh `ten == TIEN_DO`; `ds_che_do` chỉ còn `ALL` cộng chế độ đã lưu; `ten_hop_le` chỉ giữ chỗ `ALL`; `chi_doc_hay_khong_co` chỉ nhắc `ALL`. Vai `han` của nguồn vẫn giữ (nơi khác còn dùng), chỉ bỏ chỗ dựng chế độ.
2. **Lưu mặc định.** `SoLuu` thêm `mac_dinh: BTreeMap<String, String>` (list_id sang tên chế độ), `#[serde(default)]` nên tệp cũ đọc được và không cần chuyển dữ liệu. Vắng khóa = `ALL`.
3. **Chọn chế độ khi vắng `che_do_xem`**: dùng `mac_dinh` của danh sách. Tên mặc định không còn (đã xóa ngoài app) thì `ALL` và thêm câu vào `ghi_chu` (điều 3.3). Nhánh "không còn chế độ xem" hiện có (`:178`) dùng lại.
4. **Danh sách trả về**: mỗi phần tử `ds_che_do_xem` thêm `mac_dinh: bool`, đúng một phần tử `true` (`ALL` khi chưa đặt).
5. **Lệnh `che-do-xem-luu`** thêm `thao_tac`:
   - `mac_dinh` (`ten`: `ALL` hoặc chế độ đã lưu; tên không có thì lỗi): ghi `mac_dinh`. Đặt `ALL` thì xóa khóa.
   - `bo_mac_dinh`: xóa khóa.
   - `ghi_de` (`ten`, `truy_van`): thay bộ ba của chế độ đã lưu, kiểm bằng cùng bộ đọc như `luu`; `ALL` hoặc tên không có thì lỗi tiếng Việt. Không đổi tên, không đổi cờ mặc định.
   - `doi_ten` cập nhật `mac_dinh` nếu đang trỏ tên cũ (điều 2.5); `xoa` xóa `mac_dinh` nếu trỏ tên đó.
6. **Hợp đồng**: sửa `docs/specs/G14-v2/hop-dong.md` mục "Chế độ xem" và `che-do-xem-luu` (điều 5.1 đến 5.3) cùng PR của plugin hoặc PR riêng ở app, tùy repo giữ bản chính (xem Rủi ro).

### App (`hungna51/ahworkflow`)

1. **Đọc `mac_dinh`**: `ViewDef` thêm `default: bool`, `views_of` đọc khóa `mac_dinh` (vắng = `false`, tương thích plugin cũ).
2. **Menu**: `view_options` thêm nhãn "Mặc định" ở chế độ có `default` (cạnh dấu ✓, qua `hint`, hoặc thêm trường nếu `hint` chỉ chứa ✓; chốt khi viết). Chuỗi mới vào `strings.rs`.
3. **Chuột phải**: truyền `on_context` vào hộp chọn chế độ xem; mở menu ngữ cảnh (dùng chung kiểu của tag) với:
   - "Đặt làm mặc định" (ẩn khi đã mặc định), "Bỏ mặc định" (chỉ ở chế độ đang mặc định và không phải `ALL`);
   - "Lưu bộ lọc" chỉ khi `orders.view == tên` và `orders.applied != view.query`; với `ALL` thành "Lưu thành chế độ mới…" mở hộp đặt tên có sẵn (`Save`).
4. **`ViewOp`** thêm `SetDefault { name }`, `ClearDefault`, `Overwrite { name, query }` ánh xạ sang `mac_dinh`, `bo_mac_dinh`, `ghi_de`. Sau mỗi lệnh dùng lại đường làm mới danh sách chế độ xem hiện có.
5. **Không đổi `first_stdin`** (đã không gửi `che_do_xem`). Kiểm điều 3.1 ở bước 9: mở lại tab sau khi đổi chế độ khác phải về mặc định.

## Thứ tự và PR

| # | Việc | Repo | Phụ thuộc |
|---|------|------|-----------|
| 1 | Test khóa lại (bước 7), sửa các test đang đòi `Tiến độ` | cả hai | spec + checklist duyệt |
| 2 | Plugin: bỏ `Tiến độ`, `mac_dinh`, lệnh mới, cập nhật hợp đồng | plugin | 1 |
| 3 | App: `ViewDef.default`, menu, chuột phải, `ViewOp` | app | 2 (cần hợp đồng mới; test dùng plugin giả) |
| 4 | Xóa `Tiến độ2` khỏi `%LOCALAPPDATA%\ahw-plugin-teams\che-do-xem.json` (sao lưu trước) | dữ liệu thật | 2 phát hành |
| 5 | Bước 9: click thử, 2 theme, 375 px | app | 3 |

Plugin và app độc lập nhau về build: app đọc `mac_dinh` vắng thì coi như `false`, plugin cũ vẫn chạy với app mới (không có nhãn mặc định, mục chuột phải gọi lệnh không có sẽ báo lỗi; chấp nhận vì hai bản phát hành cùng lúc). Cho phép gộp bước 2 và 3 vào một đợt phát hành.

## Test cần khóa ở bước 7 (QA duyệt)

Plugin (`teams-graph`, `teams-plugin`):
- `ds_che_do_xem` chỉ có `ALL` và các chế độ đã lưu, đúng một `mac_dinh: true`; tên `Tiến độ` đặt được.
- Vắng `che_do_xem`: dùng `mac_dinh`; tên mặc định không còn thì `ALL` và có `ghi_chu`; `che_do_xem: "Tiến độ"` cũ thì `ALL` cộng `ghi_chu`.
- `mac_dinh`, `bo_mac_dinh`, `ghi_de`: đúng, và lỗi cho `ALL`, tên không có, bộ ba sai.
- `doi_ten` theo kịp `mac_dinh`; `xoa` bỏ `mac_dinh`; tệp cũ không có khóa `mac_dinh` vẫn đọc được; tệp hỏng không bị ghi đè.

App (`ahw-core`, `ahw-app`, `tools/check-ui.mjs`):
- `views_of` đọc `mac_dinh`; plugin cũ không có khóa vẫn chạy.
- `view_options` hiện nhãn "Mặc định"; không còn `Tiến độ` (BG-107 hiện đòi `["ALL", "Tiến độ", …]`, đổi theo spec).
- Menu chuột phải: mục nào hiện khi nào (đã mặc định hay chưa, `ALL` hay đã lưu, đã đổi bộ ba hay chưa, tag và tìm kiếm không tính).
- `ViewOp::stdin` cho ba thao tác mới.

Bước 9 (click thử, không viết thành test): vào tab đơn, đặt mặc định, đóng và mở lại tab, thấy chế độ mặc định; "Lưu bộ lọc" trên chế độ đã lưu và trên `ALL`; dark và light, 375 px.

## Rủi ro

- **Hợp đồng nằm ở repo app** (`docs/specs/G14-v2/hop-dong.md`) nhưng plugin ở repo khác: sửa hợp đồng ở PR app, PR plugin ghi dẫn chiếu. Không để hai bản lệch nhau.
- **Test cũ đòi `Tiến độ`** (BG-107 và các test plugin): sửa vì spec đổi, ghi rõ trong PR, PO đã duyệt qua spec điều 1.2.
- **`che-do-xem.json` dùng chung** giữa app thật và bản thử (đường dẫn trong `%LOCALAPPDATA%` không đổi theo `USERPROFILE`): đặt mặc định ở bản thử cũng đặt cho app thật.
- **Chuột phải trên hộp chọn**: `on_context` đã có nhưng chưa dùng ở menu chế độ xem; kiểm phím Menu và Shift+F10 như tag.
