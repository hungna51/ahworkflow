# G6c: Plan

Trạng thái: đã duyệt (2026-12-16).

## Cách làm

Không thêm thư viện. Sửa trong `crates/ahw-app`.

1. **Danh sách mục** (`files_menu.rs`, file mới):
   - `struct MenuItem { id: &'static str, label: &'static str (khóa chữ), icon, on: Target }` với `Target { File, Dir, Both }`.
   - `fn items() -> Vec<MenuItem>`: hai mục `show_in_folder`, `copy_path`.
   - `fn for_entry(is_dir) -> Vec<MenuItem>`: lọc theo `Target`. Giao diện chỉ gọi hàm này.
   - Sau này plugin thêm mục: nối thêm vào `items()`. Giao diện menu không đổi.
2. **Hành động** (`files_model.rs`): `fn run_menu(&self, id, rel, shell: &dyn FileShell) -> Result<Notice, String>`.
   - `trait FileShell { fn reveal(&self, path) -> io::Result<()>; fn copy(&self, text) }`. Test dùng bản giả ghi lại lời gọi.
   - Bản thật: `explorer /select,<đường dẫn>` cho "Hiện trong thư mục"; `navigator.clipboard.writeText` qua `document::eval` cho "Chép đường dẫn" (đã dùng `document::eval` ở 5 chỗ).
   - Đường dẫn = gốc đang chọn + `rel`, kiểm bằng hàm chặn thoát gốc sẵn có (FL-15). File không còn thì trả lỗi, không gọi Explorer.
3. **Giao diện** (`files_dock.rs`):
   - `tree_row`: thêm `oncontextmenu` (chặn menu mặc định của WebView), gửi `Cmd::Menu(Some((rel, x, y)))`. Phím Menu và Shift+F10 trên dòng đang chọn gửi cùng lệnh, vị trí lấy theo dòng.
   - `FilesDock` giữ `Signal<Option<MenuAt>>`; `DockView` nhận `menu: Option<MenuAt>`.
   - Menu: `ul role="menu"` đặt `fixed` tại (x, y), kẹp trong cửa sổ; mục là `button role="menuitem"`; lớp phủ `fixed inset-0` bắt bấm ra ngoài (kiểu đang dùng cho danh sách mở nhanh). Esc qua `close_on_escape` như nút `+`.
   - Chọn mục: `Cmd::MenuRun(id, rel)`, đóng menu, ghi kết quả vào dòng báo `files-notice` sẵn có (`role="status"`).
4. **Chữ** (`strings.rs`): `files.menu`, `files.menu_show`, `files.menu_copy`, `files.copied`, `files.reveal_failed`.
5. **CSS**: chạy `node tools/app-css/build.mjs`.

## Rủi ro

- Nhỏ. Chỉ thêm, không đổi hành vi cũ. Chuột trái và bàn phím hiện có giữ nguyên.
- `explorer /select,` với đường dẫn có dấu phẩy: truyền đường dẫn thành một tham số riêng sau `/select,` (Explorer nhận dạng này); có test trên bản giả, và thử tay một thư mục có dấu phẩy ở bước 9.

## Nhánh và PR

Nhánh `feat/g6c-menu-chuot-phai` từ `staging` sau khi #414 gộp. Một PR, ước dưới 400 dòng.

## Lệch so với plan (bước 9)

- "Chép đường dẫn" dùng `clip.exe` của Windows, không dùng `navigator.clipboard`: WebView của app từ chối quyền `clipboard-write` (thử trên app thật). Vẫn không thêm thư viện.
- Sau khi "Hiện trong thư mục" chạy được, dòng "Đã chép đường dẫn" của lần trước bị xóa.
