# QA #338 · v1 · head `fa82450`

Chạy trong worktree `issue-338-qa`, nhánh `issue-338-g5d2-m9-hoan-thien` (đã chứa `staging` 50bff0a, gồm #371), `AHW_SECRETS=memory`.

| Kiểm | Kết quả |
|---|---|
| `cargo fmt --all --check` | qua |
| `cargo clippy --workspace --all-targets -- -D warnings` | qua |
| `cargo test --workspace` | 943 qua, 0 đỏ, 1 bỏ qua (E-30, cần Credential Manager thật) |
| AD-38 (2 test), AD-39 (4 test) trong `crates/ahw-core/tests/ad38_cli.rs` | xanh |
| AD-40 `assistant::tests::ad40_every_control_acts_every_string_is_in_strings_and_nothing_is_fixed_wide` | xanh |
| `node tools/app-css/build.mjs --check` | `app.css is up to date` |
| Mạng | `ad38_cli.rs` không có client HTTP; lệnh `chats`/`draft` mới trong `ahw.rs` không gọi provider, chỉ dùng `Redactor` |
| Khóa API | AD-38 đặt khóa trong tin đầu của cuộc chat, kiểm stdout/stderr không chứa khóa |

Giao diện: chữ trên nút giữ nguyên (chỉ đổi chỗ lấy chuỗi sang `strings.rs`), không có ảnh mới. Kiểm tay với model thật và ảnh app thật vẫn chờ PO (`converge.md`, mục G5d2).
