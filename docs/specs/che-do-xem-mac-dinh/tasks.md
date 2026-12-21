# Việc làm: chế độ xem mặc định của bảng đơn

Bước 5 (Tasks) và Bước 6 (Analyze) của quy trình spec-driven. Dựa trên `spec.md`, `plan.md` và `checklist.md` (đã duyệt ở bước 4).

## Quyết định đã chốt ở bước 4

1. **Điều 1.4**: yêu cầu truyền `che_do_xem` không còn (như `"Tiến độ"`) → dùng `mac_dinh` của danh sách (nếu `mac_dinh` cũng không còn hoặc lỗi thì rơi về `ALL`), kèm `ghi_chu`.
2. **Điều 3.1 (phụ)**: đổi tab nguồn khi đang mở tab đơn giữ nguyên hành vi hiện tại (`ALL` ở `plugin_bang.rs:593`).

## Danh sách việc (Bước 5)

| # | Repo | Việc | File chính | Phụ thuộc |
|---|------|------|------------|-----------|
| T1 | Plugin | Bộ test khóa lại ở bước 7 (`teams-graph`, `teams-plugin`), cập nhật các test đang đòi `Tiến độ` theo spec 1.2 | `crates/teams-graph/src/che_do_luu.rs`, `crates/teams-plugin/src/tab_bang_don.rs`, tests tích hợp (nếu có) | Checklist duyệt |
| T2 | App | Bộ test khóa lại ở bước 7 (`ahw-core`, `ahw-app`), cập nhật `BG-107` theo spec 1.2 | `crates/ahw-core/src/plugin_bang.rs`, `crates/ahw-app/src/plugin_bang.rs` | Checklist duyệt |
| T3 | Plugin | Bỏ `TIEN_DO` dựng sẵn, thêm `mac_dinh: BTreeMap<String, String>` vào `SoLuu` (serde default), thêm `set_mac_dinh`, `bo_mac_dinh`, `ghi_de`, cập nhật `doi_ten`/`xoa` theo `mac_dinh`, chỉ giữ chỗ `ALL` | `crates/teams-graph/src/che_do_luu.rs` | T1 khóa |
| T4 | Plugin | `ds_che_do_xem` bỏ `Tiến độ` + thêm `mac_dinh: bool`; vắng `che_do_xem` hoặc tên không còn → dùng `mac_dinh` (rơi về `ALL` nếu không còn/lỗi) + `ghi_chu`; `tab che-do-xem-luu` thêm thao tác `mac_dinh`, `bo_mac_dinh`, `ghi_de` | `crates/teams-plugin/src/tab_bang_don.rs` | T3 |
| T5 | App | `ViewDef.default: bool`, `views_of` đọc `mac_dinh` (vắng = `false`), `ViewOp` thêm `SetDefault`, `ClearDefault`, `Overwrite` | `crates/ahw-core/src/plugin_bang.rs` | T2 khóa |
| T6 | App | Nhãn `"Mặc định"` trong `view_options`, chuỗi tiếng Việt trong `strings.rs`, hàm tính mục menu ngữ cảnh `view_menu_options`, nối `on_context` cho `ALL` và chế độ đã lưu (ẩn ở `+ Thêm chế độ xem`), gọi `ViewOp` mới | `crates/ahw-app/src/plugin_bang.rs`, `crates/ahw-app/src/strings.rs` | T5 |
| T7 | App | Cập nhật hợp đồng `docs/specs/G14-v2/hop-dong.md` mục "Chế độ xem" và `tab che-do-xem-luu` theo điều 5 spec | `docs/specs/G14-v2/hop-dong.md` | T6 |
| T8 | Cả hai | Bước 8 xanh (`cargo fmt --all --check`, `cargo clippy`, `cargo test`), mở PR plugin → `main` và PR app → `staging` dẫn chiếu nhau (ghi rõ bước xóa `Tiến độ2` cho PO tự làm) | PR GitHub | T4, T7 |
| T9 | App | Bước 9: `converge.md`, click thử trên app thật (2 theme dark/light, 375 px), chụp ảnh đính PR | `docs/specs/che-do-xem-mac-dinh/converge.md` | T8 |

## Soát lệch (Bước 6 — Analyze)

- **Spec ↔ Plan**: chỉ có 1 chỗ lệch (điều 1.4 fallback khi `che_do_xem: "Tiến độ"` cũ); đã chốt theo `spec.md` §1.4 (rơi về `mac_dinh`, rồi mới tới `ALL`) và ghi rõ ở T4.
- **Spec ↔ Hợp đồng**: `docs/specs/G14-v2/hop-dong.md` hiện còn ghi `Tiến độ` dựng sẵn, chưa có `mac_dinh: bool`, chưa có `mac_dinh`/`bo_mac_dinh`/`ghi_de`, và ghi mặc định khi vắng là `ALL`. T7 sửa đồng bộ trong PR app; PR plugin dẫn chiếu.
- **Plan ↔ Tasks**: mọi mục trong "Thiết kế" và "Test cần khóa" của `plan.md` đều map 1–1 sang T1–T9.
- **Ngoài phạm vi**: không sửa `first_stdin()`, không sửa tag, tìm kiếm, chế độ xem SharePoint, không tự xóa `Tiến độ2` khỏi `%LOCALAPPDATA%\ahw-plugin-teams\che-do-xem.json`.
- **Rủi ro dữ liệu thật**: `che-do-xem.json` dùng chung giữa app thật và bản thử; khi thử bước 9 dùng bản sao hoặc sao lưu trước.
