# QA #267 · v1 · head `5066b90`

Kết quả: ✅ đạt 4/4 tiêu chí áp dụng được; tiêu chí 5 không áp dụng (PR không sửa giao diện).

| AC | Kết quả | Bằng chứng |
|---|---|---|
| 1. `ai.ping` đăng ký ở app và `ahw` cho `openai`, `anthropic`, `cli` | ✅ | `crates/ahw-app/src/main.rs:125` (cùng `ctx` đưa vào giao diện ở `main.rs:133`, Cài đặt đọc lại ở `settings.rs:201`); `crates/ahw-core/src/bin/ahw.rs:156`; `a20_ping_real.rs` 4/4 |
| 2. `Connected` / `Failed(lý do)` / `MissingEnv(tên biến)`, khóa không có trong lý do | ✅ | `a20_ping_real.rs:40`, `:52`, `:60`, `:82`; lý do 401 chứa `401`, không chứa khóa, fake đã nhận khóa |
| 3. Test mới không tiêm ping, chạy với model giả | ✅ | `a20_ping_real.rs` dùng `ai::provide_ping`, không gọi `ctx.provide("ai.ping", ...)`; chỉ thêm file, không sửa test khóa |
| 4. Không gọi mạng thật; fmt, clippy, test xanh | ✅ | `cargo fmt --all --check` qua · `cargo clippy --workspace --all-targets -- -D warnings` qua · `cargo test --workspace` 629 qua, 0 lỗi (`cargo-test.log`) |
| 5. Sửa giao diện thì chạy app thật | — | không áp dụng: PR không đổi file giao diện |

## Khoảng trống test (chưa viết)
- Trung bình: không test nào chứng minh `main.rs` của app gọi `provide_ping` (file chạy chính, không test được); dòng đăng ký chỉ được soát bằng đọc code. Chưa bấm Thử kết nối trên app thật.
- Thấp: `ahw` chưa có lệnh thử kết nối, nên `open_engine` đăng ký `ai.ping` nhưng chưa có đường nào dùng nó.
