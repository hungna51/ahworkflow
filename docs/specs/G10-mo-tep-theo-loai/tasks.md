# Tasks G10 (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc là một issue, một nhánh, một PR vào `staging`, dưới 1500 dòng. Test của từng việc ở [tests.md](tests.md); viết test trước, thấy đỏ, rồi mới viết code. Chuẩn hóa chạy `cargo` với `-j 4` và `node tools/app-css/build.mjs`.

## Lõi luật mở & Trang Cài đặt

- **B1. Luật mở trong `Settings`, kiểm đuôi/`.exe` và trang Cài đặt `"Files"`.**
  - `crates/ahw-core/src/settings.rs`: thêm `FileOpenRule { ext, program }` và `Settings.file_open_rules` với `deserialize_file_open_rules` đọc chịu lỗi (mảng không hợp lệ hoặc phần tử sai chuẩn hóa bị bỏ qua riêng kèm log cảnh báo, không làm mất luật hợp lệ hay các trường `Settings` khác; điều 11, 25, N6).
  - `crates/ahw-app/src/files_open.rs` (mới):
    - `normalize_ext(raw)`: cắt khoảng trắng hai đầu, bỏ tối đa một dấu chấm đầu (`strip_prefix('.')`), đổi chữ thường; từ chối rỗng, có khoảng trắng, có `.` còn lại, có `\`, `/`, `:`, hoặc dài > 20 ký tự; không cấm `.exe`/`.bat`/`.cmd` (điều 3, 4, 41).
    - `ext_of_filename(name)`: phần sau dấu chấm cuối đổi thường; `None` nếu không có dấu chấm, chỉ có dấu chấm đầu (`.gitignore`), hoặc rỗng sau dấu chấm (điều 18, 19).
    - `check_program(path)`: kiểm tệp tồn tại trên đĩa và có đuôi `.exe` (không phân biệt hoa thường), trả đường dẫn đầy đủ sạch (điều 6).
    - Trait `ProgramRunner` và `SystemRunner` chạy `Command::new(exe).arg(file).spawn()` không qua shell và không `.wait()` (N2, N3). Trait `PickProgram` (hộp chọn `.exe`).
  - `crates/ahw-app/src/settings.rs`: thêm `Page::Files` ngoài `Page::ALL` (`data-role="settings-nav-files"`, P6); `FilesSettingsPage` (trạng thái rỗng, thêm luật với ô đuôi + chọn `.exe`, hủy không thêm, xác nhận thay khi trùng đuôi, danh sách cắt đường dẫn có `title`, dấu đỏ `"không tìm thấy chương trình"` nếu `.exe` mất trên đĩa, nút Đổi chương trình và Xóa, lỗi tại ô có `role="alert"`).
  - `crates/ahw-app/src/strings.rs`, `assets/app.css`, `a11y.rs`: chuỗi tiếng Việt dùng `"module"` (không dùng `"khối"`), theme sáng/tối và cửa sổ 375 px không cuộn ngang, trợ năng.
  - Tests `FL-G10-01` đến `FL-G10-18`.

## Khung Files

- **B2. Khung Files dùng luật mở (tab xem nhanh, menu chuột phải, bấm đúp, `Ctrl+Enter`).**
  - `crates/ahw-app/src/files_menu.rs`: thêm `OPEN_WITH = "open_with"`, `Icon::OpenWith`, nối mục thứ 3 (`Target::File`) đứng cuối sau `COPY` (điều 20).
  - `crates/ahw-app/src/files_model.rs`: `open_with_rule`, cập nhật `run_menu` với `&[FileOpenRule]` và `&dyn ProgramRunner` (mục `OPEN_WITH`: chỉ cho tệp, kiểm `plain(rel)` và tồn tại tệp, có luật -> `ProgramRunner::run`, không luật -> `OpenFolder::open_file`; không mở tab; giữ đường mặc định im lặng theo điều 42).
  - `crates/ahw-app/src/files_dock.rs`: nhận `file_open_rules` cập nhật động từ `SettingsStore` (điều 12); `PreviewView` hiện nút `"Mở bằng <tên .exe bỏ đuôi>"` cho mọi `Body` có luật (và giữ nút mặc định cho `Other | Binary | ImageTooBig`, điều 14, 15, 17); `tree_row` thêm `ondoubleclick` chỉ ở `Kind::File` -> `DoubleClickFile` (không mở tab thứ 2, có luật -> chạy 1 lần, không luật -> không làm gì; thư mục/`OutsideLink`/dải tab/Mở nhanh/gần đây giữ nguyên, P4); `TreeKey::CtrlEnter` trong `on_key` (`File`: mở/chọn tab + chạy như bấm đúp; `Dir`: như `Enter`, không đổi `Enter`); vẽ icon `Icon::OpenWith` và vùng thông báo lỗi (`role="alert"`) khi thiếu `.exe`/lỗi `spawn`/mất tệp (điều 22–24, 39).
  - Sửa 3 test khóa `g6c_c1`, `g6c_c2`, `g6c_c8` **chỉ phần đếm và so mục menu của tệp** (2 -> 3 mục; đúng ngoại lệ PO đã cho ở bước 2).
  - `crates/ahw-app/src/strings.rs`, `a11y.rs`: chuỗi và test trợ năng cho nút mới & mục menu thứ 3.
  - Tests `FL-G10-19` đến `FL-G10-38`.

## Bước 9

- **B3. Thử tay trên ứng dụng & viết `docs/specs/G10-mo-tep-theo-loai/converge.md`.**
  - Kiểm ở theme sáng, theme tối, cửa sổ 375 px, mở tệp bằng chương trình ngoài thật, mở tệp từ tab plugin/Mở nhanh, khởi động lại app còn luật (`FL-G10-M1` đến `FL-G10-M4`).

## Thứ tự

```text
B1 → B2 → B3
```

B2 dùng `FileOpenRule`, `ext_of_filename`, `ProgramRunner` và `Settings.file_open_rules` từ B1 nên làm tuần tự B1 rồi B2.

## Bước 6: Analyze

Soát lệch giữa `spec.md` (điều 1 đến 42, N1 đến N6, Q1 đến Q7, P1 đến P6), `plan.md`, `tasks.md` và `tests.md` ngày 2026-12-16:

| # | Mục soát | Kết quả |
|---|---|---|
| 1 | Điều 3–4 (chuẩn hóa dấu chấm đầu) giữa `spec.md` và `plan.md` | Khớp theo `plan.md`: `normalize_ext` bỏ tối đa 1 dấu chấm đầu (`strip_prefix('.')`) rồi từ chối `.` còn lại, để `..dxf` báo lỗi "có dấu chấm ở giữa" như điều 4 (`FL-G10-01`). |
| 2 | Điều 1 + `P6` (`Page::Files` và các test 7 trang của `Page::ALL`) | Khớp: đặt `Page::Files` ngoài `Page::ALL` với `data-role="settings-nav-files"`, kiểm ở `FL-G10-08` và giữ nguyên toàn bộ `e05`, `u17`, `as29`, `v34_05`, `pl26`. |
| 3 | Điều 20 + `N1` + `N1a` (`g6c_c1`, `g6c_c2`, `g6c_c8`) | Khớp: phạm vi sửa khóa ở B2 chỉ đổi danh sách/số mục menu của tệp từ 2 thành 3, giữ nguyên menu thư mục và test khác (`FL-G10-21`, `FL-G10-38`). |
| 4 | Điều 21 (tệp mở từ nút của module, tab plugin, Mở nhanh) | Khớp: cả ba đường đều gọi `DockModel::open_file` / `open_ref` mở tab xem nhanh trong `FilesDock`, nên `PreviewView` tự áp `file_open_rules` cho chúng (kiểm trong `FL-G10-22`). |
| 5 | Điều 28 (trợ lý AI, Phòng AI, công cụ, plugin không đọc/đổi luật mở) | Khớp: chỉ UI trang Cài đặt `"Files"` sửa `file_open_rules`; kiểm `assistant/tools.rs` không có công cụ nào động tới `file_open_rules` (`FL-G10-32`). |
| 6 | Điều 29 + `P4` (chỉ chạy chương trình từ 4 đường; hover/focus/1-click/Enter/mở lại app không chạy) | Khớp: kiểm đầy đủ ở `FL-G10-23`, `24`, `26`, `27`, `33`, `35`. |

Mọi điều 1–42 và N1–N6 đều đã gắn việc và có test trong `tests.md`. Còn 3 điểm đọc mã UI chi tiết ghi ở mục `"Chưa biết"` của `plan.md` sẽ xác nhận lúc mở tệp làm B1/B2 mà không đổi thiết kế.
