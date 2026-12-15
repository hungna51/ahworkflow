# G6a: Kế hoạch đổi "khối" thành "module" (bước 3)

Trạng thái: **chờ tech lead duyệt → PO duyệt trong chat (2026-12-15)**. Theo `spec.md` đã duyệt.

## Cách làm

Thay chữ, không thay cấu trúc. Không thêm phụ thuộc, không thêm lớp trừu tượng, không thêm cờ bật tắt.

1. **Nhánh:** `feat/g6a-khoi-thanh-module` dựng từ `origin/staging`, worktree riêng `D:\dev\ahworkflow-g6a`. Một PR vào `staging`, tiêu đề và thân tiếng Việt.
2. **Thay chữ bằng script dùng một lần** (không đưa vào repo): trong các file thuộc phạm vi, "Khối" thành "Module", "khối" thành "module". Sau đó đọc lại từng dòng trong `git diff` để sửa tay hai loại chỗ script không tự quyết được:
   - viết hoa theo vị trí (điều 2 của spec): chuỗi là mảnh câu bắt đầu bằng "khối" thì giữ thường nếu nó được ghép vào giữa câu khác, viết hoa nếu đứng một mình làm nhãn;
   - câu đọc lên bị gượng sau khi thay.
3. **File thuộc phạm vi:**
   - `crates/ahw-app/src/**/*.rs` (chuỗi, chú thích, và chữ mong đợi trong test);
   - `crates/ahw-core/src/**/*.rs`, `crates/ahw-core/tests/*.rs`;
   - `README.md`, `examples/README.md`, `plugins-mau/README.md`, `plugins-mau/don-mau/plugin.toml`;
   - `docs/prototype/ohta_teams_rust_preview.html`.
4. **Lời nhắc của Trợ lý** (`assistant/prompt.rs`): thêm đúng một câu "Tên công cụ có chữ `block`; `block` nghĩa là module."
5. **`GLOSSARY.md`** mới ở gốc repo, một mục Module theo điều 6 của spec.
6. **Test mới** trong `strings.rs`: duyệt bảng chuỗi, không giá trị nào chứa "khối" (so sau khi đổi về chữ thường).
7. **`app.css`:** chạy `node tools/app-css/build.mjs --check`. Phần `<style>` của mẫu không có chữ "khối" nên file sinh không đổi; nếu `--check` báo cũ thì dừng và tìm lý do, không sinh lại cho qua.

## Thứ tự

| Bước | Việc | Kiểm |
|------|------|------|
| 1 | Bước 7: liệt kê test khóa phải đổi chữ, PO duyệt | PO duyệt trong chat |
| 2 | Sửa test khóa theo danh sách đã duyệt, thêm test mới | `cargo test` đỏ đúng ở các test đó |
| 3 | Thay chữ trong `ahw-app` và `ahw-core` | `cargo test --workspace` xanh |
| 4 | Thay chữ trong README, `plugins-mau`, mẫu HTML; viết `GLOSSARY.md` | N1, N2 của spec |
| 5 | `fmt`, `clippy`, `build.mjs --check` | N3 |
| 6 | Bước 9: chạy app thật, 2 theme và 375 px; mở workflow cũ; hỏi Trợ lý | N4, N5, N6; ảnh trong `shots/`, ghi `converge.md` |

## Rủi ro

| Rủi ro | Cách xử lý |
|--------|-----------|
| "module" dài hơn "khối" 2 ký tự, chỗ chật bị cắt hoặc xuống dòng | N5 chụp đúng các chỗ đó. Cắt chữ thì sửa bằng lớp CSS có sẵn (`truncate`, `whitespace-nowrap`), không đổi bố cục |
| Script thay nhầm chữ trong định danh | Định danh trong code là ASCII, không chứa "khối". Vẫn đọc lại toàn bộ `git diff` |
| Test khóa so cả câu, không chỉ một chữ | Chỉ thay chữ "khối" trong chữ mong đợi; test nào cần đổi nhiều hơn thế thì nêu riêng ở bước 7 |
| Mô tả công cụ đổi làm Trợ lý gọi sai công cụ | Tên và tham số công cụ không đổi. N6 chạy thử một câu hỏi thật |
| N6 cần khóa API thật | Khóa chỉ đọc từ biến môi trường do PO đặt. Không có khóa thì N6 ghi "chưa kiểm" trong `converge.md`, không bịa kết quả |
| Hai máy cùng sửa `strings.rs` | PR nhỏ, rebase lên `staging` ngay trước khi mở PR |

## Cỡ PR

Ước khoảng 170 dòng code và test, 60 dòng mẫu HTML, 30 dòng tài liệu. Dưới 1500 dòng.
