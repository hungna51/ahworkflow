# Tests G5c, khung Files (bước 7, đã khóa)

Trạng thái: **đã duyệt và khóa (QA, ủy quyền của PO "tự làm và đưa ra quyết định", 2026-12-14)**. Sau khi khóa: robot viết test code từ bảng này trước, rồi mới viết code; **không sửa bảng này và không sửa test để cho code qua**. Nếu một test cũ đỏ vì G5c thì dừng, lập danh sách test thật sự đỏ và báo PO (PO xác nhận trực tiếp trong chat của robot mới được sửa).

Mọi test dùng thư mục tạm dựng sẵn (cây file có thư mục, file văn bản, JSON, CSV, ảnh PNG nhỏ, file nhị phân, liên kết); không gọi mạng thật, không mở ứng dụng ngoài (`OpenFolder` giả ghi lại). Cột "Tiêu chí" là số trong `spec.md` mục G5c.

| Mã | Tiêu chí | Ở đâu | Cho thấy |
|---|---|---|---|
| FL-01 | 9 | `ahw-core/tests/fl01_tree.rs` | `list_dir` trả thư mục trước rồi file, mỗi nhóm sắp theo tên không phân biệt hoa thường; mỗi mục có tên, loại, kích thước, ngày sửa; thư mục rỗng trả rỗng. |
| FL-02 | 9 | `ahw-core/tests/fl01_tree.rs` | Thư mục có 600 mục: `list_dir` trả 500 và báo "còn 100 mục"; chỉ đọc thư mục được yêu cầu (không đọc các thư mục con). |
| FL-03 | 9 | `ahw-core/tests/fl03_safe_path.rs` | `safe_path` từ chối `..`, đường dẫn tuyệt đối, ổ đĩa khác, `..` ẩn sau thư mục con; liên kết (symlink hoặc junction) trỏ ra ngoài gốc hiện là "liên kết ra ngoài" và không mở được; đường hợp lệ trong gốc trả đúng. |
| FL-04 | 9 | `ahw-core/tests/fl03_safe_path.rs` | Thư mục không đọc được (quyền) cho lỗi riêng của mục đó, các mục khác trong cây vẫn liệt kê; tên có dấu, khoảng trắng, `&`, `^` được giữ nguyên. |
| FL-05 | 9 | `ahw-core/tests/fl05_preview.rs` | Phân loại theo đuôi và nội dung: `.txt`, `.md`, `.toml`, `.jsonl` là văn bản; không đuôi mà có byte NUL trong 4 KB đầu là nhị phân, không có thì văn bản; `.png`, `.jpg` là ảnh; `.dxf`, `.pdf`, `.exe`, `.zip` là "khác". |
| FL-06 | 9 | `ahw-core/tests/fl05_preview.rs` | Văn bản UTF-8 trả nguyên; UTF-8 hỏng thay ký tự lỗi và báo; xuống dòng `\r\n` giữ nguyên. |
| FL-07 | 9 | `ahw-core/tests/fl05_preview.rs` | JSON hợp lệ trả bản định dạng đẹp; JSON hỏng trả văn bản kèm "JSON không hợp lệ: lý do". |
| FL-08 | 9 | `ahw-core/tests/fl05_preview.rs` | CSV: ô có dấu phẩy, dấu ngoặc kép và xuống dòng trong ngoặc đọc đúng; tối đa 200 hàng đầu và 50 cột, quá thì báo "còn N hàng"; hàng thiếu hoặc thừa ô không làm panic. |
| FL-09 | 9 | `ahw-core/tests/fl05_preview.rs` | File văn bản 3 MB: chỉ trả 1 MB đầu và báo "đã cắt"; ảnh quá 1 MB không hiện ảnh mà báo quá lớn kèm cách mở ngoài; ảnh trong giới hạn trả `data:` URL đúng kiểu. |
| FL-10 | 9 | `ahw-core/tests/fl05_preview.rs` | File "khác" (DXF, PDF) chỉ trả tên, kích thước, ngày sửa, không đọc nội dung; file đang bị khóa hoặc đã bị xóa giữa chừng trả lỗi rõ, không panic. |
| FL-11 | 12 | `ahw-core/tests/fl11_view.rs` | `View` thêm `dock` và `files_split`: `view.json` cũ (không có hai trường) đọc ra `Inspector` và `false`; ghi rồi đọc lại đúng; pan và zoom không đổi. |
| FL-12 | 12 | `ahw-app/src/dock.rs` (test) | Cột phải có hàng tab "Hoạt động khối" và "Files", tab đang chọn được đánh dấu; chọn Files thì hiện khung Files, Inspector không mất trạng thái; mỗi workflow nhớ tab riêng; không workflow nào mở thì không có hàng tab. |
| FL-13 | 12 | `ahw-app/src/files_dock.rs` (test) | Khung Files có ô chọn gốc (Workflow, Dữ liệu), nút làm mới, nút chia đôi; cây hiện đúng nội dung gốc, thư mục mở ra khi bấm và chỉ đọc lúc đó; thư mục thừa 500 mục hiện "còn N mục". |
| FL-14 | 13 | `ahw-app/src/files_dock.rs` (test) | Chọn file văn bản, JSON, CSV, ảnh: khung xem nhanh hiện đúng (chữ, JSON đẹp, bảng, ảnh); file quá 1 MB hiện phần đầu và dòng "đã cắt"; ảnh quá lớn và file DXF hiện tên, kích thước và nút "Mở bằng ứng dụng mặc định" (bấm gọi `open_file` giả với đúng đường dẫn). |
| FL-15 | 13 | `ahw-app/src/files_dock.rs` (test) | Khung chỉ đọc: không có điều khiển sửa, đổi tên, xóa nào; đường dẫn thoát khỏi gốc không bao giờ được yêu cầu đọc (kiểm bằng cách gọi `safe_path` giả ghi lại). |
| FL-16 | 14 | `ahw-app/src/files_dock.rs` (test) | Chia đôi: hiện cây và xem nhanh cùng lúc; tắt thì chọn file chuyển sang xem và có nút "Quay lại cây"; trạng thái chia đôi lưu ở `view.json`. |
| FL-17 | 12 | `ahw-app/src/status.rs` (test) | Trạng thái khối có nút "Xem trong khung Files" bên cạnh "Mở thư mục"; bấm thì chuyển sang tab Files và mở sẵn `workspaces/<khối>/`; test khóa `v28_04` và `v31_04` (nút mở File Explorer) giữ xanh. |
| FL-18 | 12 | `ahw-app/src/status.rs` (test) | Khối chưa có workspace: nút "Xem trong khung Files" vẫn bấm được, khung báo "Khối này chưa có dữ liệu" thay vì lỗi. |
| FL-19 | 14, 17 | `ahw-app/src/a11y.rs`, `files_dock.rs` (test) | Cây có `role="tree"`, mục có `role="treeitem"`, `aria-expanded`, một điểm Tab; phím mũi tên, phải, trái, Enter, Esc hoạt động theo mô tả (kiểm bằng bộ xử lý phím); mọi điều khiển mới có tên truy cập và đúng thứ tự Tab. |
| FL-20 | 14, 17 | `ahw-app/src/files_dock.rs` (test) | Gốc có `min-h-0`, không dùng `h-screen`, `w-screen`, `h-[`; ở cỡ hẹp cây và xem nhanh xếp dọc, ảnh và bảng không làm tràn ngang cả trang (bảng cuộn trong khung); hai theme dùng biến màu, không màu cứng. |

## Test khóa của G1 đến G5b phải vẫn xanh
Toàn bộ test hiện có. Dễ bị ảnh hưởng: `status.rs` (`v28_04`, `v31_04`, `v28_*`), `inspector.rs` (test bố cục, độ rộng, 375 px), `tabs.rs`, `shell.rs`, `a11y.rs`, test `View` và `view.json` ở `settings.rs` và `v12_settings`. Nếu cần sửa thì dừng và xin PO.

## Kiểm tay (bước 9, không phải test tự động)
Mở một workflow đã chạy xong vài job; chuyển tab Files; mở `workspaces`, `runs`; xem file văn bản, JSON, CSV, ảnh; file lớn; một file DXF mở bằng ứng dụng ngoài; chia đôi; bàn phím (Tab, mũi tên, Enter, Esc); "Xem trong khung Files" từ Inspector; đóng và mở lại app thấy tab còn nhớ; app ở hai theme, 1000 x 640 và 375 x 700.
