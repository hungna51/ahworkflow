# G6c: Bộ test (khóa ở bước 7)

Trạng thái: đã duyệt và khóa (PO, 2026-12-16).

| Mã | Tên test | Kiểm | Điều |
|----|----------|------|------|
| C1 | `g6c_c1_a_file_and_a_folder_both_get_show_and_copy_in_that_order` | File và thư mục đều có hai mục, đúng thứ tự | 2, 9 |
| C2 | `g6c_c2_an_item_added_to_the_list_shows_only_where_it_applies` | Thêm một mục chỉ cho thư mục: có ở thư mục, không có ở file | 8, 10 |
| C3 | `g6c_c3_show_in_folder_reveals_the_full_path_of_a_file_or_a_folder` | Gọi Explorer với đường dẫn đầy đủ | 2 |
| C4 | `g6c_c4_copy_path_copies_the_full_path_of_the_entry_itself_and_says_so` | Chép đường dẫn của chính file; có dòng "Đã chép đường dẫn" | 2, 5, Q2 |
| C5 | `g6c_c5_a_file_that_is_gone_or_an_explorer_that_fails_leaves_an_error_line` | File mất: không gọi Explorer, có dòng lỗi. Explorer lỗi: có dòng lỗi | 6 |
| C6 | `g6c_c6_a_path_outside_the_root_does_nothing` | `..` bị chặn, không gọi gì | 6 |
| C7 | `g6c_c7_no_menu_is_drawn_until_one_is_asked_for` | Không có `role="menu"` khi chưa mở | 1 |
| C8 | `g6c_c8_the_menu_is_at_the_pointer_with_two_named_items` | `role="menu"` có tên, hai `role="menuitem"`, tại tọa độ con trỏ, có lớp phủ đóng menu | 1, 2, 3 |
| C9 | `g6c_c9_the_copied_line_is_a_status_in_the_dock` | Dòng "Đã chép đường dẫn" nằm trong `files-notice`, `role="status"` | 5 |
| C11 | `g6c_c11_arrows_step_through_the_menu_and_stop_at_its_ends` | Mũi tên lên/xuống, Home, End | 4 |
| C10 | (cả bộ) | Mọi test có trước G6c qua mà không sửa | |

Không test tự động được, thử tay ở bước 9: chuột phải thật, phím Menu / Shift+F10, Esc, bấm ra ngoài, cuộn, Explorer mở đúng chỗ, dán thử clipboard.
