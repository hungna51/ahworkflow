# G10: Plan — Mở tệp theo loại bằng ứng dụng đã chọn, cho khung Files (bước 3)

Trạng thái: **chờ PO duyệt bước 3 (chốt thêm P4, P6).** Chưa viết code hay test cho G10 cho tới khi bước 7 (bảng test) được khóa.

## Mục tiêu kỹ thuật & Ràng buộc

- Giữ nguyên mọi test đã khóa trước G10 (`FL-15`, `FL-19`, `FL-20`, các test G6b/G6c còn lại, các test `Page::ALL` của Cài đặt).
- **Ngoại lệ duy nhất PO đã cho ở bước 2:** ở bước 7 của G10, được sửa ba test `g6c_c1` (`files_menu.rs`), `g6c_c2` (`files_menu.rs`) và `g6c_c8` (`files_dock.rs`), chỉ phần đếm và so mục menu của tệp (từ 2 thành 3 mục). Không đổi phần thư mục hay các test khác.
- Không thêm thư viện ngoài. Không chạm khung Files theo hướng ghi/xóa/đổi tên tệp người dùng; không chạy qua shell (`cmd /c`).
- Chuẩn hóa dùng `cargo ... -j 4` và `node tools/app-css/build.mjs`.

## Quyết định kỹ thuật (kèm điểm xin PO xác nhận P4, P6)

1. **Lưu luật mở trong `ahw-core::settings::Settings` (`settings.json`), đọc chịu lỗi (điều 11, 25, N6).**
   - Thêm cấu trúc dữ liệu `FileOpenRule { pub ext: String, pub program: String }` và trường `#[serde(default, deserialize_with = "deserialize_file_open_rules")] pub file_open_rules: Vec<FileOpenRule>` vào `Settings` (`crates/ahw-core/src/settings.rs`).
   - Tại sao chọn `Settings` (`settings.json`) thay vì `FilesDockState` (`files-dock.json`):
     - `SettingsStore` đã có sẵn `watch::channel<Settings>` phát thay đổi trực tiếp qua mọi cửa sổ/khung đang mở, giúp điều 12 (thêm/đổi/xóa luật có tác dụng ngay trên các tab đang mở không cần khởi động lại) chạy tự nhiên.
     - Trợ lý AI và plugin không đọc/sửa `Settings.file_open_rules` (điều 28).
   - **Giải pháp cho điều 25 & N6 (luật hỏng không làm hỏng `settings.json`):** `deserialize_file_open_rules` giải mã qua `serde_json::Value`:
     - Nếu `file_open_rules` không phải mảng: bỏ qua toàn bộ, giữ `Vec::new()` và ghi cảnh báo ra log (`eprintln!`).
     - Với từng phần tử: kiểm tra chuẩn hóa `ext` và định dạng `program`; phần tử nào sai dạng hoặc sai đuôi thì bỏ qua riêng phần tử đó, giữ lại các luật hợp lệ và các trường khác (`theme`, `accent`, `open_tabs`, …) trong `settings.json`.
   - Khi lưu qua UI trang Cài đặt, viết bằng `SettingsStore` (`write_atomic`).

2. **Chuẩn hóa đuôi tệp, kiểm chương trình `.exe` và so khớp đuôi (điều 3, 4, 6, 18, 19, 41).**
   - Viết hàm thuần (không đụng đĩa) trong module mới hoặc trong `ahw-core/src/settings.rs` / `crates/ahw-app/src/files_open.rs`:
     - `normalize_ext(raw: &str) -> Result<String, ExtError>`: `trim()`, bỏ **một hoặc nhiều dấu chấm đầu** hay đúng một dấu chấm đầu? Đọc spec điều 3: *"bỏ khoảng trắng hai đầu, bỏ dấu chấm đầu, đổi sang chữ thường"* (`trim().trim_start_matches('.')` → kiểm tra với điều 4: `a..b` hay `..dxf`: nếu sau `trim_start_matches('.')` còn chứa `.` thì từ chối "có dấu chấm ở giữa"). Theo điều 4, từ chối kèm thông báo tiếng Việt rõ lý do nếu:
       - rỗng sau chuẩn hóa;
       - chứa khoảng trắng (`chars().any(char::is_whitespace)`);
       - chứa `.` còn lại sau khi bỏ dấu chấm đầu;
       - chứa `\`, `/` hoặc `:`;
       - `len() > 20` (đếm theo ký tự `chars().count() > 20`).
     - Không có danh sách đuôi cấm (điều 41: `exe`, `bat`, `cmd` hợp lệ).
     - `ext_of_filename(name: &str) -> Option<String>` (điều 18, 19): tìm `rfind('.')`; nếu không có hoặc dấu chấm đứng ở vị trí 0 (`.gitignore`) hoặc rỗng sau dấu chấm (`file.`), trả `None`; ngược lại trả phần sau dấu chấm cuối cùng đổi sang `to_ascii_lowercase()`.
     - `check_program(path: &Path) -> Result<PathBuf, ProgramError>` (điều 6): kiểm tra đường dẫn tồn tại là tệp (`path.is_file()`), có phần mở rộng `.exe` (`eq_ignore_ascii_case("exe")`), và chuẩn hóa thành đường dẫn đầy đủ (dùng `dunce`/`fs::canonicalize` hoặc `env::current_dir` nhưng giữ sạch tiền tố `\\?\` trên Windows để hiển thị & chạy gọn).
   - Mỗi đuôi có tối đa 1 luật (điều 5): khi thêm đuôi đã có trong `file_open_rules`, giao diện chuyển sang bước xác nhận "Đổi chương trình cho đuôi `.ext`?" (`ConfirmCard` hoặc thẻ xác nhận nhỏ tại dòng thêm luật) trước khi ghi đè; bấm Hủy thì giữ luật cũ.

3. **Trang Cài đặt mới `"Files"` — chốt điểm P6 ngoài `Page::ALL` (`crates/ahw-app/src/settings.rs`).**
   - **Kiểm chứng từ mã hiện tại:** `e05_language_page_...` (`settings.rs:869`), `u17_the_update_page_is_last...` (`settings.rs:967`), `as29` (`assistant_page.rs:497`), `v34_05` (`settings.rs:1234`), `pl26` (`plugins_page.rs:1354`) đều khóa `Page::ALL` có đúng **7 phần tử**, phần tử cuối là `Page::Update`, và nút có `data-role="settings-nav"` đếm đúng **7**.
   - **Đề xuất cho P6 (nhờ PO duyệt ở bước 3):** thêm `Page::Files` vào `enum Page`, nhưng **đặt ngoài `Page::ALL`**, giống cách `Page::Plugins` đang làm (`settings.rs:483`), với `data-role="settings-nav-files"`, nhãn `"Files"` (từ `strings.rs`: `"settings.files"`). Trong thanh trái của Cài đặt (`SettingsFrame`), nút `Files` nằm ngay sau `Page::Plugins` (hoặc trước `Page::Plugins` — vẫn ngoài `Page::ALL` nên giữ nguyên mọi test khóa mà không cần sửa test cũ nào).
   - Giao diện trang `Files` (`FilesSettingsPage` + controller thuần dễ test không cần hộp thoại OS):
     - Trạng thái rỗng (điều 9): hiện dòng nói mọi tệp đang mở bằng ứng dụng mặc định của Windows.
     - Ô nhập đuôi tệp + nút chọn chương trình `.exe` (qua trait `PickProgram`, bản thật dùng `rfd::FileDialog::new().add_filter(..., &["exe"]).pick_file()`, bản test dùng fake — điều 2, 6, 30). Hủy hộp chọn không thêm gì. Lỗi nhập đuôi hiện ngay tại ô với `role="alert"`.
     - Nếu đuôi đã có luật (điều 5): hiện thẻ/khối xác nhận tại chỗ ("Đã có luật cho `.ext`… Đổi chương trình?"), có nút Xác nhận và Hủy, dùng được bằng bàn phím.
     - Danh sách luật (điều 7, 8, 10, 31): mỗi dòng hiện đuôi (`.ext`), tên chương trình (`foo.exe`), đường dẫn đầy đủ cắt bằng `truncate` kèm thuộc tính `title` đầy đủ, cảnh báo đỏ `"không tìm thấy chương trình"` nếu `!Path::new(&rule.program).is_file()` lúc vẽ (không tự xóa luật), nút **Đổi chương trình** (mở chọn `.exe` mới cho đuôi đó), và nút **Xóa** (xóa khỏi `Settings`). Giao diện hỗ trợ theme sáng/tối (biến `--surface`, `--border-c`, `--text`, `--text-muted`, `--err`) và cửa sổ 375 px (không cuộn ngang).

4. **Khởi chạy chương trình ngoài an toàn và không chặn UI (điều 16, 22, 23, 24, 27, N2, N3).**
   - Trừu tượng `OpenWith` (hoặc mở rộng `OpenFolder` / trait mới `ProgramRunner` dùng trong `files_model.rs` để test unit kiểm chứng chính xác chương trình + đúng 1 đối số đường dẫn):
     ```rust
     pub trait ProgramRunner {
         fn run(&self, program: &Path, file: &Path) -> io::Result<()>;
     }
     ```
   - Bản thật (`SystemRunner`): gọi `std::process::Command::new(program).arg(file).spawn().map(|_| ())`:
     - Truyền `file` thành đúng một `OsStr` argument (N2: không ghép chuỗi, không qua `cmd.exe`, an toàn với dấu cách, `&`, `%`, ngoặc kép).
     - Không `.wait()` (N3: không chặn UI dù app mở chậm).
     - Trước khi chạy kiểm tra lại đường dẫn gốc (`plain(rel)`, không nằm ngoài gốc / không phải `OutsideLink` — điều 27), `file.exists()` (điều 24), và `program.is_file()` (điều 22): nếu thiếu `program`, trả lỗi nêu rõ tên chương trình và đuôi tệp, không chạy `explorer`; nếu `spawn()` lỗi, trả lỗi kèm lý do hệ thống (`e.to_string()` — điều 23).
   - Lỗi từ đường "luật mở" ghi vào thông báo lỗi của khung Files (trạng thái lỗi riêng `role="alert"` hoặc `tree.notice` — tách biệt với "Mở bằng ứng dụng mặc định" khi không có luật, vì điều 42 giữ đường mặc định im lặng như hôm nay).

5. **Tab xem nhanh & Menu chuột phải trong `files_dock.rs`, `files_model.rs`, `files_menu.rs` (điều 14–21).**
   - `files_menu.rs`: thêm `pub const OPEN_WITH: &str = "open_with";`, `Icon::OpenWith`, mục `MenuItem { id: OPEN_WITH, label: "files.menu_open_with", icon: Icon::OpenWith, on: Target::File }` vào cuối `items()` (sau `COPY`). Khi vẽ icon `Menu` trong `files_dock.rs`, vẽ SVG cho `Icon::OpenWith`.
   - `DockModel::run_menu`: nhận thêm `&[FileOpenRule]` và `&dyn ProgramRunner` (hoặc một struct `Launchers { shell, runner, opener }` / phương thức riêng `run_menu_with`):
     - Với `SHOW`, `COPY`: giữ nguyên hành vi cũ (và kiểm tra `run_menu` cũ vẫn gọn cho test cũ nếu cần, hoặc truyền mặc định không có luật).
     - Với `OPEN_WITH`: chỉ áp cho tệp (`!is_dir`), kiểm `plain(rel)` & tồn tại tệp (điều 24, 27); tìm luật khớp `ext_of_filename`:
       - có luật → chạy qua `runner` (nếu thiếu `.exe` hoặc lỗi chạy → báo lỗi theo điều 22, 23);
       - không có luật → gọi `opener.open_file(&path)` (ứng dụng mặc định, không báo lỗi theo điều 42).
       - Không mở tab (điều 20).
   - `PreviewView` (`files_dock.rs:1059`): truyền `rules: &[FileOpenRule]` (đọc từ `SettingsStore` trong `FilesDock`, tự cập nhật ngay qua `watch` của `Settings`!).
     - Tìm luật theo đuôi tệp của `tab.file.rel`.
     - Nếu có luật: luôn hiển thị nút `"Mở bằng <tên .exe bỏ đuôi>"` (`data-role="files-open-rule"`, `Cmd::OpenExternalRule(index)`), áp dụng cho **mọi** `Body` (kể cả `Text`, `Json`, `Table`, `Image`, `Other`, `Binary`, `ImageTooBig`) — điều 14, 21.
     - Nếu thuộc `Body::Other | Body::Binary | Body::ImageTooBig`: **vẫn** giữ nút `"Mở bằng ứng dụng mặc định"` (`data-role="files-open-external"`, `Cmd::OpenExternal(index)`) — điều 15, 17.

6. **Bấm đúp & Ctrl+Enter trong cây (`files_dock.rs`, `files_model.rs` — mục F & P4).**
   - Chốt P1–P4 (P4 xin PO duyệt chính thức):
     - P4: bấm đúp ở dòng thư mục, `OutsideLink`, dải tab, danh sách Mở nhanh, danh sách tệp gần đây và trang cài đặt giữ nguyên như hôm nay.
   - `tree_row` (`files_dock.rs:1008`): trên `button` của dòng `Kind::File` (chỉ khi `!is_dir && entry.kind == Kind::File`), giữ `onclick` gọi `Cmd::OpenFile(rel.clone())`, và thêm `ondoubleclick`: gọi `Cmd::DoubleClickFile(rel.clone())`.
     - Lần bấm đầu đã chạy `OpenFile` mở/chọn đúng 1 tab xem nhanh (điều 34, 35).
     - `Cmd::DoubleClickFile(rel)`: **không** mở thêm tab; tra luật mở theo `ext_of_filename(&rel)`. Nếu có luật → chạy `runner` (báo lỗi nếu thiếu `.exe`/lỗi hệ thống, tab vừa mở giữ nguyên — điều 39); nếu không có luật → không làm gì (điều 36, không chạy `explorer`).
   - Phím `Ctrl+Enter` trong cây (`files_dock.rs`, `TreeKey` & `on_key`):
     - Thêm `TreeKey::CtrlEnter` (chỉ sinh ra khi `e.key() == "Enter"` và `e.modifiers().ctrl()` — không đổi `TreeKey::Enter` để `FL-19` nguyên vẹn).
     - Trong `on_key`:
       - `TreeKey::CtrlEnter` khi `is_dir`: trả `Act::Toggle(rel.clone())` (y như `Enter`, điều 38).
       - `TreeKey::CtrlEnter` khi `entry.kind == Kind::File`: trả `Act::RunDefault(rel.clone())` (hoặc `Act::DoubleClick(rel.clone())`). Trong `FilesDock`: gọi `open_file(&rel)` rồi thực hiện đúng logic của `DoubleClickFile(rel)` (mở/chọn 1 tab xem nhanh, rồi nếu có luật thì chạy chương trình của luật đúng 1 lần; nếu không có luật thì không chạy gì).

7. **Chuỗi giao diện tiếng Việt (`crates/ahw-app/src/strings.rs`).**
   - Thêm các khóa `settings.files`, `files.rules_*`, `files.menu_open_with`, `files.open_with_prog` (chứa `{app}`), `files.ext_*`, `files.prog_*`, đảm bảo toàn bộ tiếng Việt, không dùng chữ `"khối"` (test `g6a_01`).

## Cấu trúc mã dự kiến

| Tệp | Thay đổi |
|---|---|
| `crates/ahw-core/src/settings.rs` | `FileOpenRule`, trường `file_open_rules` với `deserialize_with` bỏ qua riêng luật hỏng + ghi log cảnh báo, giữ nguyên các trường khác (N6) |
| `crates/ahw-app/src/files_open.rs` (hoặc hàm thuần trong module riêng) | Chuẩn hóa/kiểm tra `ext`, `ext_of_filename`, kiểm `.exe`, trait `ProgramRunner` + `SystemRunner` (`Command::new(exe).arg(file)`), trait `PickProgram` |
| `crates/ahw-app/src/files_menu.rs` | Thêm `OPEN_WITH`, `Icon::OpenWith`, nối vào cuối `items()` với `Target::File` |
| `crates/ahw-app/src/files_model.rs` | `open_with_rule`, cập nhật `run_menu` cho `OPEN_WITH`, giữ `open_external` |
| `crates/ahw-app/src/files_dock.rs` | `PreviewView` hiện nút theo luật (kèm nút mặc định cho 3 loại cũ), `ondoubleclick` trên dòng tệp, `TreeKey::CtrlEnter` trong `on_key`, vẽ icon & xử lý lỗi ra thông báo |
| `crates/ahw-app/src/settings.rs` | Thêm `Page::Files` (ngoài `Page::ALL`, `data-role="settings-nav-files"`), `FilesSettingsPage` (thêm, đổi `.exe`, xóa, cảnh báo thiếu `.exe`, xác nhận ghi đè đuôi trùng) |
| `crates/ahw-app/src/strings.rs` | Chuỗi tiếng Việt cho trang Files và các thao tác mở bằng ứng dụng |
| `crates/ahw-app/src/a11y.rs` | Kiểm tên truy cập và thứ tự bàn phím cho trang `Files` trong Cài đặt, nút trên tab xem nhanh, và mục menu thứ 3 |

## Thứ tự làm dự kiến (sau khi qua bước 4 và chốt bảng test bước 7)

Ước lượng chia 2 hoặc 3 PR vào `staging` (mỗi PR dưới 1500 dòng):
1. **Lõi & luật mở + trang Cài đặt `"Files"`:** `ahw-core/src/settings.rs`, `files_open.rs`, `settings.rs`, `strings.rs`, `a11y.rs`.
2. **Khung Files dùng luật mở (tab, menu chuột phải, bấm đúp, Ctrl+Enter):** `files_menu.rs`, `files_model.rs`, `files_dock.rs`, `strings.rs`, `a11y.rs`, và 3 dòng đếm/so mục menu của `g6c_c1`, `g6c_c2`, `g6c_c8` (đúng phần PO đã cho phép).

## Rủi ro & Điểm cần PO chốt ở bước 3

1. **Điểm P4 (`spec.md`):** Xác nhận giữ nguyên hành vi bấm đúp cho thư mục, dòng liên kết ngoài gốc, dải tab, Mở nhanh, tệp gần đây và trang cài đặt.
2. **Điểm P6 (`spec.md`):** Xác nhận đặt `Page::Files` **ngoài `Page::ALL`** (như `Page::Plugins`), với `data-role="settings-nav-files"`, để giữ nguyên các test khóa đếm 7 trang trong `Page::ALL` (`e05`, `u17`, `v34_05`, `as29`, `pl26`).
3. **Thông báo lỗi ở khung Files khi chương trình không chạy được:** hiện tại `files-notice` dùng `role="status"`. Nếu lỗi mở tệp dùng vùng báo `role="alert"` (hoặc cập nhật role khi là lỗi) để screen reader đọc ngay (điều 30), sẽ cần kiểm tra lại không làm gãy test `g6c` trên `files-notice`.
4. **Dấu chấm đầu trong đuôi tệp:** chuẩn hóa `..dxf` nên tính là lỗi "có dấu chấm ở giữa" (từ chối ở ô nhập) thay vì tự cắt hết nhiều dấu chấm đầu; nếu PO đồng ý cách nghiêm ngặt này (`strip_prefix('.')` 1 lần trước khi kiểm còn `.` không), `a.tar.gz` vẫn khớp `gz` khi chọn tệp trên cây, còn gõ `.dxf` hoặc `dxf` ở ô cài đặt đều thành `dxf`.

## Lệch với spec

- **Chuẩn hóa dấu chấm đầu (so với spec điều 3–4):** spec điều 3 ghi "bỏ dấu chấm đầu", có thể hiểu là bỏ nhiều dấu chấm đầu. Plan đề xuất chỉ bỏ tối đa 1 dấu chấm đầu (`strip_prefix('.')`) rồi từ chối mọi `.` còn lại (nên `..dxf` báo lỗi "có dấu chấm ở giữa" đúng như spec điều 4 muốn tránh nhập nhầm). Nếu PO muốn giữ `trim_start_matches('.')`, chỉ cần đổi 1 dòng ở `normalize_ext`.
- **Trang Cài đặt `"Files"` đặt ngoài `Page::ALL` (P6):** không sai spec, nhưng ghi rõ vì ảnh hưởng tới vị trí nút trên thanh trái của Cài đặt (`Files` nằm nhóm ngoài `Page::ALL` cạnh `Plugins`) để không đụng các test đã khóa của `Page::ALL`.

## Chưa biết, phải tìm ra khi làm

- `FilesDock` hiện nhận cấu hình từ `SettingsStore` qua kênh `watch` hay đọc một lần lúc mở (chưa kiểm kỹ đoạn khởi tạo `FilesDock` trong `app.rs` / `files_dock.rs`).
- Trang `Plugins` đang dùng cơ chế nút ngoài `Page::ALL` ở `SettingsFrame` thế nào (chỉ đọc phần `enum Page` + test `e05` và `pl26`, chưa kiểm toàn bộ phần vẽ nút thanh trái trong `settings.rs`).
- Đổi `files-notice` hoặc thêm phần tử `role="alert"` cạnh cây tệp trong `files_dock.rs` có đụng selector của bộ test `g6c` trong `files_dock.rs` không (chưa kiểm từng test `g6c`).
- Cách `rfd` lọc đuôi `.exe` trên Windows 11 khi người dùng gõ `*.*` vào hộp thoại (vì vậy plan luôn chạy lại `check_program` sau khi hộp thoại trả đường dẫn).
