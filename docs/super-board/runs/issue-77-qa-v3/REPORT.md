# QA v3 · issue #77 · head f5e93b8

Lần này chỉ soát lại sau khi builder gộp staging `35f46f2` (V25 Xếp gọn, Ẩn bảng thuộc tính) và gỡ xung đột ở `draw.rs`. QA v2 đã qua trên `91e1d93`.

Lệnh: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`. Cả ba xanh: 356 test qua, 0 lỗi (`verify.log` chỉ giữ dòng kết quả).

| AC | Test |
|---|---|
| V24-01 | `canvas/draw.rs` `v24_01_tab_walks_the_blocks_in_reading_order` |
| V24-02 | `canvas/draw.rs` `v24_02_arrows_move_10px_or_50px_with_shift_one_command_per_press` |
| V24-03 | `canvas/draw.rs` `v24_03_enter_starts_at_an_output_steps_through_valid_inputs_and_connects` |
| V24-04 | `canvas/draw.rs` `v24_04_delete_removes_the_chosen_wire_or_block_like_the_mouse` |

Soát thêm phần gộp:
- `keys` (`draw.rs:1291`) vẫn xử lý `Ctrl + Z` trước, rồi tới nối bằng phím, `Esc`, `Delete`, Tab, mũi tên. Không mất nhánh nào sau khi gỡ xung đột.
- Dòng hướng dẫn nối dây vẫn ở cột góc trên trái (`draw.rs:1491`). Nút Xếp gọn và Ẩn bảng của V25 nằm trong nhóm góc dưới phải (`draw.rs:1511`), nên không đè lên dòng hướng dẫn đã sửa ở v1.
- Test V25-01 và V25-02 vẫn qua trên nhánh này.

Không chụp ảnh mới: phần gộp không đổi giao diện của V24. Ảnh v2 vẫn đúng cho dòng hướng dẫn.

## Test gaps (not written)
- Medium (R1 của reviewer): bấm `Delete` khi đang nối bằng phím không hủy trạng thái nối.
- Low (R2): chưa có test Shift + Tab lùi qua các cổng vào.
