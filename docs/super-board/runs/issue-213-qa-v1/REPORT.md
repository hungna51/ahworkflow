# QA #213 · v1 · head `a473e37`

Lệnh (giống CI), chạy trong worktree của nhánh `issue-213-g4-t4-nguon-model-anthropic`:

```
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

Kết quả: thoát 0 · 567 test qua, 0 lỗi (`cargo-test.log`).

| AC | Kết quả | Bằng chứng |
|---|---|---|
| 1. Loại `anthropic` (Messages API, `tool_use`, token, lỗi), có nguồn | ✅ | `crates/ahw-core/src/ai/provider.rs:18-29` ghi nguồn; `Anthropic` ở `:188-261`; token gồm cả cache ở `:394-403`; lỗi qua `status_error` `:334`. Đã đối chiếu trang versioning chính thức: `anthropic-version: 2026-10-21` đúng bản hiện hành. |
| 2. A-02 xanh; G1-G3 xanh; fmt, clippy, test xanh | ✅ | `a02_01`…`a02_05` ok; cả bộ 567/567 |
| 3. Không gọi mạng thật; không có khóa thật | ✅ | máy giả bind `127.0.0.1:0` (`tests/support/fake_model.rs:100`); `a02_04` dùng `127.0.0.1:1` nhưng dừng ở thiếu khóa; khóa duy nhất là giá trị giả `sk-ant-test-1`, không khớp mẫu `guard-key-literals.py` |

## Khoảng trống test (chưa viết, mức Medium/Low)
- Medium: 429 không có `retry-after` (spend cap) và 529 `overloaded_error` của `anthropic` chưa có test riêng; code đi nhánh lỗi khối chung.
- Medium: cộng `cache_creation_input_tokens` / `cache_read_input_tokens` vào token nhập chưa có test.
- Low: tin `assistant` có cả chữ lẫn `tool_use` (khối `text` đứng trước) chưa có test.
