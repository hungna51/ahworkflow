# QA issue #225 (G4 T15: tab Model & Chi phí) · v2 · PASS

Head đã kiểm: `921d3c6` (PR #262, sau lượt gộp `staging` và sinh lại `app.css`).

| AC | Kết quả | Bằng chứng |
|---|---|---|
| 1. Hàng tab, `model_cost.rs`, thẻ model, gán khối, Gán tất cả, chi phí thật, ước tính có nhãn | Đạt | `cargo-test.log`: a22_01..05, a23_01..07 đều ok; ảnh `shots/g4-cost-*` |
| 2. A-22, A-23 xanh; G1-G3 vẫn xanh; fmt, clippy, test xanh | Đạt | `cargo fmt --all --check` sạch; `clippy.log` exit 0; `cargo test --workspace` 618 test ok, 0 fail; không file nào trong `crates/*/tests` hay `examples/` bị sửa |
| 3. Không gọi mạng thật; không có khóa API | Đạt | diff `crates/` không có reqwest/URL thật/khóa; chỉ một endpoint giả `127.0.0.1:1` trong test |
| 4. Ảnh app thật hai theme, 1000 x 640; `app.css` dựng lại | Đạt | 9 ảnh `g4-cost-*` (dark, light); `node tools/app-css/build.mjs` không làm đổi `app.css` |

Lưu ý cho Reviewer: `staging` đã tiến tới `aea18e6` (T16, #261). `git merge-tree` báo `crates/ahw-app/assets/app.css` lại xung đột; file này sinh ra, giải bằng cách gộp rồi chạy lại `node tools/app-css/build.mjs`.

Chưa chạy app sống ở phiên QA này: dựa vào ảnh của Builder cộng test.
