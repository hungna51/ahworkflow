# G14 v2, việc A1: bộ test (bước 7)

Duyệt theo `plan-g14-g18/plan.md` mục 1 khoản 3 và 4 (PO cho AI tự duyệt và đổi đúng các dòng liệt kê). Test mới nằm trong `crates/ahw-app/src/plugin_orders.rs` và `plugin_table.rs`; HTML dựng bằng `dioxus_ssr`.

| Mã | Điều | Kiểm |
|---|---|---|
| BG-78 | 1.1 | Các nguồn là `role=tablist/tab`; tab chọn có `aria-selected=true` và `tabindex=0`, tab khác `-1`; chỉ bo hai góc trên |
| BG-79 | 1.1 | `step`: → ← quay vòng, Home, End; phím khác không đổi tab |
| BG-80 | 1.2 | Thanh công cụ một hàng: ô ALL, ô tìm có Ctrl K ở bên trái; ba nút chỉ biểu tượng, mỗi nút có `title` và `aria-label`, ở nhóm bên phải; mọi nút có tên |
| BG-81 | 1.4 | Không còn: tiêu đề phần lọc, Tài khoản, nút Lọc, Chế độ xem của tôi, "500 đơn đầu", ghi chú cắt, form; bảng còn |
| BG-82 | 1 | Không có `on_run` hoặc không có ô `nguon`: vẽ như cũ |
| BG-83 | 1.1, 1.5 | Bấm tab gửi nút "Lọc" với `nguon` mới và ô chữ trống; tìm gửi `tim` và giữ các ô còn lại |
| BG-84 | 1.1, 26 | Gạch chân có đường cong lò xo và `motion-reduce:transition-none`, màu từ biến theme |
| BG-85 | 3, 4, 26 | Nhãn, thẻ người `rounded-lg`; chỉ chấm 10 px còn `rounded-full`; mã đơn không `underline`, hàng `cursor-pointer` |

Test khóa đổi: BG-29 (`rounded-full` thành `rounded-lg`), BG-36 (thêm `overflow-y-auto`, `max-h-`). Xem `plan.md`.

Chưa kiểm bằng test (làm ở việc A4): chuyển động thật, màn 375 px, so ảnh 01 và 02 ở hai theme.
