# G6b: Bộ test (bước 7)

Trạng thái: **PO duyệt trong chat (2026-12-15). Đã khóa**: không sửa test để cho code qua.

Bốn nhóm: **K** là test khóa đang có của G5c (giữ, chuyển sang API mới, hoặc thay); **S** trạng thái lưu; **M** mô hình; **U** giao diện. Mọi test là test Rust chạy bằng `cargo test --workspace`. Số trong ngoặc là điều của `spec.md`.

## K. Test khóa đang có (FL-01 đến FL-20, 44 test)

### K1. Giữ nguyên, không sửa một chữ (22 test)

| Test | File |
|------|------|
| FL-01 đến FL-10, 14 test | `crates/ahw-core/tests/fl01_tree.rs`, `fl03_safe_path.rs`, `fl05_preview.rs` |
| FL-11, 2 test (`fl11_old_view_json_reads_as_inspector_and_no_split`, `fl11_dock_and_split_round_trip_and_keep_pan_zoom`) | `crates/ahw-core/tests/fl11_view.rs` |
| `fl19_up_down_home_end_move_through_the_visible_lines` | `crates/ahw-app/src/files_dock.rs` |
| `fl19_right_opens_a_folder_then_goes_in_left_closes_then_goes_to_the_parent` | như trên |
| `fl19_enter_opens_a_folder_or_looks_at_a_file_and_esc_goes_back_to_the_root_picker` | như trên |
| `fl13_a_folder_is_read_only_when_it_is_opened` | như trên |
| `fl14_a_long_file_shows_its_start_and_says_it_was_cut` | như trên |
| `fl18_a_block_with_no_workspace_still_has_the_button_enabled` | `crates/ahw-app/src/status.rs` |

Nếu khi làm một test K1 không biên dịch được vì cách dựng mô hình đổi, nó chuyển sang K2 và báo PO, không tự sửa.

### K2. Giữ điều kiện kiểm, chỉ đổi cách dựng và cách gọi mô hình (11 test)

Lý do chung: `Model::new` nhận danh sách gốc thay cho hai đường dẫn; "chọn file" thành "mở tab" (`select` thành `open_file`). Mọi `assert` giữ nguyên, trừ chỗ ghi ở cột cuối.

| Test | `assert` nào đổi |
|------|------------------|
| `fl13_the_pane_has_a_root_picker_a_refresh_button_a_split_button_and_the_roots_content` | nhãn gốc: "Dữ liệu app", "Workflow: <tên>" |
| `fl13_a_folder_of_600_shows_how_many_are_left_and_the_data_root_is_a_second_root` | thứ tự gốc theo điều 24 |
| `fl14_text_json_csv_and_image_show_as_text_pretty_json_a_table_and_a_picture` | không |
| `fl14_a_big_image_and_a_dxf_show_name_size_and_a_button_that_opens_the_file_outside` | không |
| `fl14_a_missing_file_is_an_error_card_not_a_panic` | không |
| `fl15_a_path_outside_the_root_is_never_asked_for` | không |
| `fl17_a_request_opens_the_block_workspace_with_the_folders_on_the_way` | file được yêu cầu nằm trong một tab, không phải `selected` |
| `fl18_a_block_with_no_workspace_gets_a_line_saying_so_not_an_error` | không |
| `fl19_the_tree_has_tree_roles_levels_expanded_state_and_one_tab_stop` | "một điểm dừng Tab" đếm riêng trong cây, vì hàng tab có điểm dừng của nó |
| `fl19_the_files_pane_is_named_in_tab_order_with_one_stop_in_the_tree` (`a11y.rs`) | thứ tự Tab mới: hàng tab, ô chọn gốc, Làm mới, Chia đôi, cây, phần xem nhanh |
| `fl17_the_status_tab_has_a_view_in_files_button_beside_open_folder` (`status.rs`) | không |

### K3. Thay bằng test mới, vì hành vi chúng khóa đã bị spec này bỏ (11 test)

| Test bị gỡ | Hành vi cũ | Test thay |
|------------|------------|-----------|
| `fl12_the_tab_row_names_both_panes_and_marks_the_chosen_one` (`dock.rs`) | hàng tab `Hoạt động | Files` | U3 |
| `fl12_files_shows_its_pane_and_the_inspector_keeps_its_content` | như trên | U3 |
| `fl12_each_workflow_remembers_its_own_tab` | nhớ tab theo workflow | S2, U15 |
| `fl12_the_canvas_draws_the_tab_row_from_the_saved_tab` | như trên | U15 |
| `fl12_no_open_workflow_has_no_tab_row` | như trên | U3 |
| `fl12_moving_the_canvas_keeps_the_saved_tab_and_split` (`canvas/draw.rs`) | canvas ghi `dock`, `files_split` | U15 |
| `fl13_with_no_workflow_the_pane_says_so` | không có workflow thì báo | U2 |
| `fl15_the_pane_only_reads_and_has_no_edit_rename_or_delete_control` | danh sách control cũ | U10 |
| `fl16_split_shows_tree_and_preview_together_and_off_the_preview_replaces_the_tree` | xem nhanh thay chỗ cây, "Quay lại cây" | M5, U7, U8 |
| `fl16_the_split_is_kept_in_view_json_beside_the_pan_zoom_and_tab` | Chia đôi lưu trong `view.json` | S2 |
| `fl20_the_pane_fits_any_window_uses_theme_colours_and_scrolls_wide_content_inside` | cấm mọi mã màu | U11 |

## S. Trạng thái lưu (`crates/ahw-core/tests/g6b_state.rs`)

| # | Test | Đòi |
|---|------|-----|
| S1 | `g6b_s1_a_missing_file_gives_a_closed_dock_with_no_tabs_and_no_roots` | chưa có `files-dock.json`: đóng, không tab, không gốc tự thêm, không chia đôi, không gần đây (3, 35) |
| S2 | `g6b_s2_every_field_round_trips` | ghi rồi đọc lại đúng cả 7 trường; file cũ thiếu trường vẫn đọc (33) |
| S3 | `g6b_s3_a_broken_file_is_an_error_and_never_a_panic` | JSON hỏng trả lỗi; hàm mở của app trả mặc định kèm một cảnh báo (35) |

## M. Mô hình (`crates/ahw-app/src/files_dock.rs`, dùng `Fs` giả như hiện nay)

| # | Test | Đòi |
|---|------|-----|
| M1 | `g6b_m1_a_file_opens_one_tab_and_opening_it_again_only_picks_it` | mở file: thêm tab và chọn nó; mở lại: số tab không đổi (10) |
| M2 | `g6b_m2_closing_the_chosen_tab_picks_the_one_on_its_left` | đóng tab giữa đang chọn: chọn tab trái; đóng tab file cuối cùng: chọn Files (11) |
| M3 | `g6b_m3_closing_another_tab_keeps_the_chosen_one` | đóng tab không được chọn: tab đang chọn vẫn là file đó |
| M4 | `g6b_m4_two_files_of_one_name_are_two_tabs` | `a/x.txt` và `b/x.txt` là hai tab, mỗi tab có đường dẫn đầy đủ riêng (13) |
| M5 | `g6b_m5_split_on_the_files_tab_shows_the_last_file_tab` | chia đôi ở tab Files: nội dung là tab file dùng gần nhất; chưa có tab file: không có nội dung (17) |
| M6 | `g6b_m6_a_tab_whose_file_went_away_shows_an_error_and_stays` | tải lại tab của file đã xóa: lỗi, tab còn (19) |
| M7 | `g6b_m7_quick_open_lists_recent_files_without_a_tab_newest_first` | tối đa 8, mới nhất trước, không có file đang mở tab, không có file đã mất (20, 23) |
| M8 | `g6b_m8_quick_open_falls_back_to_the_files_of_the_root` | chưa có gần đây: tối đa 8 file ở gốc đang chọn, không gồm thư mục; gốc rỗng: danh sách rỗng (21) |
| M9 | `g6b_m9_recent_keeps_twenty_and_no_duplicate` | mở 25 file: giữ 20; mở lại một file: nó lên đầu, không trùng (23) |
| M10 | `g6b_m10_roots_are_data_workflow_plugin_then_the_users_own` | đúng thứ tự; không có workflow hay plugin thì không có gốc đó (24) |
| M11 | `g6b_m11_adding_a_root_picks_it_and_never_adds_it_twice` | thêm: thành gốc đang chọn; thêm lại: số gốc không đổi; hủy hộp chọn: không đổi gì (25) |
| M12 | `g6b_m12_removing_a_root_closes_its_tabs_and_touches_nothing_on_disk` | tab của gốc đó đóng, tab của gốc khác còn, gốc về Dữ liệu app, thư mục và file trên đĩa còn nguyên; ba gốc có sẵn không bỏ được (26) |
| M13 | `g6b_m13_the_workflow_and_plugin_roots_follow_the_page` | đổi workflow: cây đổi theo; rời trang: gốc về Dữ liệu app; tab file đã mở còn và đọc được (27) |
| M14 | `g6b_m14_a_users_root_that_is_gone_shows_an_error_line_and_can_be_removed` | (28) |
| M15 | `g6b_m15_restoring_drops_tabs_of_missing_files` | tab của file mất bị bỏ; tab đang chọn bị bỏ thì chọn Files; không có lỗi (34) |
| M16 | `g6b_m16_a_request_for_a_file_opens_the_dock_and_a_tab` | yêu cầu file: khung mở, có tab; yêu cầu thư mục: tab Files, cây mở tới đó (8) |
| M17 | `g6b_m17_a_link_out_of_a_users_root_cannot_be_opened` | (30) |
| M18 | `g6b_m18_adding_a_root_changes_only_files_dock_json` | sau khi thêm gốc và lưu: trong thư mục dữ liệu app chỉ `files-dock.json` đổi; `settings.json`, cài đặt plugin, cài đặt Trợ lý y nguyên từng byte (31) |
| M19 | `g6b_m19_the_state_to_save_is_equal_when_nothing_saved_changed` | mở đóng thư mục trong cây không làm trạng thái lưu khác đi (plan, rủi ro ghi đĩa) |

## U. Giao diện (dựng HTML như các test hiện có)

| # | Test | File | Đòi |
|---|------|------|-----|
| U1 | `g6b_u1_the_title_bar_has_a_named_files_button_before_the_bell` | `shell.rs` | là `button`, có tên, `aria-pressed` theo trạng thái, đứng trước chuông (1) |
| U2 | `g6b_u2_the_dock_shows_on_every_page_when_open_and_needs_no_workflow` | `shell.rs` | mở: có khung ở trang Workflow, tab plugin, Cài đặt, kể cả khi không mở workflow nào; đóng: không có (2, 3) |
| U3 | `g6b_u3_the_canvas_column_has_no_tab_row_and_no_files_pane` | `canvas/draw.rs` | không `dock-tabs`, không `files-dock` trong cột Hoạt động module (6) |
| U4 | `g6b_u4_the_tab_row_has_files_first_then_file_tabs_then_plus` | `files_dock.rs` | `tablist`; Files đầu, không có nút đóng; tab file có huy hiệu, tên, `title` đường dẫn đầy đủ, nút "Đóng tab <tên>"; một điểm dừng Tab; `+` sau cùng và nằm ngoài vùng cuộn ngang (9, 12, 13, 14) |
| U5 | `g6b_u5_left_and_right_move_between_tabs` | `files_dock.rs` | mũi tên phải, trái, Home, End đổi tab (14) |
| U6 | `g6b_u6_the_files_tab_has_path_refresh_split_and_a_root_picker_that_can_add` | `files_dock.rs` | ô chọn gốc có mục "Thêm thư mục…" ở cuối; nút "Bỏ gốc này" chỉ có khi gốc đang chọn là tự thêm (15, 24, 26) |
| U7 | `g6b_u7_a_file_tab_has_path_reload_and_the_folder_button` | `files_dock.rs` | tên file in đậm; không còn `files-back` (16, 18) |
| U8 | `g6b_u8_split_shows_the_tree_and_the_content_on_both_kinds_of_tab` | `files_dock.rs` | (17) |
| U9 | `g6b_u9_plus_opens_a_named_list_and_says_so_when_empty` | `files_dock.rs` | mỗi dòng là `button` có huy hiệu và đường dẫn; rỗng: "Chưa có file nào để mở nhanh." (20, 21, 22) |
| U10 | `g6b_u10_the_dock_only_reads` | `files_dock.rs` | mọi `data-role` nằm trong danh sách cho phép mới; không có chữ Xóa, Đổi tên, Sửa, Lưu, `delete`, `rename`, `contenteditable`; không có `textarea` hay ô nhập chữ (29) |
| U11 | `g6b_u11_only_the_five_badge_colours_are_hard_coded` | `files_dock.rs` | mã màu cứng duy nhất được phép: `#2563eb`, `#16a34a`, `#d97706`, `#7c3aed`, `#f59e0b`, và `text-white` chỉ trên huy hiệu; cấm `rgb(`, `bg-white`, `text-black`, `bg-black`, `style="color`, `style="background`; cấm `h-screen`, `w-screen`, `100vh`, `100vw`; bảng rộng cuộn trong khung của nó; ảnh `max-w-full` (36) |
| U12 | `g6b_u12_narrow_windows_give_the_dock_the_room` | `shell.rs`, `canvas/draw.rs` | khung mở: vùng nội dung ẩn dưới 640 px; ở trang Workflow cột Hoạt động module ẩn dưới 1280 px; khung đóng: không lớp ẩn nào được thêm (4, Q1) |
| U13 | `g6b_u13_every_new_word_is_in_strings` | `files_dock.rs` | mọi khóa chuỗi mới có trong `strings.rs`; test `g6a_01` sẵn có canh chữ "khối" (38) |
| U14 | `g6b_u14_view_in_files_reaches_the_apps_dock` | `status.rs` | bấm nút: yêu cầu nằm trong ngữ cảnh của app, khung mở (8) |
| U15 | `g6b_u15_an_old_view_json_that_says_files_still_opens_the_canvas` | `canvas/draw.rs` | `view.json` có `dock: files`, `files_split: true`: canvas dựng được, không hàng tab; di chuyển canvas rồi lưu không làm mất pan, zoom (7) |

## Kiểm tay ở bước 9 (không tự động hóa)

N1 đến N12 trên app thật, theme tối và sáng, ba cỡ cửa sổ 1400 x 850, 1000 x 640, 375 x 700. Riêng hộp chọn thư mục của Windows (N6) chỉ kiểm tay được. Kết quả và ảnh ghi vào `converge.md` và `shots/`.

## Đếm

Giữ nguyên 22. Chuyển API 11. Gỡ 11, thay bằng test mới. Test mới 37 (S 3, M 19, U 15).

## Bổ sung ngày 15/12/2026 (điều 39 đến 41 của spec)

| # | Test | File | Đòi |
|---|------|------|-----|
| M20 | `g6b_m20_width_is_kept_at_280_or_more_and_saved_with_max` | `files_model.rs` | độ rộng mặc định 360; đặt nhỏ hơn 280 thì thành 280; độ rộng và phóng to đi vào trạng thái lưu và đọc lại đúng (40, 41) |
| U16 | `g6b_u16_the_max_button_is_beside_plus_and_says_its_state` | `files_dock.rs` | là `button` có tên, đứng ngay sau `+`, `aria-pressed` theo trạng thái; tên đổi giữa Phóng to và Thu nhỏ (39) |
| U17 | `g6b_u17_max_gives_the_dock_the_whole_page_and_the_edge_resizes` | `shell.rs` | phóng to: vùng nội dung ẩn ở mọi cỡ, khung không còn độ rộng cố định, không có thanh kéo; không phóng to: có thanh kéo là `separator` có tên, tới được bằng Tab, mang giá trị độ rộng (39, 40) |

Sửa test đã có vì thêm trường và control mới:
- **S2**: thêm `width` và `max` vào trạng thái mẫu (hai trường mới phải đi vòng ghi rồi đọc).
- **U10**: thêm `files-max` vào danh sách control được phép.
- **U12** (`shell.rs`): độ rộng khung lấy từ biến `--files-w` thay cho lớp cố định 360 px.
- **U8** vẫn đúng: chia đôi hiện cả cây và file; cách xếp là dọc.
