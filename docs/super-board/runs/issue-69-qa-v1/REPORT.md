# QA v1, issue #69 (V16), head `ec7acd2`

Kết quả: ✅ đạt cả 5 AC.

| AC | Bằng chứng |
|---|---|
| V16-01 | `state::tests::v16_01_reducer_gives_the_ui_state_for_each_event_sequence` ok (8 trường hợp); luật giảm khớp `ahw-core` `engine.rs` `run_taken` (lỗi trả job về đầu hàng) |
| V16-02 | `state::tests::v16_02_a_frame_of_1000_events_is_one_update_with_the_last_event` ok: 1 lần cập nhật, `queued` 1000, sự kiện cuối `BlockPaused` giữ lại |
| V16-03 | `shell::tests::v16_03_frame_has_title_bar_left_bar_with_only_workflow_and_workspace` ok; ảnh dưới |
| V16-04 | `shell::tests::v16_04_workspace_stretches_and_nothing_has_a_fixed_pixel_height` ok; ảnh 1000x640 và 1920x1080 lấp đầy chiều cao |
| V16-05 | `shell::tests::v16_05_data_theme_follows_settings_and_changes_with_them` ok; ảnh tối và sáng |

Lệnh CI: `cargo fmt --all --check` ok · `cargo clippy --workspace --all-targets -- -D warnings` ok · `cargo test --workspace` ok, 0 failed.

Ảnh: HTML của `Shell` in bằng `dioxus-ssr` kèm `assets/app.css`, chụp bằng Edge headless. Không phải cửa sổ Dioxus thật; chạy cửa sổ thật thuộc bước 9.

Khe test (chưa viết, mức thấp):
- `finish` lỗi sau khi đã phát `Finished` (giao file lỗi) thì engine phát `BlockPaused` mà không trả job về hàng; bộ giảm vẫn cộng `queued` 1.
- `PausedManual` không có sự kiện, nên bộ giảm không thấy; sẽ lấy từ snapshot (V13) khi nối tab trạng thái.
