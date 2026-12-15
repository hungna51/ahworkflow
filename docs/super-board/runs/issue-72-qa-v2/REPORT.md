# QA v2 · issue #72 · head `34b852a`

Chạy trên `34b852a` (nhánh `issue-72-canvas-toan-toa-do`, đã trộn `staging`).

| Lệnh | Kết quả | Log |
|---|---|---|
| `cargo fmt --all --check` | qua | `fmt.log` |
| `cargo clippy --workspace --all-targets -- -D warnings` | qua | `clippy.log` |
| `cargo test --workspace` | qua, 0 test đỏ | `test.log` |

Lỗi v1 (`v15_02` đỏ vì `assets/app.css` cũ) đã hết: `v15_02_regenerating_css_gives_the_committed_file_with_every_used_class ... ok`.

| AC | Test (`crates/ahw-app/src/canvas/geometry.rs`) | Kết quả |
|---|---|---|
| V19-01 | `v19_01_screen_and_canvas_are_inverse` (15 view × 3 điểm, hai chiều) | ok |
| V19-02 | `v19_02_zoom_at_cursor_keeps_the_point_under_it` (cả hệ số bị kẹp) | ok |
| V19-03 | `v19_03_zoom_is_clamped` (3.0 và 0.25, cả `View::new`) | ok |
| V19-04 | `v19_04_snap_to_the_10px_grid` (14→10, 15→20, -14→-10, -15→-20, không -0) | ok |
| V19-05 | `v19_05_ports_are_spread_down_the_edges_in_port_order` | ok |
| V19-06 | `v19_06_port_under_the_cursor` (trong, ngoài, gần nhất, hòa lấy cổng đầu, rỗng) | ok |
| V19-07 | `v19_07_fit_puts_every_block_inside_the_viewport_with_margin` (3 khung; rỗng = 100%) | ok |
| V19-08 | `v19_08_wire_runs_from_output_to_input` (xuôi, ngược, trùng điểm) | ok |
| V19-09 | `v19_09_tidy_snaps_without_overlap_and_keeps_left_to_right_order` | ok |

Test khóa so với `docs/specs/G2-canvas/tests.md` mục V19 (trên `main`): đủ 9 mục, không nới.

## Test gaps (not written)
- Medium: `View::fit` khi khối quá rộng so với khung ở zoom 25% thì khối tràn khung (có ghi trong doc comment). V19-07 chưa nói trường hợp này; nên chốt ở spec nếu cần.
- Low: `zoom_at` / `View::new` với NaN chưa kiểm.

Không có ảnh chụp: V19 là toán thuần, chưa nối giao diện (V20 dùng).

Local tests: `cargo test -p ahw-app canvas::geometry`
