# AHWorkflow — tóm tắt cho super-board

Công cụ desktop điều phối luồng việc dạng khối nối dây, viết bằng Rust (edition 2024). Xử lý đơn OHTA là một trường hợp dùng.

## Cấu trúc

| Đường dẫn | Nội dung |
|---|---|
| `crates/ahw-core` | engine, không phụ thuộc giao diện |
| `crates/ahw-app` | ứng dụng desktop (giao diện Dioxus từ G2) |
| `crates/<crate>/tests/` | test tích hợp, khóa sau bước 7 |
| `examples/` | workflow mẫu (khóa cùng bộ test) |
| `docs/spec/AHWorkflow_Spec.md` | spec gốc sản phẩm |
| `docs/decisions.md` | quyết định kiến trúc đã chốt |
| `docs/specs/<giai-đoạn>/` | spec, plan, checklist, tasks, converge của G0 đến G5 |

## Lệnh

| Việc | Lệnh |
|---|---|
| Kiểm tra như CI | `cargo fmt --all --check` · `cargo clippy --workspace --all-targets -- -D warnings` · `cargo test --workspace` |
| Chạy app | `cargo run -p ahw-app` |

CI: `.github/workflows/ci.yml`, chạy trên Windows.

## Ràng buộc cho robot

- Quy trình 9 bước trong `AGENTS.md`: bước 1, 2, 3, 4, 7 cần người duyệt. Robot không tự viết spec hay sửa test đã khóa.
- `unsafe_code` bị cấm toàn workspace.
- Code, comment, commit tiếng Anh; spec, tài liệu, chuỗi giao diện tiếng Việt.
