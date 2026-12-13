# G5c: Khung Files, plan (bước 3)

Trạng thái: **các quyết định mở do AI chốt theo ủy quyền của PO (2026-12-14: "hãy tự làm và đưa ra quyết định")**; PO muốn đổi điểm nào thì sửa thẳng ở mục "Quyết định". Làm theo `spec.md` mục G5c (phạm vi 12 đến 14, tiêu chí 9, 10 và 17) và Q7. Đọc code tại `staging` a0eda4c.

## Quyết định (AI chốt, có lý do)

- **E1. Khung Files là một tab của cột phải, cạnh Inspector.** Cột phải hiện nay là Inspector ("Hoạt động khối"). Mẫu có khung Files bên phải và Trợ lý cũng ở đó (G5d). Cách làm: cột phải có một hàng tab hai mục **Hoạt động khối** (Inspector, mặc định) và **Files**; G5d thêm mục thứ ba. Giữ nguyên cách kéo đổi độ rộng, nút ẩn hiện và vị trí dưới canvas ở 375 px của Inspector (cùng một vùng), nên không có lớp phủ mới.
- **E2. Gốc cây.** Hai gốc chọn bằng ô chọn nhỏ trên khung: **Workflow** (thư mục workflow đang mở: `workflow.json`, `workspaces/`, `runs/`, `state/`) và **Dữ liệu** (thư mục dữ liệu: `workflows/`, `plugins/`, `skills/`, `models.json`, `settings.json`, `actions.jsonl`). Mặc định Workflow. Không có gốc tùy ý (không duyệt ổ đĩa).
- **E3. Chỉ đọc, và không ra khỏi gốc.** Mọi đường dẫn đi qua một hàm kiểm: chuẩn hóa (`canonicalize`), phải nằm trong gốc, không theo liên kết (symlink, junction) ra ngoài gốc. Mục nhạy cảm không hiện nội dung: `models.json` hiện được nhưng khóa không nằm trong đó (G4, G5a); `settings.json` của plugin có thể chứa cài đặt; không có kho khóa trên đĩa. Không sửa, đổi tên, xóa file trong khung.
- **E4. Phân loại và giới hạn xem.** Theo phần mở rộng rồi thử nội dung: văn bản (`txt`, `md`, `log`, `toml`, `yaml`, `yml`, `rs`, `py`, `js`, `html`, `css`, `ini`, `cfg`, `jsonl`, không đuôi nếu không có byte NUL trong 4 KB đầu), `json` (định dạng đẹp, lỗi thì hiện như văn bản kèm lý do), `csv` (bảng, tối đa 200 hàng đầu, bộ đọc xử lý dấu ngoặc kép, dấu phẩy và xuống dòng trong ô), ảnh (`png`, `jpg`, `jpeg`, `gif`, `webp`, `bmp`, tối đa 1 MB, hiện bằng `data:` URL), còn lại (DXF, PDF, exe, zip...) chỉ hiện tên, kích thước, ngày sửa và nút "Mở bằng ứng dụng mặc định". Quá 1 MB: hiện phần đầu (văn bản, JSON) hoặc không hiện (ảnh) và báo "đã cắt".
- **E5. Cây tải lười.** Mỗi thư mục chỉ đọc khi mở; sắp thư mục trước, tên (không phân biệt hoa thường) sau; tối đa 500 mục mỗi thư mục, thừa thì hiện "còn N mục". Có nút làm mới; không theo dõi thay đổi tự động (ghi `// shortcut:`; mở lại thư mục là thấy mới).
- **E6. Chia đôi.** Nút "Chia đôi" hiện cây và xem nhanh cạnh nhau (ở 375 px xếp trên dưới); tắt thì hiện một trong hai (chọn file thì chuyển sang xem, nút Quay lại cây). Trạng thái tab đang chọn và chia đôi lưu trong `state/view.json` của workflow (thêm hai trường nhỏ, kiểu `Copy`), tối đa một tệp đang xem không lưu.
- **E7. Từ Inspector sang khung.** Trạng thái của khối đã có nút "Mở thư mục" mở File Explorer (test khóa `v28_04`, `v31_04` giữ xanh). Thêm một nút "Xem trong khung Files" cạnh nó: chuyển sang tab Files và mở sẵn `workspaces/<khối>/`.
- **E8. Bàn phím.** Cây theo kiểu của W3C: một điểm Tab, mũi tên lên xuống di chuyển, phải mở và trái đóng thư mục, Enter mở file hoặc thư mục, Esc đưa tiêu điểm về ô chọn gốc; mỗi mục có `role`, tên truy cập và `aria-expanded`.

## 1. Cấu trúc mã

| Chỗ | Việc |
|---|---|
| `ahw-core/src/files.rs` (mới) | `Root`, `safe_path`, `list_dir`, `Entry`, `classify`, `Preview` (văn bản, JSON, bảng, ảnh, nhị phân, cắt), `read_preview`, bộ đọc CSV |
| `ahw-core/src/settings.rs` | `View` thêm `dock: Dock` (`Inspector` hoặc `Files`) và `files_split: bool` (đọc được file cũ) |
| `ahw-app/src/files_dock.rs` (mới) | ô chọn gốc, cây, xem nhanh, chia đôi, bàn phím |
| `ahw-app/src/dock.rs` (mới) hoặc `main.rs`/`tabs.rs` | hàng tab cột phải, nối `View.dock` |
| `ahw-app/src/status.rs`, `inspector.rs` | nút "Xem trong khung Files" |
| `ahw-app/src/strings.rs`, `app.css` | chữ và kiểu (`node tools/app-css/build.mjs`) |

Không thêm crate: bộ đọc CSV viết tay (vài chục dòng, có test), `base64` cho `data:` URL dùng sẵn có nếu đã là phụ thuộc gián tiếp, nếu chưa thì viết bảng mã hóa 20 dòng (ghi `// shortcut:`) thay vì thêm crate.

## 2. Hàm kiểm đường dẫn (E3)

`safe_path(root, rel) -> Result<PathBuf, FilesError>`: ghép `rel` vào `root`, `canonicalize` cả hai, phải bắt đầu bằng gốc đã chuẩn hóa; `rel` chứa `..` hoặc ổ đĩa hoặc đường dẫn tuyệt đối thì từ chối ngay; mục là liên kết trỏ ra ngoài gốc thì hiện là "liên kết ra ngoài" và không mở. Mọi hàm đọc (`list_dir`, `read_preview`) dùng nó. Trên Windows chuẩn hóa trả tiền tố `\\?\`; so sánh sau khi cùng chuẩn hóa nên không lệch.

## 3. Xem nhanh

- `read_preview(path) -> Preview`: đọc tối đa 1 MB + 1 byte để biết có bị cắt; phân loại theo E4; mã hóa UTF-8 không hợp lệ thì thay ký tự lỗi và báo; `json` thử `serde_json` (đẹp hóa, giữ thứ tự khóa), lỗi thì văn bản kèm "JSON không hợp lệ: lý do"; `csv` đọc tối đa 200 hàng đầu và 50 cột, báo "còn N hàng" nếu cắt.
- Ảnh: đọc tệp, kiểm kích thước ≤ 1 MB, mã hóa base64 thành `data:image/<kiểu>;base64,...`; lớn hơn thì coi là "quá lớn, mở bằng ứng dụng ngoài".
- Mở bằng ứng dụng mặc định: dùng cùng kiểu như `open_folder` (`OpenFolder` đã có, thêm `open_file`); Windows dùng `cmd /C start "" <đường dẫn>` với đối số tách riêng, không nối chuỗi lệnh (không chèn lệnh được); tên file có ký tự `&`, `^`, khoảng trắng được truyền như một đối số.

## 4. Thứ tự làm và test

| # | Việc | Phụ thuộc | Test (`g5c-tests.md`) |
|---|---|---|---|
| F1 | `files.rs`: `safe_path`, `list_dir`, sắp xếp, giới hạn 500 mục | | FL-01 đến FL-04 |
| F2 | `read_preview`: phân loại, văn bản, JSON, CSV, ảnh, nhị phân, cắt 1 MB | F1 | FL-05 đến FL-10 |
| F3 | `View.dock`, `View.files_split`; hàng tab cột phải; trạng thái nhớ | | FL-11, FL-12 |
| F4 | Cây và xem nhanh (giao diện), chia đôi, ô chọn gốc, làm mới | F1, F2, F3 | FL-13 đến FL-16 |
| F5 | Nút "Xem trong khung Files" ở Inspector, `open_file` | F3, F4 | FL-17, FL-18 |
| F6 | Bàn phím, tên truy cập, CSS, chuỗi, hai theme, 1000 x 640, 375 x 700, ảnh, bước 9 | F4, F5 | FL-19, FL-20 |

F1 và F3 độc lập nhau; F2 sau F1.

## 5. Rủi ro và điều chưa chắc

- **Thư mục rất lớn hoặc nhiều tầng:** tải lười và giới hạn 500 mục; đọc thư mục chậm trên ổ mạng không xử lý ở G5c.
- **Liên kết và quyền:** thư mục không đọc được hiện "Không có quyền đọc" cho riêng mục đó, không làm hỏng cây.
- **Ảnh lớn trong `data:` URL** làm nặng WebView: giới hạn 1 MB (Q7) đủ cho ảnh chụp thường.
- **Hai trang cùng sửa `View` và cột phải** với G5d (Trợ lý thêm tab thứ ba): F3 làm hàng tab mở rộng được (danh sách mục), để G5d chỉ thêm một mục.
