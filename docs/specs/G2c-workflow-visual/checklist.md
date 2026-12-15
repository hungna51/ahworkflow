# Checklist G2c, bước nhỏ 2: khung và màu (bước 4, PO duyệt 2026-12-08)

- [x] Thanh tiêu đề chạy hết chiều ngang, có logo xanh-lục giống mẫu, `AHWorkflow`, `Harness · Workflow · Plugin` và Chuông; không có nút giả.
- [x] Thanh menu hệ điều hành ("Window Edit Help") được tắt (`with_menu(None)`).
- [x] Chữ thanh bên rõ (`text-sm font-medium`), khoảng cách nút `px-2.5 py-2 gap-2.5 rounded-md`; mục đang chọn có nền `--surface`, viền `--border-c` và vạch xanh `w-1 h-4 rounded-full`.
- [x] Hai theme tối và sáng dùng đúng biến màu của mẫu (`--bg`, `--surface`, `--surface-2`, `--sidebar`, `--border-c`, `--text`, `--text-muted`, `--accent-c`), không có màu cứng.
- [x] Test khóa bị ảnh hưởng (`t04`, `t05`) đã liệt kê và PO đã cho phép sửa.
- [x] Cửa sổ 1000 × 640 và hai theme nằm trong tiêu chí nghiệm thu; có ảnh chụp app thật để PO duyệt.

---

## Lịch sử: Bước nhỏ 1 — thanh bên (đã xong)
- [x] Thanh bên chỉ còn Workflow, Cài đặt, Thu gọn; danh sách workflow chuyển sang menu nút +.
- [x] Không có nút giả.
- [x] Kích thước cột mở rộng 224 px, thu gọn 56 px.
