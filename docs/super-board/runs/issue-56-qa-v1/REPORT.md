# QA #56 · v1 · head `8144c53`

Lệnh (giống CI), chạy trong worktree của nhánh `issue-56-change-reversible-workflow-ops`:

- `cargo fmt --all --check`: qua
- `cargo clippy --workspace --all-targets -- -D warnings`: qua
- `cargo test --workspace`: qua, mọi bộ test xanh; `tests/v4_change.rs` 5/5

| AC | Test |
|---|---|
| V4-01 | `crates/ahw-core/tests/v4_change.rs:82` `v4_01_inverse_restores_every_field`: 9 thao tác, so `PartialEq` và JSON |
| V4-02 | `crates/ahw-core/tests/v4_change.rs:98` `v4_02_forward_after_inverse_redoes` |
| V4-03 | `crates/ahw-core/tests/v4_change.rs:110` `v4_03_remove_block_takes_its_wires_and_inverse_restores_order` |
| V4-04 | `crates/ahw-core/tests/v4_change.rs:123` `v4_04_unknown_block_is_an_error_naming_it` |
| V4-05 | `crates/ahw-core/tests/v4_change.rs:158` `v4_05_edits_leave_unrelated_blocks_and_wires_alone` |

Thử đột biến (không commit, đã trả lại):

- `RemoveBlock` ghi chỉ số dây là 0: V4-01, V4-03 đỏ
- `AddBlock` chèn khối ở đầu thay vì `index`: V4-01, V4-03 đỏ

Khoảng trống test (Medium, chưa viết):

- `AddBlock` có `wires` trỏ tới khối không tồn tại: chưa test lỗi và workflow không đổi
- `AddBlock` có hai dây trùng nhau trong `wires`: cả hai được chèn (`check_new_wire` chạy trước khi chèn)
- `Disconnect`, `SetWireColor` với khối không tồn tại: trả `UnknownWire` (chuỗi lỗi có mã khối) nhưng chưa có test
- V4-05 chỉ soát một dây không liên quan (`a.out -> d.in`)

Giao diện: không có, nên không có ảnh chụp.
