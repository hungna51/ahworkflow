# QA v1 · issue #98 · head 804f5a0

Lệnh: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` (cả ba xanh, 183 test qua, xem `cargo-test.log`).

| AC | Test | Ảnh |
|---|---|---|
| V35-01 | `settings.rs` `v35_01_each_change_is_written_at_once_and_there_is_no_save_button` | `ac1-appearance-dark.png`, `ac1-ac2-appearance-light-purple-undo.png` |
| V35-02 | `v35_02_undo_writes_back_the_previous_values_one_step_at_a_time` | `ac1-ac2-appearance-light-purple-undo.png` (Hoàn tác bật), `ac1-appearance-dark.png` (tắt) |
| V35-03 | `v35_03_main_window_gets_the_new_values_over_watch_at_once` | `ac3-main-light-pink-min.png`, `ac3-main-dark-teal-min.png` (1000×640, cỡ nhỏ nhất) |
| V35-04 | `v35_04_storage_page_shows_the_data_folder_and_open_button_no_path_field` | `ac4-storage-dark.png`, `ac4-storage-light-narrow.png` (480×400) |
| V35-05 | `v35_05_accent_takes_only_palette_values` | — |

Ảnh: HTML do `dioxus_ssr` dựng từ `SettingsFrame` / `Shell` kèm `assets/app.css`, chụp bằng Edge headless (cùng engine với WebView2). Chưa chạy cửa sổ thật và bấm tay. Tên người dùng trong đường dẫn đổi thành `user`.

## Test gaps (not written)
- Medium: `settings.json` có `"accent": "neon"` (sửa tay) → `History::change` từ chối mọi thay đổi, kể cả nút Tối/Sáng và lưới, chỉ in ra stderr (`settings.rs` `History::change`). Sửa đúng: chỉ kiểm màu nhấn khi chính nó đổi, hoặc đưa màu lạ về `blue` lúc nạp.
- Low: chưa có test cho ô lưới bấm hai lần liên tiếp (lấy `grid` từ lần render trước).
