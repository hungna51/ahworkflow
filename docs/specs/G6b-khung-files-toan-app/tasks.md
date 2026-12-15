# G6b: Việc nhỏ (bước 5) và soát chéo (bước 6)

Trạng thái: AI tự làm, 2026-12-15. Theo `spec.md`, `plan.md`. Mã test (S, M, U, K) là của `tests.md`.

## PR 1: mô hình và trạng thái (màn hình chưa đổi)

| # | Việc | Điều của spec | Test |
|---|------|---------------|------|
| T1 | Nhánh `feat/g6b-khung-files` từ `chinh-2026-12-15`, worktree `D:\dev\ahworkflow-g6b`; chuyển thư mục spec sang | plan | |
| T2 | Viết test S1 đến S3 và M1 đến M18 (đỏ) | | S, M |
| T3 | `FilesDockState` và đọc ghi `files-dock.json` trong `ahw-core/src/settings.rs` | 33, 35 | S1 đến S3 |
| T4 | `Root`, danh sách gốc, `add_root`, `remove_root`, `set_context` | 24 đến 28 | M10 đến M14 |
| T5 | `Tab`, `open_file`, `close_tab`, `pick_tab`, `reload_tab`, `goto_folder_of`; bỏ `viewing`, `selected`, `back` | 10, 11, 13, 16, 18, 19 | M1 đến M6 |
| T6 | `recent` và `quick_open` | 20 đến 23 | M7 đến M9 |
| T7 | `restore`, `to_state`, `reveal` | 8, 34 | M15, M16 |
| T8 | Chuyển các test FL nhóm K2 sang API mới, giữ điều kiện kiểm | | K2 |
| T9 | Khung cũ trong canvas tạm chạy trên mô hình mới để PR 1 không đổi màn hình | | toàn bộ test hiện có xanh |
| T10 | `fmt`, `clippy`, `cargo test --workspace`; mở PR 1 | | N13 |

## PR 2: giao diện

| # | Việc | Điều của spec | Test |
|---|------|---------------|------|
| T11 | Viết test U1 đến U15 (đỏ); gỡ test nhóm K3 | | U |
| T12 | Mô hình một bản cho cả app ở `main.rs`; `FilesRequest` lên ngữ cảnh app; ghi `files-dock.json` khi đổi | 5, 33 | U2, U14 |
| T13 | Nút Mở / Ẩn trên thanh tiêu đề; chỗ đặt khung trong `shell.rs` | 1 đến 4 | U1, U2 |
| T14 | Gỡ hàng tab khỏi canvas và Inspector; xóa `dock.rs` | 6, 7 | U3, U15 |
| T15 | Hàng tab của khung, bàn phím | 9, 12, 14 | U4, U5 |
| T16 | Thanh trên của tab Files: ô chọn gốc, "Thêm thư mục…", "Bỏ gốc này" | 15, 24 đến 26 | U6 |
| T17 | Thanh trên của tab file; Chia đôi cho cả hai loại tab | 16, 17, 18 | U7, U8 |
| T18 | Nút `+` và danh sách mở nhanh | 20 đến 22 | U9 |
| T19 | Bố cục theo bề rộng | 4, Q1 | U12 |
| T20 | Màu huy hiệu theo mẫu; chuỗi mới vào `strings.rs`; sinh lại `app.css` | 36, 38 | U11, U13 |
| T21 | Bước 9: app thật, 2 theme, 3 cỡ cửa sổ; ảnh vào `shots/`; `converge.md` | 37 | N1 đến N12 |
| T22 | `fmt`, `clippy`, `cargo test --workspace`, `build.mjs --check`; mở PR 2 | | N13 |

## Soát chéo spec, plan, việc (bước 6)

| Soát | Kết quả |
|------|---------|
| Mỗi điều 1 đến 38 có việc | Đạt. Điều 29 đến 32 (chỉ đọc, giới hạn) không cần việc mới: giữ code lõi; có test U10, M17, M18 canh |
| Mỗi tiêu chí N1 đến N13 có việc kiểm | Đạt: T21 (N1 đến N12), T10 và T22 (N13) |
| Mỗi mục thiết kế của plan có việc | Đạt: mục 1 (T3), 2 (T4 đến T7), 3 (T12 đến T14), 4 (T19), 5 (T15 đến T18, T20) |
| Chỗ mỏng của checklist đã có test | Đạt: điều 12, 13, 14 (U4, U5, M4); 23 (M7, M9); 25 (M11); 35 (S3); 31 (M18) |
| **Lệch 1** | Bảng "Test khóa bị đụng" của spec ghi FL-11 phải đổi. Plan mục 1 giữ hai trường trong `View`, nên FL-11 **không đổi**. Spec sửa dòng đó khi PO duyệt `tests.md` |
| **Lệch 2** | Plan không nói PR 1 làm sao giữ màn hình như cũ khi mô hình đã đổi. Thêm T9: khung cũ tạm chạy trên mô hình mới. T9 bị gỡ ở T14 |

## Đổi so với bảng trên khi làm PR 1 (2026-12-15)

- **Mô hình mới nằm ở file mới** `crates/ahw-app/src/files_model.rs` (`DockModel`), không viết đè `Model` trong `files_dock.rs`. `DockModel` dùng lại `Model` cũ làm cây của gốc đang chọn. Nhờ vậy PR 1 không sửa dòng nào của khung đang chạy và không đụng test khóa nào; thay đổi duy nhất trong `files_dock.rs` là hàm `plain` thành `pub(crate)`.
- **T8 và T9 chuyển sang PR 2.** Vì khung cũ không bị đụng, không cần cho nó tạm chạy trên mô hình mới (T9), và 11 test nhóm K2 chưa phải chuyển API ở PR 1 (T8). Chúng được chuyển cùng lúc giao diện đổi.
- **Test M nằm trong `files_model.rs`**, không phải `files_dock.rs` như `tests.md` ghi. Tên và điều kiện kiểm đúng như `tests.md`.
- **PR 1 dựng trên `origin/staging`**, không trên `chinh-2026-12-15`: phần mô hình không cần commit phần nhìn cd5d24a. PR 2 mới cần.
- `files_model.rs` có `#![allow(dead_code)]` kèm ghi chú: chưa nơi nào vẽ mô hình này; PR 2 gỡ dòng đó.
