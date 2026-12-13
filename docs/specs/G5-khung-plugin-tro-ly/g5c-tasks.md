# Tasks G5c (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc một nhánh, một PR vào `staging`. Test mã `FL-..` ở `g5c-tests.md`. Viết test trước, rồi mới viết code; không sửa test khóa.

## Lõi
- **F1.** `ahw-core/src/files.rs`: `safe_path`, `list_dir`, sắp xếp, giới hạn 500 mục. Test FL-01 đến FL-04.
- **F2.** `read_preview`: phân loại, văn bản, JSON, CSV (bộ đọc viết tay), ảnh (`data:` URL), nhị phân, cắt 1 MB. Test FL-05 đến FL-10.
- **F3.** `View.dock`, `View.files_split` ở `settings.rs`; hàng tab cột phải (`dock.rs`), mở rộng được cho G5d. Test FL-11, FL-12.

## Giao diện
- **F4.** `files_dock.rs`: ô chọn gốc, cây tải lười, xem nhanh, chia đôi, làm mới. Test FL-13 đến FL-16.
- **F5.** Nút "Xem trong khung Files" ở trạng thái khối; `OpenFolder::open_file`. Test FL-17, FL-18.
- **F6.** Bàn phím cây, tên truy cập, CSS (`node tools/app-css/build.mjs`), chuỗi, hai theme, 1000 x 640 và 375 x 700, ảnh chụp vào `converge.md`; bước 9 theo `g5c-tests.md`. Test FL-19, FL-20.

## Chia việc hai máy
Phụ thuộc: F2 ← F1; F4 ← F1, F2, F3; F5 ← F3, F4; F6 ← F4, F5. F1 và F3 độc lập.

| Máy | Việc theo thứ tự |
|---|---|
| **Máy 2** | F1 → F2 (lõi, không đụng giao diện) |
| **Máy 1 (robot)** | F3 → F4 → F5 → F6 |

G5c chạm `status.rs`, `inspector.rs` và `View` mà G5a và G5b ít đụng; xung đột chủ yếu ở `strings.rs` và `app.css` (sinh tự động, không sửa tay).

## Soát lệch (bước 6)
- Spec mục 12 (khung bên phải, cây, nhớ trạng thái, "Mở thư mục" chuyển thành xem trong khung) → E1, E2, E6, E7 → F3, F4, F5; tiêu chí 9 → FL-01 đến FL-10, FL-14.
- Mục 13 (xem nhanh chỉ đọc, 1 MB, loại file) → E3, E4 → F1, F2, F4; FL-05 đến FL-10, FL-14, FL-15.
- Mục 14 (chia đôi, bàn phím, hai theme, 375 px) → E6, E8 → F4, F6; tiêu chí 10, 17 → FL-16, FL-19, FL-20 và kiểm tay.
- **Lệch đã sửa khi soát:** spec mục 12 nói "Mở thư mục của Inspector chuyển thành xem trong khung, vẫn giữ nút mở File Explorer"; plan E7 thêm một nút mới thay vì đổi nút cũ, vì test khóa `v28_04` và `v31_04` yêu cầu nút "Mở thư mục" mở File Explorer. Đã ghi vào mục "Bổ sung từ G5c" của `spec.md`. Spec mục 14 nói "khung thành lớp phủ ở màn hẹp"; plan E1 dùng đúng chỗ của Inspector (xếp dưới canvas ở 375 px) nên không cần lớp phủ; cũng đã ghi.
- **Không còn lệch.** Không có việc nào không có test, không có test nào không có việc.
