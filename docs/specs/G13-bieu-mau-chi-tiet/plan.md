# G13: Plan (bước 3)

Trạng thái: **chờ tech lead (PO) duyệt.** Làm theo `spec.md`: điều 1 đến 24, N1 đến N5 và mục "Đã chốt ở bước 2".

Đọc code tại AHW `staging` cf13b80 và plugin `main` 19c7b11 (17/12/2026). Đã đọc thử dữ liệu thật của một danh sách đơn trên SharePoint (chỉ đọc, chương trình nháp, không commit). Kết quả ở mục 2.

## 1. Kiến trúc

Không có thư viện mới. Chia theo đúng ranh giới G8:

- **Lõi `ahw-core/src/plugin_tab.rs`:** đọc và kiểm JSON `form` thành kiểu Rust, cắt theo giới hạn, che bí mật. Đây là phần duy nhất biết hình dạng JSON.
- **Giao diện `ahw-app/src/plugin_tab.rs`:** vẽ biểu mẫu, giữ trạng thái sửa, chạy lệnh `save` và `open` bằng đúng đường chạy nút của G8 (`Panel::start`, `execute`).
- **Plugin `teams-graph`:** module mới `bieu_mau.rs`: đọc định dạng biểu mẫu và định dạng cột của SharePoint, chuyển thành mô tả biểu mẫu trung lập.
- **Plugin `teams-plugin/src/tab_chi_tiet.rs`:** dựng JSON `form` cho đơn; thêm lệnh lưu và lệnh mở tệp.

## 2. Dữ liệu thật của SharePoint (đã đọc)

- **Định dạng biểu mẫu** nằm ở loại nội dung của danh sách: REST `{web}/_api/web/lists(guid'{id}')/contenttypes?$select=Name,ClientFormCustomFormatter`. Giá trị là một chuỗi JSON có ba khóa, mỗi khóa lại là một chuỗi JSON: `headerJSONFormatter`, `bodyJSONFormatter`, `footerJSONFormatter`.
  - **Thân:** `{"sections":[{"displayname":"…","fields":["<tên hiển thị cột>", …]}]}`. Ô ghi theo **tên hiển thị** (`Title`), không theo tên trong (`InternalName`).
  - **Đầu:** JSON định dạng cột đầy đủ của SharePoint:
    - `elmType`, `style.background-color`;
    - một `img` trỏ vào ảnh trên site;
    - hai `div` chữ: chữ thường, hoặc biểu thức `='No. ' + [$Title]`.
  - **Chân:** dải cảnh báo, chỉ hiện khi một cột có chữ (`display: =if([$Note] == '', 'none', 'flex')`).
- **Danh sách cột:** `{web}/_api/web/lists(guid'{id}')/fields?$filter=Hidden eq false&$select=InternalName,Title,TypeAsString,ReadOnlyField,CustomFormatter`. Các kiểu gặp: `Text`, `Note`, `Number`, `DateTime`, `Choice`, `MultiChoice`, `User`, `UserMulti`, `Attachments`, cùng các cột hệ thống chỉ đọc.
- **Màu lựa chọn:** `CustomFormatter` của cột lựa chọn theo mẫu chuẩn `"templateId":"BgColorChoicePill"`. Lớp CSS được chọn bằng chuỗi toán tử `{"operator":":","operands":[{"operator":"==","operands":["[$cột]","<giá trị>"]},"sp-css-backgroundColor-Bg<Tên> …", <phần còn lại>]}`. `MultiChoice` dùng `forEach` với `[$__INTERNAL__]`.
- **Cột người** có thể có định dạng riêng, kiểu `style.background-color` dạng `#hex` ở phần tử gốc.

## 3. Phần A: AHW

### 3.1 Lõi (`ahw-core/src/plugin_tab.rs`)

- Thêm `TabBody::Form(Form)`. Nhánh `"form"` trong hàm đọc kiểu hiển thị dùng được cả ở màn hình gốc và trong `sections`.
- Các kiểu mới:
  - `Form { header: Option<FormHeader>, groups: Vec<FormGroup>, save: Option<FormCommand>, truncated: bool }`
  - `FormHeader { title, subtitle, color: Option<Rgb>, link: Option<String> }`
  - `FormGroup { title, fields: Vec<Field> }`
  - `Field { name, label, kind: FieldKind, value: FieldValue, choices: Vec<Choice>, editable, placeholder, icon: Option<IconName>, open: Option<Vec<String>> }`
  - `FieldKind`: `Text`, `Multiline`, `Number`, `Date`, `Choice`, `MultiChoice`, `Person`, `Link`, `Files`.
  - `FieldValue`: `Empty`, `Text(String)`, `Number(f64)`, `Date(NaiveDate)`, `Many(Vec<String>)`, `Files(Vec<FileRef{name, value}>)`.
- **Kiểm (điều 15):**
  - `name` không trống và không trùng trong một biểu mẫu;
  - `kind` thuộc danh sách trên;
  - `value` đúng kiểu theo `kind`; ngày theo `YYYY-MM-DD`;
  - màu theo `#rrggbb`;
  - `link` phải bắt đầu bằng `https://`.
  Sai thì trả `TabError::Shape` nêu tên ô, như các kiểu khác của G8.
- **Giới hạn (điều 14):** 20 mục, 200 ô, 200 lựa chọn mỗi ô. Thừa thì cắt và đặt `truncated`.
- **Che bí mật (điều 16):** áp lên mọi chuỗi của `Form` bằng hàm che sẵn có của G8.
- **Lệnh:** `save.command` và `open.command` qua cùng kiểm lệnh như nút của G8 (chỉ trong thư mục plugin hoặc `PATH`).
- **stdin:** lưu gửi `{"inputs": {...}}`, nhiều lựa chọn là mảng; mở tệp gửi `{"file": "<value>"}`. Hàm `run_screen` không đổi; app dựng stdin.

### 3.2 Giao diện (`ahw-app/src/plugin_tab.rs`, tệp mới `ahw-app/src/plugin_form.rs`)

- `plugin_form.rs` giữ component `FormView`. Lý do tách tệp: `plugin_tab.rs` đã gần 1900 dòng.
- **Bố cục (điều 4, 5, N3):**
  - lưới CSS `grid-cols-1 sm:grid-cols-2 lg:grid-cols-3`, ngưỡng đổi theo bề rộng vùng tab bằng container query (`@container`);
  - `multiline` và `files` dùng `col-span-full`;
  - không đặt chiều rộng cứng.
- **Nhãn màu (điều 6, 7):**
  - chữ sáng hay tối chọn theo độ sáng tương đối của nền (công thức WCAG), ngưỡng là chữ nào cho tương phản cao hơn;
  - nền có tương phản dưới 1,5 so với `--surface` của theme thì thêm viền `--border-c`;
  - hàm `pill_colors(bg) -> (fg, border)` có test riêng.
- **Thẻ người:** vòng tròn chữ cái đầu và tên; có `color` thì dùng làm nền, như nhãn màu.
- **Biểu tượng:** bộ có sẵn của AHW, mỗi `FieldKind` một biểu tượng mặc định. `icon` chỉ chọn trong bộ đó.
- **Sửa (điều 9 đến 13):**
  - Trạng thái `FormEdit { open: BTreeSet<String>, values: BTreeMap<String, FieldValue> }` nằm trong `Panel` của tab. Lỗi lưu giữ nguyên `values` (điều 11).
  - Ô nhập dùng lại các ô của G8 (`text`, `multiline`, `number`, `date`, `choice`).
  - Thêm `multichoice` (danh sách hộp chọn) và `person` (ô gõ để lọc, rồi danh sách chọn).
  - "Sửa tất cả" mở mọi ô `editable`.
  - Lưu chỉ gửi ô có giá trị khác `value` ban đầu. Không có ô nào đổi thì nút Lưu bị khóa.
  - Lưu chạy qua `Panel::start` với `Target::Save`, mở tệp qua `Target::Open(value)`, nên khóa nút và giữ màn hình đúng G8 điều 10 và 11.
  - Phím: Esc là Hủy, Ctrl+Enter là Lưu (N2).
- **Sao chép liên kết:** nút ở đầu biểu mẫu; chép bằng clipboard của Dioxus desktop (`eval` của webview), như nút chép đường dẫn của khung Files (G6c).
- **Chữ giao diện mới:** `strings.rs`, tiếng Việt: "Sửa tất cả", "Lưu", "Hủy", "Sao chép liên kết", "Đã chép liên kết", "Nhập giá trị", "Đã ẩn bớt …".
- `app.css` dựng lại bằng `tools/app-css`.

## 4. Phần B: plugin Teams

### 4.1 `teams-graph/src/bieu_mau.rs` (mới)

- `async fn bieu_mau_cua_list(n: &Nguon) -> MoTaBieuMau`:
  - gọi hai REST ở mục 2;
  - nhớ kết quả theo `list_id` trong tiến trình của plugin (N4). Mỗi lệnh tab là một tiến trình mới, nên nhớ trong một tệp tạm dưới thư mục dữ liệu của plugin, sống 10 phút.
- **Đọc thân:** đổi tên hiển thị trong `sections` thành tên trong qua danh sách cột. Tên không khớp cột nào thì bỏ, không lỗi.
- **Đọc đầu (tập con có chủ ý, điều 18 và "Ngoài phạm vi"):**
  - `style.background-color` của phần tử gốc thành `color`;
  - các `txtContent` theo thứ tự: chữ nhỏ đầu tiên thành `subtitle`, chữ lớn tiếp theo thành `title`;
  - biểu thức chỉ nhận dạng ghép `'chữ' + [$Cột] + …`; dạng khác thì bỏ phần tử đó;
  - bỏ qua `img` và biểu tượng.
- **Màu lựa chọn:**
  - duyệt `CustomFormatter`, gom cặp (giá trị trong `==`, lớp `sp-css-backgroundColor-Bg<Tên>` ngay sau);
  - đổi `<Tên>` thành mã màu bằng bảng cố định trong code (Lavender, MintGreen, CornflowerBlue, LightGray, LightBlue, Coral, Gold, Orange, Cyan, Red, Green, Yellow, Pink, Purple, Blue, Gray…);
  - lớp lạ thì dùng màu trung tính.
  - Cột người: lấy `style.background-color` dạng `#hex` của phần tử gốc nếu có.
- **Không có định dạng biểu mẫu:** một mục gồm mọi cột không ẩn, không chỉ đọc hệ thống, theo thứ tự REST trả về.

### 4.2 `teams-plugin/src/tab_chi_tiet.rs`

- **Khung đầu** của `sections` là `form`:
  - đổi kiểu cột thành `kind` theo điều 20;
  - `editable` = cột không `ReadOnlyField` và tài khoản có quyền sửa. Quyền lấy từ quyền của mục (`effectiveBasePermissions` của mục, bit EditListItems) và gọi chung với lệnh đọc mục;
  - lựa chọn của ô người lấy từ thành viên nhóm, cùng nguồn với "Tag người";
  - `header.link` là đường dẫn mở mục: `{list_url}/DispForm.aspx?ID={id}`.
- **Lệnh mới:**
  - `tab chi-tiet luu <nguồn> <id>` đọc `inputs` rồi gọi đường ghi sẵn có của "Sửa đơn" trong `ghi.rs` (ghi nhãn tài khoản);
  - `tab chi-tiet mo-tep <nguồn> <id>` đọc `file`, tải về thư mục tải tệp nếu chưa có, rồi trả màn hình kèm đường dẫn để AHW mở trong khung Files (G8 điều 40).
- **Bỏ (điều 24):** khung chữ "Thông tin & Sửa đơn", bảng "Cột của đơn", nút "Sửa đơn". Giữ khung tệp và chuỗi tin.
- **Ngân sách 12 khung (G8):** biểu mẫu là 1 khung, nên không đổi tổng số khung hiện nay.

## 5. Ảnh hưởng tới test đã khóa

- G8 (`tests.md` của G8, khóa 16/12): không đổi hành vi cũ, nên không sửa test nào (N1). Có thể phải thêm `Form` vào một `match` đầy đủ trong test. Việc đó không đổi điều test kiểm.
- Plugin: các test khóa của màn chi tiết (`i_gd_*`) có thể đang kiểm bảng "Cột của đơn" hoặc nút "Sửa đơn". Bước 6 (Analyze) sẽ liệt kê đúng các dòng bị chạm. Sửa test khóa thì phải xin PO trước, nêu từng dòng.

## 6. Chia việc (mỗi PR dưới 1500 dòng)

| Việc | Repo | Nội dung |
|---|---|---|
| A1 | AHW | Lõi: kiểu `Form`, đọc, kiểm, giới hạn, che bí mật |
| A2 | AHW | Giao diện chỉ xem: bố cục, nhãn màu, thẻ người, tệp, nút chép liên kết |
| A3 | AHW | Sửa: từng ô, Sửa tất cả, Lưu và Hủy, phím, lỗi giữ giá trị, mở tệp |
| B1 | plugin | `bieu_mau.rs`: đọc định dạng biểu mẫu và cột, bảng màu, bộ nhớ đệm |
| B2 | plugin | Màn chi tiết dùng `form`, lệnh `luu` và `mo-tep`, bỏ phần cũ |
| C  | cả hai | Bước 9: thử trên app thật với tenant thật; hai theme và 375 px; `converge.md` |

Thứ tự: A1 rồi A2 rồi A3. B1 làm song song với A. B2 cần A1 và B1.

## 7. Test (viết ở bước 7, khóa trước khi code)

- **Lõi:** bảng JSON đúng và sai cho từng điều 1, 2, 14, 15, 16.
- **Giao diện:** dựng HTML bằng `dioxus_ssr` như G8:
  - lưới và `col-span-full`;
  - nhãn màu và hàm `pill_colors`;
  - "Sửa tất cả", Lưu khóa khi không đổi, stdin chỉ gồm ô đổi;
  - lỗi giữ giá trị, Esc và Ctrl+Enter;
  - tên truy cập (`a11y`).
- **Plugin:** server giả (như `i_tl`) trả `ClientFormCustomFormatter` và `fields` mẫu. Dữ liệu mẫu tự đặt, không chép của tenant thật (N5). Kiểm:
  - mục và thứ tự ô; tên hiển thị không khớp thì bỏ;
  - đầu biểu mẫu: màu và biểu thức ghép;
  - màu lựa chọn của `Choice` và `MultiChoice`; lớp lạ dùng màu trung tính;
  - danh sách không có định dạng;
  - `luu` gửi đúng cột; `mo-tep` tải một lần.
- **Thử tay:** hai theme, 375 px, đơn có 30 cột và 20 tệp (N4).

## 8. Câu hỏi cho tech lead

- **Q-plan-1. Chân biểu mẫu.** Danh sách thật có chân biểu mẫu là dải cảnh báo đỏ, chỉ hiện khi cột Note có chữ. Spec chưa có chân. Đề xuất: **thêm** vào phần A một `footer` dạng `{text, color}` tùy chọn. Plugin chỉ điền khi điều kiện hiện của chân là dạng `if([$Cột] == '', 'none', …)` và cột đó có chữ; chữ lấy như đầu biểu mẫu.
- **Q-plan-2. Ảnh ở đầu biểu mẫu** (linh vật của site). Spec để ngoài phạm vi. Đề xuất: **giữ ngoài phạm vi**. Ảnh nằm trên SharePoint cần đăng nhập mới tải được; muốn có thì G8 phải nhận ảnh qua tệp như tin nhắn, việc đó để sau.
- **Q-plan-3. Bộ nhớ đệm định dạng 10 phút** (N4). Đổi định dạng trên SharePoint thì tối đa 10 phút sau mới thấy. Đề xuất: **đồng ý**; nút "Làm mới" của màn chi tiết thì bỏ qua bộ nhớ đệm.
