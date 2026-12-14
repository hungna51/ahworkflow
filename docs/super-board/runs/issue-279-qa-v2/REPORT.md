# QA v2, issue #279 (G5a T4: lệnh khóa và điều khiển khóa ở thẻ model)

Đầu: `0efd546` (PR #317). Kết quả: **đạt 4/4 AC**.

Lần này chỉ một dòng đổi so với v1 (`9fa3923`): `Home::ahw` trong `crates/ahw-core/tests/a18_cli_bin.rs` đặt `AHW_SECRETS=memory` (PO đã duyệt). Mã ứng dụng không đổi, nên ảnh chụp app thật của v1 (`../issue-279-qa-v1/`) vẫn đúng.

## Đã chạy
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` trên worktree sạch: xanh, 106 bộ test, 706 qua, 0 lỗi, 1 `#[ignore]` (E-30). `verify.log`.
- Soát tay mọi test spawn `ahw` (`CARGO_BIN_EXE_ahw`): chỉ `a18_cli_bin.rs:133,145` gọi `model remove`; không test nào gọi `ahw key`, ngoài `e11_key_cli.rs` và `t15_examples.rs` đã đặt `AHW_SECRETS=memory`.

## Theo AC
| AC | Kết quả | Bằng chứng |
|----|---------|------------|
| 1. E-11, E-12, E-27, test cũ, fmt, clippy, test | đạt | `verify.log`: e11_01..04, e12_01..04, e27_01..08, a18_01..05 đều ok |
| 2. Không gọi mạng thật, không đụng Credential Manager thật | đạt | `a18_cli_bin.rs:40` đặt `AHW_SECRETS=memory`; `secrets.rs:84-90` `default_store()` trả `MemStore`; `ahw.rs:294` dùng `default_store()` cho `model remove`. Chỉ `e30_wincred.rs` dùng `WinStore` (đánh `#[ignore]`) |
| 3. Khóa không xuất hiện trong file, nhật ký, `actions.jsonl`, lỗi, ảnh | đạt | v1 quét dữ liệu hai lần chạy app thật; mã không đổi |
| 4. Giao diện thật, hai theme, 1000 x 640, 375 x 700 | đạt (1000 x 640) | ảnh v1; 375 x 700 không dựng được vì `window.rs` đặt cửa sổ nhỏ nhất 1000 x 640 |

## Ghi chú
- Các test khác chạy `ahw run` với `WinStore` mặc định (đọc khóa khi block AI cần), có từ T3 (#276), ngoài phạm vi #279; chúng không ghi hay xóa mục nào.
- Test gaps (not written): hai mục Low của v1 vẫn đúng (model "không cần khóa" vẫn có Nhập khóa; sau hoàn tác chỉ ghi "Chưa có khóa").
