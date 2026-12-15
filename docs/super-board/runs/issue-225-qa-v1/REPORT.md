# QA issue #225 (G4 T15: tab Model & Chi phí) · v1 · PASS

Head đã kiểm: `5c2a490` (PR #262, nhánh `issue-225-g4-t15-tab-model-chi-phi`).

| AC | Kết quả | Bằng chứng |
|---|---|---|
| 1. Hàng tab, `model_cost.rs`, thẻ model, gán khối, Gán tất cả, chi phí thật, ước tính có nhãn | Đạt | `cargo-test.log` (a22_01..05, a23_01..07 đều ok); ảnh `shots/g4-cost-*` |
| 2. A-22, A-23 xanh; G1-G3 vẫn xanh; fmt, clippy, test xanh | Đạt | `cargo fmt --all --check` sạch; `clippy.log` exit 0; `cargo test --workspace` 702 test ok, 0 fail; không file test khóa nào bị sửa |
| 3. Không gọi mạng thật; không có khóa API | Đạt | diff `crates/` không có reqwest/ureq/TcpStream/URL/api_key |
| 4. Ảnh app thật hai theme, 1000 x 640; `app.css` dựng lại | Đạt | 9 ảnh `g4-cost-*` (dark, light); `node tools/app-css/build.mjs` không làm đổi `app.css` |

Kiểm số bằng tay trên ảnh `g4-cost-dark-estimate.png` (100 job/tháng): Đọc bản vẽ $4.275, Vẽ lại DXF $11.25, Kiểm tra $0.449, tổng $15.974; chi phí thật Claude Sonnet $0.1980. Khớp đơn giá $3/$15 và $0.27/$1.1 trên mỗi triệu token.

Chưa chạy lại app sống ở phiên QA này: tin vào ảnh của Builder cộng test. Bước 9 (converge) sẽ chạy app ở hai theme và cửa sổ hẹp nhất.
