# Plan G2c, bước nhỏ 2: khung và màu

Trạng thái: **đã duyệt** (PO, 2026-12-08). Gộp luôn 3 điểm còn lệch từ bước 1 (logo lên thanh tiêu đề, ẩn thanh menu hệ điều hành, cỡ chữ thanh bên). Không đổi engine, không đổi cấu trúc settings, không vẽ nút giả.

## Cách làm
1. **Thanh tiêu đề** (`shell.rs`, `strings.rs`): bỏ ô logo bên trái tách riêng (`w-56 bg-[var(--sidebar)]`), đưa logo ra đầu thanh tiêu đề chạy hết chiều ngang trên nền `--surface`, viền dưới `--border-c`, gồm logo xanh-lục giống mẫu (`ohta_teams_rust_preview.html`), chữ `AHWorkflow` (`font-semibold text-sm`) và nhãn `Harness · Workflow · Plugin` (`text-xs px-2 py-0.5 rounded border border-[var(--border-c)] bg-[var(--surface-2)] text-[var(--text-muted)]`). Bên phải giữ nút Chuông thông báo. Không vẽ nút khung Files.
2. **Ẩn thanh menu hệ điều hành** (`main.rs`): thêm `.with_menu(None)` vào `Config::new()` để không hiện thanh `Window Edit Help` của Windows.
3. **Thanh bên** (`shell.rs`): chỉnh `NavButton` dùng `text-sm font-medium px-2.5 py-2 gap-2.5 rounded-md`; mục đang chọn dùng nền `bg-[var(--surface)]`, viền `border-[var(--border-c)]`, chữ `text-[var(--text)]`, vạch chọn `w-1 h-4 rounded-full bg-[var(--accent-c)]` giống mẫu.
4. **Khung và màu hai theme** (`shell.rs`, `tabs.rs`, `palette.rs`, `inspector.rs`, `run.rs`): rà biến nền (`--bg`, `--surface`, `--surface-2`, `--sidebar`), viền (`--border-c`) và màu chữ (`--text`, `--text-muted`) theo đúng mẫu ở cả hai theme tối và sáng, không dùng màu cứng.
5. **CSS:** chạy `node tools/app-css/build.mjs` để sinh `app.css`.

## Ảnh hưởng test khóa
- `t05_collapse_folds_to_an_icon_column_and_opens_again` (`shell.rs`): bỏ 2 assertion kiểm tra `logo` có `w-14` / `sm:w-56` (vì logo đã lên thanh tiêu đề, không còn co theo thanh bên). PO đã cho phép sửa (2026-12-08).
- `t04_items_are_named_buttons_and_icons_use_current_colour` (`shell.rs`): miễn kiểm tra `currentColor` và màu cứng riêng cho `logo` (vì logo dùng màu xanh-lục giống mẫu), giữ nguyên kiểm tra cho 3 icon trong `nav`. PO đã cho phép sửa (2026-12-08).

---

## Lịch sử: Bước nhỏ 1 — thanh bên (đã xong, PR #165)
1. **Thanh bên** (`shell.rs`): chỉ còn logo ở đầu, mục Workflow, mục Cài đặt ở cuối, nút Thu gọn dưới cùng.
2. **Thu gọn** (`state.rs`, `shell.rs`): `sidebar_collapsed: Signal<bool>` trong lúc chạy, không lưu.
3. **Menu nút +** (`tabs.rs`): danh sách workflow, Tạo workflow, Nhập từ thư mục; nút `⋯` tab mở Đổi tên, Xóa.
