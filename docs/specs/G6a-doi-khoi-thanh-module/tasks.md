# G6a: Việc nhỏ (bước 5) và soát chéo (bước 6)

Trạng thái: AI tự làm, 2026-12-15. Theo `spec.md`, `plan.md`.

## Việc

| # | Việc | Điều của spec | Xong khi |
|---|------|---------------|----------|
| T1 | Dựng nhánh `feat/g6a-khoi-thanh-module` và worktree `D:\dev\ahworkflow-g6a` từ `origin/staging`; chuyển thư mục spec này sang | plan 1 | `git status` sạch ngoài thư mục spec |
| T2 | Sửa chữ mong đợi trong test khóa nhóm A của `tests.md`; thêm test mới G6a-01 | 15, 16 | `cargo test` đỏ đúng ở các test nhóm A và G6a-01 |
| T3 | Thay chữ trong `crates/ahw-app/src/strings.rs`, soát viết hoa từng dòng | 1, 2, 3 | Test của `ahw-app` xanh |
| T4 | Thay chữ trong `crates/ahw-core/src` (câu báo lỗi, dòng lệnh, `compact.rs`, `hub.rs`, `merge.rs`) | 4 | Test của `ahw-core` xanh |
| T5 | Thay chữ trong `assistant/prompt.rs`, `assistant/tools.rs`; thêm câu "`block` nghĩa là module" | 5 | `cargo test --workspace` xanh |
| T6 | Chú thích tiếng Việt trong code | 9 | Tìm "khối" trong `crates/` chỉ còn dữ liệu mẫu nhóm B |
| T7 | `GLOSSARY.md` | 6 | N2 |
| T8 | `README.md`, `examples/README.md`, `plugins-mau/` | 7 | N1 |
| T9 | Chữ trong mẫu HTML; `node tools/app-css/build.mjs --check` | 8 | N1; `app.css is up to date` |
| T10 | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` | | N3 |
| T11 | Bước 9: app thật 2 theme và 375 px, mở workflow cũ, hỏi Trợ lý; ảnh vào `shots/`, viết `converge.md` | | N4, N5, N6 |
| T12 | Mở PR vào `staging`, tiêu đề và thân tiếng Việt | plan 1 | CI xanh |

T2 chỉ làm sau khi PO duyệt `tests.md`. T3 đến T9 không phụ thuộc nhau ngoài việc cùng cần T2.

## Soát chéo spec, plan, việc (bước 6)

| Soát | Kết quả |
|------|---------|
| Mỗi điều 1 đến 9, 15, 16 của spec có việc | Đạt: T2 đến T9 |
| Mỗi tiêu chí N1 đến N6 có việc kiểm | Đạt: T6, T8, T9 (N1); T7 (N2); T10 (N3); T11 (N4, N5, N6) |
| Mỗi bước trong bảng thứ tự của plan có việc | Đạt |
| Việc nào không có trong spec | T1, T12: việc hạ tầng theo plan |
| **Lệch 1** | Điều 15 của spec ghi "46 chỗ" trong test đều đổi. Đếm lại: 44 dòng trong 31 hàm test, và chỉ 22 dòng (13 test) là so chữ do app sinh ra. 22 dòng còn lại là dữ liệu mẫu (tin người dùng gõ, tóm tắt nhật ký cũ, tên module đặt tay). Xem `tests.md` |
| **Lệch 2** | N1 đòi 0 kết quả "khối" trong `crates/`. Nếu giữ dữ liệu mẫu nhóm B thì N1 phải trừ nhóm đó ra |

Hai chỗ lệch cần PO chốt cùng lúc duyệt `tests.md`; đề xuất ghi ở đầu file đó.
