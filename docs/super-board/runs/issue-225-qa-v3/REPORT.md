# QA v3: issue #225 (G4 T15, tab Model và Chi phí)

Head kiểm: `e36bf9f` (đã gộp `staging` `aea18e6`; `git rev-list HEAD..origin/staging` = 0; `git merge-tree` với `origin/staging` sạch).

| AC | Kết quả | Bằng chứng |
|---|---|---|
| 1. Hàng tab hai tab, không tab Quản lý, không `•••`; `model_cost.rs` đủ thẻ, gán, Gán tất cả, chi phí thật, ước tính có nhãn | Đạt | `a22_01`..`a22_05`, `a23_01`..`a23_07` xanh; `tabs.rs:926` khẳng định không có "Quản lý" và `•••` |
| 2. A-22, A-23 xanh; test G1-G3 xanh; fmt, clippy, test xanh | Đạt | `fmt.log`, `clippy.log` sạch; `cargo-test.log`: 622 passed, 0 failed; không file nào trong `crates/*/tests/` hay `examples/` bị sửa |
| 3. Không gọi mạng thật, không có khóa API | Đạt | không có `reqwest`/URL thật trong `tabs.rs`, `model_cost.rs`; endpoint duy nhất là `http://127.0.0.1:1/v1` (cổng chết, trong test); grep diff không thấy khóa |
| 4. Ảnh hai theme ở 1000 x 640 trong `shots/`; `app.css` dựng lại | Đạt | `g4-cost-dark-1000x640.png`, `g4-cost-light-1000x640.png`; `node tools/app-css/build.mjs` không đổi `app.css` |

Không chạy app sống trong phiên QA này; ảnh là của Builder. Bước 9 chạy app ở hai theme và cửa sổ hẹp nhất.
