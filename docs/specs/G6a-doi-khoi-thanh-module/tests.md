# G6a: Bộ test (bước 7)

Trạng thái: **PO duyệt trong chat (2026-12-15): chỉ sửa nhóm A, giữ nhóm B. Đã khóa.** Sau khi PO thu hẹp phạm vi còn phần hiển thị: A1 đến A12 và G6a-01 đã làm; A13, A14 hoãn cùng mục B của spec.

**Sửa sai khi làm:** dòng 2113 của `as28_an_edit_of_the_assistant_changes_the_file_and_the_box_can_undo_it` (`crates/ahw-app/src/assistant.rs`) bị xếp nhầm vào nhóm B. Đó là nhãn hoàn tác do app sinh từ chuỗi `assistant.edit_move_block`, nên thuộc nhóm A; chữ mong đợi đã đổi thành "dời module a". Dòng 2102 cùng test (tin người dùng gõ) giữ nguyên.

## Cần PO chốt trước

Trong test có 44 dòng chứa "khối", chia hai nhóm:

- **Nhóm A, 22 dòng trong 13 test:** test so chữ **do app sinh ra**. App đổi chữ thì test phải đổi theo, nếu không sẽ đỏ.
- **Nhóm B, 22 dòng trong 18 hàm:** "khối" nằm trong **dữ liệu mẫu** đưa vào test: tin nhắn người dùng gõ ("dời khối a"), tóm tắt trong nhật ký ("thêm khối"), tên đặt tay ("Khối đầu"). App không sinh ra các chữ này. Test vẫn xanh nếu để nguyên.

**Đề xuất: chỉ sửa nhóm A, giữ nguyên nhóm B.** Lý do: đụng ít test khóa nhất; và dữ liệu thật của người dùng (nhật ký, chat cũ) vẫn có chữ "khối" theo điều 12 của spec, nên dữ liệu mẫu có "khối" là đúng thực tế.

Nếu duyệt đề xuất này thì spec sửa hai chỗ:
- Điều 15: "22 dòng nhóm A trong `tests.md`" thay cho "36 chỗ … 10 chỗ".
- N1: thêm "trừ dữ liệu mẫu nhóm B trong `tests.md`".

## Nhóm A: sửa chữ mong đợi

Mỗi dòng chỉ thay đúng chữ "khối" thành "module" (hoặc "Khối" thành "Module"). Không đổi điều kiện kiểm, không thêm bớt `assert`.

| # | File | Test | Dòng | Chữ mong đợi mới |
|---|------|------|------|------------------|
| A1 | `crates/ahw-app/src/canvas/draw.rs` | `p02_the_count_chip_shows_the_real_number_of_blocks_and_wires` | 4221, 4227 | "2 module · 1 dây nối" |
| | | | 4249 | "3 module · 1 dây nối" |
| | | | 4251, 4253 | "3 module · 0 dây nối" |
| | | | 4252 | "0 module · 0 dây nối" |
| A2 | `crates/ahw-app/src/canvas/draw.rs` | `p03_the_toolbar_is_in_the_head_with_every_button_in_order_and_named` | 4271 | "+ Thêm module" |
| A3 | `crates/ahw-app/src/canvas/draw.rs` | `p08_the_head_uses_theme_colours_only_and_a_big_workflow_still_draws_in_time` | 4381 | "100 module · 294 dây nối" |
| A4 | `crates/ahw-app/src/files_dock.rs` | `fl18_a_block_with_no_workspace_gets_a_line_saying_so_not_an_error` | 1236, 1239 | "Module này chưa có dữ liệu" |
| A5 | `crates/ahw-app/src/model_cost.rs` | `a23_01_a_card_per_model_in_use_shows_the_right_block_count` | 821 | "2 module" |
| | | | 827 | "1 module" |
| A6 | `crates/ahw-app/src/model_cost.rs` | `a23_02_pressing_a_block_moves_it_to_the_chosen_model_and_the_card_follows` | 843 | "2 module" |
| A7 | `crates/ahw-app/src/palette.rs` | `p05_the_drawer_has_a_title_and_a_close_button` | 379 | "Thêm module" |
| A8 | `crates/ahw-app/src/plugins_page.rs` | `pl18_the_list_shows_every_plugin_with_its_facts_a_named_switch_and_the_reason_of_a_failure` | 895 | "1 module · 1 công cụ · 1 tab", "1 module · 0 công cụ · 0 tab" |
| A9 | `crates/ahw-app/src/plugins_page.rs` | `pl19_the_install_card_lists_every_command_and_cancel_installs_nothing` | 933 | "1 module · 1 công cụ · 1 tab", "module k_alpha: ". Tham số `--khoi` trong lệnh mẫu giữ nguyên |
| A10 | `crates/ahw-app/src/plugins_page.rs` | `pl20_the_remove_card_counts_the_blocks_in_use_and_cancel_changes_nothing` | 1016 | "2 module đang dùng trong 1 workflow: wf1" |
| A11 | `crates/ahw-app/src/plugins_page.rs` | `pl20_confirming_removes_the_plugin_its_folder_and_its_keys` | 1036 | "Chưa workflow nào dùng module của plugin này." |
| A12 | `crates/ahw-app/src/storage_page.rs` | `e24_page_shows_folder_four_choices_and_the_plan_with_a_confirm_and_cancel` | 358, 378 | "Đầu ra của module cuối không nối dây" |
| A13 | `crates/ahw-core/tests/ad18_compact.rs` | `ad22_the_request_names_the_four_items_and_the_summary_is_masked_and_costed` | 432 | "module" (yêu cầu tóm tắt phải nêu "tên module") |
| A14 | `crates/ahw-core/tests/ad28_pool.rs` | `ad31_a_conflict_tells_both_chats_and_the_loser_on_its_next_turn` | 436 | "đã đổi module `x`, khóa `k` ở `p` từ `a1` thành `b1`" |

Số dòng theo `staging` 2179747 cộng commit cd5d24a; lệch vài dòng sau rebase thì lấy theo tên test.

## Nhóm B: dữ liệu mẫu, giữ nguyên

| File | Hàm | Dòng | Chữ | Là gì |
|------|-----|------|-----|-------|
| `ahw-app/src/a11y.rs` | `e26_03_…` | 763 | "thêm khối" | tóm tắt một dòng nhật ký mẫu |
| `ahw-app/src/a11y.rs` | hai hàm dựng khung (`ssr`, `Frame`) | 1152, 1281 | "dời khối a" | nhãn hoàn tác mẫu |
| `ahw-app/src/actions_page.rs` | `e17_…`, `e18_…` | 316, 342, 450 | "thêm khối" | tóm tắt nhật ký mẫu |
| `ahw-app/src/assistant.rs` | `as26_…` | 1924 | "Có hai khối" | câu trả lời giả của model |
| `ahw-app/src/assistant.rs` | `as28_…`, `ad36_…`, `m8_…`, `ad40_…` | 2102, 2113, 2479, 2488, 2560, 2661 | "dời khối a" | tin người dùng gõ; tên chat lấy từ tin đó |
| `ahw-app/src/canvas/draw.rs` | `b07_…` | 2383 | "Khối số {i}" | tên đặt tay cho 100 module mẫu |
| `ahw-core/tests/ad24_flow_tools.rs` | `ad25_…` | 342 | "thêm một khối" | tin người dùng gõ |
| `ahw-core/tests/ad32_actions.rs` | `ad32_…`, `ad34_…` | 151, 156, 456 | "thêm khối", "…vào khối x" | nhật ký mẫu, tin người dùng gõ |
| `ahw-core/tests/as11_agent.rs` | `as12_…` | 60 | "tạm dừng khối b" | tin người dùng gõ |
| `ahw-core/tests/e23_cli.rs` | `e23_…` | 132 | "thêm khối" | nhật ký mẫu |
| `ahw-core/tests/v1_model_fields.rs` | `v1_02_…` | 40, 47 | "Khối đầu" | mô tả đặt tay |

## Test mới

**G6a-01** `g6a_01_no_ui_string_says_khoi`, trong `crates/ahw-app/src/strings.rs`:
- duyệt mọi giá trị của bảng chuỗi giao diện;
- đổi về chữ thường;
- đòi không giá trị nào chứa "khối"; khi sai, in ra khóa của chuỗi vi phạm.

Test này đỏ trước khi thay chữ (45 chỗ) và xanh sau đó. Nó giữ cho chữ "khối" không quay lại giao diện ở các đợt sau.

## Kiểm tay ở bước 9 (không tự động hóa)

N4 (mở workflow cũ), N5 (ảnh 2 theme và 375 px ở 5 chỗ chật), N6 (hỏi Trợ lý, cần khóa API trong biến môi trường). Kết quả ghi vào `converge.md`.
