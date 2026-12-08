# Tasks G2c, bước nhỏ 2: khung và màu (bước 5 & 6)

- **T1.** `main.rs`: thêm `.with_menu(None)` vào `Config::new()` để ẩn thanh menu hệ điều hành ("Window Edit Help"). Test T-12.
- **T2.** `shell.rs`, `strings.rs`: đưa `logo` lên thanh tiêu đề chạy hết chiều ngang (nền `--surface`, viền `--border-c`), dùng SVG logo xanh-lục giống mẫu, thêm nhãn `Harness · Workflow · Plugin`; chỉnh `NavButton` thanh bên (`text-sm font-medium`, `px-2.5 py-2 gap-2.5 rounded-md`, mục đang chọn `bg-[var(--surface)] border-[var(--border-c)]`, vạch `w-1 h-4 rounded-full`). Test T-11, T-13.
- **T3.** Rà và chỉnh biến màu khung/viền ở `shell.rs`, `tabs.rs`, `palette.rs`, `inspector.rs`, `run.rs` cho khớp 2 theme của mẫu. Test T-14.
- **T4.** Cập nhật test khóa được PO cho phép (`t04`, `t05` trong `shell.rs`) và viết test T-11…T-14.
- **T5.** Chạy `node tools/app-css/build.mjs`, `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- **T6.** Build `ahw-app`, chụp app thật (tối, sáng, 1000 × 640), so với `docs/prototype/screens/workflow-toan-man-hinh.png`, làm lại nếu lệch, rồi báo PO.

## Soát lệch (bước 6)
Spec (`spec.md` mục 2 + 3 điểm còn lệch ở `ban-giao.md`), plan, tasks khớp nhau. Không có việc nào ngoài phạm vi.
