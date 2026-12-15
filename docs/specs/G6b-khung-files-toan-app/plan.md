# G6b: Kế hoạch khung Files toàn app (bước 3)

Trạng thái: **PO duyệt trong chat (2026-12-15)**. Theo `spec.md` đã duyệt.

## Ý chính

Giữ nguyên phần đọc file của lõi (`ahw-core/src/files.rs`: liệt kê, xem nhanh, giới hạn, chặn liên kết ra ngoài). Việc mới nằm ở ba chỗ: trạng thái lưu ra đĩa, mô hình của khung (tab, gốc, gần đây), và chỗ gắn khung vào khung app. Không thêm phụ thuộc: hộp chọn thư mục (`rfd`) và `serde` đã có.

## Thiết kế

### 1. Trạng thái lưu (`ahw-core`)

Thêm `FilesDockState` vào `settings.rs`, lưu ở file riêng `files-dock.json` trong thư mục dữ liệu app, đọc ghi bằng `read_json` sẵn có.

| Trường | Kiểu | Ý nghĩa |
|--------|------|---------|
| `open` | `bool` | khung mở hay đóng |
| `tabs` | danh sách `{root, rel}` | tab file, theo thứ tự |
| `active` | `Option<usize>` | tab file đang chọn; `None` là tab Files |
| `split` | `bool` | Chia đôi |
| `roots` | danh sách đường dẫn | gốc tự thêm |
| `root` | `Option<đường dẫn>` | gốc tự thêm đang chọn; `None` là Dữ liệu app |
| `recent` | danh sách `{root, rel}`, tối đa 20 | file gần đây |

File riêng, không nhét vào `settings.json`, vì nó ghi mỗi lần mở đóng tab và hỏng thì không được kéo theo cài đặt chung (điều 35). Mọi trường `#[serde(default)]`.

`View.dock` và `View.files_split` **giữ nguyên trong struct** để `view.json` cũ vẫn đọc được (điều 7); app thôi đọc và thôi ghi chúng. Nhờ vậy test khóa FL-11 không phải đổi.

### 2. Mô hình của khung (`ahw-app/src/files_dock.rs`)

`Model` viết lại, vẫn là dữ liệu thuần, nhận `&dyn Fs` như hiện nay để test không cần đĩa thật.

- `roots: Vec<Root>` với `Root { kind: Data | Workflow | Plugin | User, label, path }`; `root: usize` là gốc đang chọn.
- Cây: `open`, `dirs`, `focus`, `notice` như cũ, thuộc về gốc đang chọn.
- `tabs: Vec<Tab>` với `Tab { root: PathBuf, rel: PathBuf, preview }`; `active: Option<usize>`; `last_file: Option<usize>`.
- `split`, `recent`.
- Bỏ `viewing`, `selected`, `back()`.

Hàm: `open_file`, `close_tab`, `pick_tab`, `reload_tab`, `goto_folder_of`, `add_root`, `remove_root`, `set_context(workflow, plugin)` (điều 27), `quick_open()` (điều 20, 21), `reveal` (điều 8), `restore(state)` (điều 34), `to_state()`. Các hàm cây (`toggle`, `refresh`, `rows`, `on_key`) giữ nguyên.

### 3. Gắn vào khung app

- `main.rs`: tạo `Signal<Model>` một lần cho cả app, đưa vào ngữ cảnh; `FilesRequest` chuyển từ canvas lên đây. Mỗi lần mô hình đổi thì ghi `files-dock.json`.
- `main.rs` biết trang đang xem, nên gọi `set_context` khi đổi trang, đổi workflow, đổi tab plugin.
- `shell.rs`: thêm nút Mở / Ẩn trước chuông và một chỗ đặt khung ở bên phải `main`.
- `canvas/draw.rs` và `inspector.rs`: bỏ `tabs`, `other`, `dock`, `pick_dock`; cột phải chỉ còn Hoạt động module.
- `dock.rs`: xóa (hàng tab cũ và 5 test FL-12 của nó; test mới thay ở bước 7).
- `status.rs`: nút "Xem trong khung Files" gửi yêu cầu lên ngữ cảnh của app.

### 4. Bố cục theo bề rộng

Không dùng định vị tuyệt đối, chỉ dùng lớp ẩn hiện theo điểm gãy sẵn có:

| Bề rộng cửa sổ | Khung Files đang mở |
|----------------|---------------------|
| từ 1280 px | đứng cạnh nội dung, rộng 360 px |
| 640 đến 1279 px, trang Workflow | cột Hoạt động module ẩn đi, khung Files chiếm chỗ đó (Q1) |
| 640 đến 1279 px, trang khác | đứng cạnh nội dung |
| dưới 640 px | vùng nội dung ẩn đi, khung Files rộng hết phần còn lại (điều 4) |

### 5. Giao diện

- Hàng tab làm theo mẫu `tabs.rs` (tab workflow) đã có: `tablist`, một điểm dừng Tab, mũi tên đổi tab.
- Danh sách của nút `+` làm theo mẫu danh sách chuông (`bell.rs`), đóng bằng Esc qua `EscapePress` sẵn có.
- Phần xem nhanh (`PreviewView`) và dòng cây (`tree_row`, `badge`) dùng lại nguyên.
- Màu huy hiệu: đổi 5 chỗ trong `badge` sang mã màu của mẫu (điều 36).
- `app.css` sinh lại bằng `node tools/app-css/build.mjs`.

## Nhánh và PR

- Nhánh `feat/g6b-khung-files` dựng từ `chinh-2026-12-15`, vì cần commit cd5d24a (phần nhìn). Khi nhánh chỉnh ngày 15/12 đã vào `staging` thì rebase lên `staging`.
- Hai PR nối tiếp, vì ước tổng khoảng 1800 dòng kể cả test:
  - **PR 1, mô hình và trạng thái:** mục 1 và 2. Chưa đổi gì trên màn hình. Ước 800 dòng.
  - **PR 2, giao diện:** mục 3, 4, 5 và bước 9. Ước 1000 dòng.
- PR nào trên 1500 dòng thì chờ PO gộp tay.

## Thứ tự

| Bước | Việc | Kiểm |
|------|------|------|
| 1 | Bước 7: bộ test mới và danh sách test khóa viết lại, PO duyệt | PO duyệt trong chat |
| 2 | `FilesDockState` và đọc ghi | test lõi |
| 3 | `Model` mới | test mô hình, không cần giao diện |
| 4 | PR 1 | CI xanh |
| 5 | Nút thanh tiêu đề, chỗ đặt khung, ngữ cảnh app | N1, N2 |
| 6 | Hàng tab, nút `+`, chọn và bỏ gốc | N3 đến N6, N9 |
| 7 | Nhớ trạng thái, "Xem trong khung Files" | N7, N8 |
| 8 | Bố cục theo bề rộng, màu huy hiệu | N10 |
| 9 | Bước 9: app thật 2 theme, 3 cỡ cửa sổ; `converge.md` | N1 đến N13 |
| 10 | PR 2 | CI xanh |

## Rủi ro

| Rủi ro | Cách xử lý |
|--------|-----------|
| Viết lại nhiều test khóa (FL-12, 13, 15, 17, 19, 20 và nhóm chia đôi) | Bước 7 liệt kê từng test: giữ, sửa, hay thay; PO duyệt trước khi động vào |
| Gốc tự thêm mở ra thư mục rất lớn hoặc ổ mạng chậm, treo giao diện | Giới hạn 500 mục và đọc từng thư mục khi mở đã có. Đọc vẫn đồng bộ như hiện nay; nếu bước 9 thấy treo trên ổ mạng thì ghi vào `converge.md` và mở thẻ riêng, không sửa ngầm trong đợt này |
| Ghi `files-dock.json` quá thường xuyên | Chỉ ghi khi trạng thái lưu thật sự khác lần ghi trước |
| Hai cửa sổ app | App chỉ có một cửa sổ (`instance.rs`), không cần khóa file |
| Gỡ `dock.rs` làm vỡ chỗ gọi khác | Chỉ `canvas/draw.rs` gọi; trình biên dịch báo hết |
| `tools/check-ui.mjs` nêu trong `CLAUDE.md` không có trong repo này | Bộ test khóa của G6b là test Rust trong `crates/`, như G5c |

## Không làm

Luồng nền để đọc thư mục. Bộ đệm nội dung file giữa các tab. Theo dõi thay đổi trên đĩa (người dùng bấm Làm mới hoặc Tải lại). Lớp trừu tượng cho "loại tab" để sau này thêm Terminal, Browser: khi làm các tab đó mới thêm.
