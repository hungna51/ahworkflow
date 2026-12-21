# Tests G10, Mở tệp theo loại bằng ứng dụng đã chọn (bước 7)

Trạng thái: **đã duyệt và khóa (PO, 16/12/2026).** Sau khi khóa: viết test từ bảng này trước, thấy đỏ, rồi mới viết code; **không sửa bảng này và không sửa test để cho code qua**. Chỉ sửa phần đếm/so mục menu của tệp (từ 2 thành 3 mục) trong ba test khóa `g6c_c1`, `g6c_c2`, `g6c_c8` theo ngoại lệ PO đã cho; mọi test đã khóa khác (`FL-15`, `FL-19`, `FL-20`, `G6b`, `G6c`, `e05`, `u17`, `as29`, `v34_05`, `pl26`) giữ nguyên (N1).

Quy ước chung:

- Dùng thư mục tạm cho `settings.json`, gốc thư mục Files và các tệp `.exe` giả (tệp có nội dung bất kỳ mang đuôi `.exe`, hoặc tệp thật vô hại khi test đường lỗi/tồn tại).
- Dùng `ProgramRunner` giả ghi nhận danh sách `(program, file)` đã gọi, và `PickProgram` giả trả đường dẫn hoặc `None` (hủy). Test `SystemRunner` (N2, N3) chạy thật một lệnh không qua shell để kiểm đối số chứa dấu cách, `&`, `%`, `"`.
- Cột "Điều" là số điều trong `spec.md` (1 đến 42) hoặc `N1`–`N6`, `P1`–`P6`.

## B1: Luật mở (`ahw-core/src/settings.rs`), `files_open.rs`, Trang Cài đặt `"Files"`

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| FL-G10-01 | 3, 4, 41 | `files_open.rs` | `normalize_ext`: `"DXF"`, `".dxf"`, `" .Dxf "` đều thành `"dxf"`; `"exe"`, `".bat"`, `"CMD"` đều hợp lệ; `""`, `"."`, `"   "`, `"d xf"`, `"a.b"`, `"..dxf"`, `"a\\b"`, `"a/b"`, `"c:d"`, `"aaaaaaaaaaaaaaaaaaaaa"` (21 ký tự) đều bị từ chối kèm lý do tiếng Việt; chuỗi đúng 20 ký tự hợp lệ. |
| FL-G10-02 | 18, 19 | `files_open.rs` | `ext_of_filename`: `"BANVE.DXF"` -> `Some("dxf")`, `"a.tar.gz"` -> `Some("gz")`; `"Makefile"`, `".gitignore"`, `"file."` -> `None`. |
| FL-G10-03 | 11, 25, N6 | `ahw-core/src/settings.rs` | Lưu `Settings` có `file_open_rules` vào `settings.json`, mở `SettingsStore` lại còn nguyên. Khi `settings.json` có `file_open_rules` không phải mảng hoặc có phần tử sai đuôi (`"a/b"`) / thiếu trường, lẫn một phần tử hợp lệ và `theme = "light"`, `accent = "#123456"`: ứng dụng nạp không lỗi, phần tử hợp lệ còn nguyên, `theme`/`accent` nguyên vẹn, phần tử hỏng bị bỏ qua và ghi cảnh báo stderr. |
| FL-G10-04 | 6 | `files_open.rs` | `check_program`: nhận đường dẫn tệp `.exe` (kể cả `.EXE`) tồn tại và chuẩn hóa thành đường dẫn đầy đủ; từ chối thư mục, tệp không tồn tại, hoặc tệp `.bat`/`.txt` kèm lý do tiếng Việt. |
| FL-G10-05 | 16, N2, N3 | `files_open.rs` | `SystemRunner` trên tệp tên có dấu cách, `&`, `%`, `"` và một tệp thực thi: truyền đúng 1 đối số nguyên văn không qua `cmd.exe`, trả về ngay không chờ tiến trình con dài hạn thoát. |
| FL-G10-06 | 1, 9 | `settings.rs` | Trang `"Files"` khi `file_open_rules` rỗng hiện thông báo mọi tệp đang mở bằng ứng dụng mặc định của Windows. |
| FL-G10-07 | 2, 6, 30 | `settings.rs` | Nhập `.DXF`, chọn `.exe` qua `PickProgram` -> lưu `"dxf"` vào `SettingsStore`. Khi `PickProgram` trả `None` (hủy): không thêm gì. Khi người dùng chọn tệp không phải `.exe` hoặc nhập đuôi sai (điều 4): không thêm, hiện thông báo lỗi `role="alert"` tại ô nhập. |
| FL-G10-08 | 1, P6, N1 | `settings.rs` | Có nút điều hướng `data-role="settings-nav-files"` mở `Page::Files`; `Page::ALL` vẫn giữ nguyên 7 trang như cũ (`e05`, `u17`, `as29`, `v34_05`, `pl26` không sửa và vẫn qua). |
| FL-G10-09 | 5 | `settings.rs` | Thêm luật cho đuôi `"dxf"` đã có: chưa ghi đè ngay, hiện bước xác nhận "đổi chương trình cho đuôi `.dxf`?". Bấm Hủy: giữ luật cũ; bấm Xác nhận: thay sang chương trình mới, danh sách chỉ có đúng 1 dòng `dxf`. |
| FL-G10-10 | 7, 31 | `settings.rs` | Danh sách hiện từng dòng: đuôi `.dxf`, tên chương trình (`cad.exe`), đường dẫn đầy đủ trong `title` kèm lớp cắt bằng dấu ba chấm, nút Đổi chương trình và nút Xóa. |
| FL-G10-11 | 7 | `settings.rs` | Bấm Đổi chương trình trên một dòng, chọn `.exe` khác -> cập nhật đường dẫn mới; hủy hộp chọn -> giữ nguyên đường dẫn cũ. |
| FL-G10-12 | 8, 26 | `settings.rs` | Bấm Xóa một luật -> luật biến mất khỏi danh sách và `Settings`; tệp `.exe` lẫn tệp mẫu trên đĩa không bị xóa. |
| FL-G10-13 | 10 | `settings.rs` | Luật trỏ tới một tệp `.exe` đã bị xóa khỏi đĩa: vẫn nằm trong danh sách với dấu báo `"không tìm thấy chương trình"`, không tự bị xóa. |
| FL-G10-14 | 30, 32 | `a11y.rs`, `settings.rs` | Mọi điều khiển mới trên trang `Files` (`SettingsPage`) có tên truy cập, tới được bằng Tab; các khóa chữ mới trong `strings.rs` bằng tiếng Việt và không chứa `"khối"`. |
| FL-G10-15 | 31 | `app.css`, `settings.rs` | Trang `Files` dùng biến màu theo theme sáng/tối và bố cục không đặt chiều rộng cứng gây cuộn ngang ở 375 px. |

## B2: Khung Files (`files_menu.rs`, `files_model.rs`, `files_dock.rs`)

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| FL-G10-16 | 14, 15, 17 | `files_dock.rs` | Với luật `txt -> note.exe` và `dxf -> cad.exe`: tab xem nhanh của `a.txt` (dù `Body::Text`) lẫn `banve.dxf` (`Body::Other`) đều có nút `"Mở bằng note"` / `"Mở bằng cad"` (`data-role="files-open-rule"`). Ở `banve.dxf` (`Other`), `bin.bin` (`Binary`) và ảnh `ImageTooBig` có luật vẫn giữ nút `"Mở bằng ứng dụng mặc định"` bên cạnh; tệp không có luật (như `.csv`) giữ nguyên giao diện trước G10. |
| FL-G10-17 | 12 | `files_dock.rs` | Thêm, đổi hoặc xóa luật trong `SettingsStore` khi `FilesDock` đang mở một tab -> HTML của tab đó cập nhật nút ngay ở lượt vẽ tiếp theo mà không mở lại dock/ứng dụng. |
| FL-G10-18 | 16, 18 | `files_dock.rs`, `files_model.rs` | Bấm nút `"Mở bằng cad"` trên tab của `BANVE.DXF` (khớp không phân biệt hoa thường với luật `dxf`): `ProgramRunner` nhận đúng 1 lần `(cad.exe, <đường dẫn đầy đủ BANVE.DXF>)`, không chạy `OpenFolder`. |
| FL-G10-19 | 20 | `files_menu.rs` | `items()` và menu cho tệp trả đúng 3 mục theo thứ tự: `SHOW`, `COPY`, `OPEN_WITH`; menu cho thư mục giữ nguyên 2 mục `SHOW`, `COPY`. Sửa đúng phần đếm/so mục tệp trong `g6c_c1`, `g6c_c2`, `g6c_c8`. |
| FL-G10-20 | 20 | `files_model.rs`, `files_dock.rs` | Chọn `"Mở bằng ứng dụng"` trên tệp có luật -> gọi `ProgramRunner` với chương trình của luật, **không** mở thêm tab xem nhanh. Chọn trên tệp không có luật -> gọi `OpenFolder::open_file`, **không** mở tab. Chọn trên thư mục -> từ chối/không chạy gì. |
| FL-G10-21 | 21 | `files_model.rs`, `files_dock.rs` | Tệp mở từ `files_open_at` (nút từ module/tab plugin) và từ danh sách Mở nhanh vào `FilesDock` mang đuôi có luật -> tab mở ra chỉ là xem nhanh và có sẵn nút `"Mở bằng <chương trình>"`. |
| FL-G10-22 | 13, 34, 35 | `files_dock.rs` | Bấm một lần (`onclick`) vào tệp có luật trong cây: mở 1 tab xem nhanh, `ProgramRunner` không được gọi. Bấm đúp (`ondoubleclick`) vào tệp có luật: sau lượt bấm, số tab cho tệp đó đúng 1 (đang chọn), `ProgramRunner` chạy đúng 1 lần; bấm đúp lần nữa không mở tab thứ 2. |
| FL-G10-23 | 36, P1 | `files_dock.rs` | Bấm đúp tệp **không có luật** (ví dụ `note.txt` khi không có luật `txt`): chỉ mở/chọn tab xem nhanh; `ProgramRunner` và `OpenFolder` đều không chạy. |
| FL-G10-24 | 37, 40, P4 | `files_dock.rs` | Bấm đúp thư mục và dòng `Kind::OutsideLink`: không gọi `ProgramRunner` và không gọi `OpenFolder`; giữ nguyên như trước G10. |
| FL-G10-25 | 38, P3, N1 | `files_dock.rs` | `on_key` với `TreeKey::Enter` trên tệp có luật: chỉ mở tab xem nhanh, không chạy `ProgramRunner` (`FL-19` giữ nguyên). `TreeKey::CtrlEnter` trên tệp có luật: mở/chọn đúng 1 tab và chạy `ProgramRunner` đúng 1 lần; `CtrlEnter` trên tệp không có luật: chỉ mở tab; `CtrlEnter` trên thư mục: `Act::Toggle` như `Enter`. |
| FL-G10-26 | 22, 39 | `files_dock.rs`, `files_model.rs` | Luật trỏ tới `cad.exe` đã bị xóa khỏi đĩa: khi bấm nút trên tab, chọn menu `"Mở bằng ứng dụng"`, bấm đúp hoặc `Ctrl+Enter`, không chạy gì (kể cả `OpenFolder`), hiện thông báo lỗi `role="alert"` chứa tên chương trình và đuôi tệp; tab xem nhanh đã mở vẫn giữ lại. |
| FL-G10-27 | 23 | `files_dock.rs`, `files_model.rs` | `ProgramRunner` trả lỗi I/O (ví dụ thiếu quyền/lỗi hệ thống): không sập, hiện thông báo lỗi `role="alert"` kèm nguyên văn lý do hệ thống. |
| FL-G10-28 | 24, 42 | `files_dock.rs`, `files_model.rs` | Tệp bị xóa khỏi đĩa trước khi chọn menu `"Mở bằng ứng dụng"` / bấm mở theo luật: báo lỗi và không gọi `ProgramRunner`. Mở bằng ứng dụng mặc định (không có luật) khi `OpenFolder` thất bại: vẫn không hiện thông báo lỗi mới cho người dùng (điều 42). |
| FL-G10-29 | 26, 27 | `files_model.rs`, `files_dock.rs` | Cây và mọi đường mở không ghi/sửa/xóa tệp nào trong thư mục gốc; liên kết `Kind::OutsideLink` hoặc đường dẫn trỏ ra ngoài gốc bị từ chối ở cả `OPEN_WITH`, nút tab, bấm đúp và `Ctrl+Enter`. |
| FL-G10-30 | 28 | `ahw-core/src/assistant/tools.rs` | Không công cụ trợ lý hay API plugin nào sửa được `Settings.file_open_rules` (kiểm danh sách công cụ và schema của `assistant/tools.rs` không có đường ghi `file_open_rules`). |
| FL-G10-31 | 29, N5 | `files_dock.rs` | Khi không có luật nào: khởi tạo `FilesDock`, khôi phục tab từ `files-dock.json`, gọi `open_at` từ plugin, di chuột hoặc đưa focus tới dòng: không bao giờ chạy `ProgramRunner`. |
| FL-G10-32 | 30, 32 | `a11y.rs`, `files_dock.rs` | Nút `"Mở bằng <chương trình>"` trên tab xem nhanh và mục `"Mở bằng ứng dụng"` trong menu có tên truy cập và đi được bằng bàn phím; khóa chữ mới trong `strings.rs` dùng `"module"`, không chứa `"khối"`. |

## Tay trên ứng dụng thật (bước 9)

| Mã | Điều | Việc | Thì |
|---|---|---|---|
| FL-G10-M1 | 1, 2, 11 | Đặt luật `.txt` → `notepad.exe` ở trang Cài đặt `"Files"`, tắt app mở lại | Luật còn nguyên trong Cài đặt `"Files"` |
| FL-G10-M2 | 13, 14, 20, 33, 38 | Trong khung Files: bấm 1 lần, bấm đúp, `Ctrl+Enter`, và chọn menu chuột phải trên tệp `.txt` | Bấm 1 lần chỉ ra tab; bấm đúp / `Ctrl+Enter` / nút trên tab / menu mở đúng Notepad với tệp đó |
| FL-G10-M3 | 21 | Mở tệp `.txt` từ nút `"Xem trong khung Files"` hoặc tệp kèm tab plugin | Tab mở ra có sẵn nút `"Mở bằng notepad"` |
| FL-G10-M4 | 31 | Kiểm trang Cài đặt `"Files"` và nút mở trên tab ở theme sáng, theme tối và cửa sổ 375 px | Rõ chữ, đường dẫn cắt gọn không tràn ngang, đủ focus ring |
