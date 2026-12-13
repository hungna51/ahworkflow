# QA v3 · #276 G5a T3 kho khóa bí mật · PR #285 @ `169beab`

Ngày: 2026-12-14. Lượt QA sau lượt rebase (gộp `staging`).

## Lệnh đã chạy (worktree `issue-276-qa`, head `169beab`)

| Lệnh | Kết quả |
|---|---|
| `cargo fmt --all --check` | đạt |
| `cargo clippy --workspace --all-targets -- -D warnings` | đạt |
| `cargo test --workspace` | exit 0 · 663 passed · 0 failed · 1 ignored (E-30) |
| `git merge-tree --write-tree HEAD origin/staging` | gộp sạch với `staging` mới nhất (`ad8756f`, G5b P2) |

## Đối chiếu AC

| AC | Kết quả | Bằng chứng |
|---|---|---|
| AC1 test khóa E-07, E-08, E-09, E-10 xanh, E-30 `#[ignore]`; test G1 đến G4 xanh; fmt, clippy, test xanh | đạt | `e07_01`, `e08_01..04`, `e09_01..02`, `e10_01..02` ok; `e30_01` ignored; toàn workspace 0 failed |
| AC2 không gọi mạng thật, không đụng Credential Manager thật | đạt | `WinStore` chỉ dùng ở `e30_wincred.rs` (ignored). Kho chỉ được hỏi khi chạy khối `ai` (`bin/ahw.rs:208`); test duy nhất chạy `ahw` với khối `ai` là `t15_02`, nay đặt `AHW_SECRETS=memory` (`t15_examples.rs:24`, `:97`), đúng phạm vi PO cho phép. `a18`, `t2_model*` chỉ gọi `model`/`assign`, không chạy workflow |
| AC3 khóa không lộ ra file, nhật ký, `actions.jsonl`, lỗi | đạt | `Secret` không có `Display`, `Debug` in `***` (`secrets.rs:108-122`, E-10_02); 401 trả lại khóa không để lại dấu vết (E-10_01) |
| AC4 giao diện | không áp dụng | `models_page.rs` chỉ đổi lời gọi Thử kết nối sang `test_connection_store`; không đổi giao diện |

## Khoảng trống test (không viết)

- Thấp: `ProviderError::Secrets` (kho báo lỗi) chưa có test riêng; lỗi chỉ mang lý do từ `keyring`, không mang khóa.
