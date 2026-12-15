# QA #106 vòng 1: V39 rà truy cập

Nhánh `issue-106-a11y-ra-truy-cap` @ `795e4fd`, gốc `staging` @ `faa0c17`.

| Lệnh | Kết quả | Log |
|---|---|---|
| `cargo fmt --all --check` | qua | `fmt.log` |
| `cargo clippy --workspace --all-targets -- -D warnings` | qua | `clippy.log` |
| `cargo test --workspace` | 380 qua, 0 lỗi | `test.log` |
| `node tools/app-css/build.mjs` | `app.css` sinh lại không đổi | |

| AC | Test | Kết quả |
|---|---|---|
| V39-01 | 11 test `v39_01_*` (cửa sổ chính có và không có workflow, hộp thoại, cài đặt, trạng thái, xem job, chuông, form cấu hình, bảng thuộc tính, nhập tay) | qua |
| V39-02 | `a11y::tests::v39_02_tab_order_of_the_main_window_follows_reading_order` | qua |
| V39-03 | `a11y::tests::v39_03_focus_visible_draws_an_outline_of_3_to_1_in_both_themes` | qua |
| V39-04 | `a11y::tests::v39_04_main_and_muted_text_reach_4_5_to_1_in_both_themes` | qua |
| V39-05 | `a11y::tests::v39_05_reduced_motion_turns_animation_and_transition_off` | qua |
| V39-06 | `a11y::tests::v39_06_blocks_and_wires_have_descriptive_labels` (khối không tên mang đúng nhãn loại: đã khóa ở `v20_01`) | qua |

Test tự kiểm của bộ soát: `the_checker_finds_unnamed_controls_and_accepts_named_ones`, `the_contrast_formula_matches_known_values`.

Không chụp ảnh: V39-03/04 tính từ biến màu theo `tests.md`, không đo trên màn hình. Chạy ứng dụng thật ở 2 theme thuộc bước 9 (`converge.md`).

Test gaps (not written): bộ soát V39-01 đọc HTML bằng chuỗi, không phải parser (Low); V39-02 kiểm thứ tự DOM, không kiểm Tab thật trong WebView (Low, bước 9).
