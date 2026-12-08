# Tests G2c, bước nhỏ 2: khung và màu (bước 7, PO duyệt và khóa 2026-12-08)

Trạng thái: **đã duyệt và khóa (2026-12-08)**. Viết test T-11…T-14 trước khi sửa code; không sửa bảng này.

| Mã | Test |
|----|------|
| T-11 | Thanh tiêu đề (`header`) chạy hết chiều ngang trên nền `--surface` (không còn ô `w-56` nền `--sidebar` bọc logo), có `logo`, `AHWorkflow`, `Harness · Workflow · Plugin` và Chuông. |
| T-12 | Cấu hình cửa sổ (`desktop_config`) tắt menu hệ điều hành (`with_menu(None)`). |
| T-13 | Nút thanh bên có cỡ chữ `text-sm` và `font-medium`; mục đang chọn có `bg-[var(--surface)]`, `border-[var(--border-c)]` và vạch chọn `w-1 h-4 rounded-full bg-[var(--accent-c)]`. |
| T-14 | Khung chính và các vùng con ở cả theme tối và sáng dùng biến CSS của mẫu (`--bg`, `--surface`, `--surface-2`, `--sidebar`, `--border-c`, `--text`, `--text-muted`, `--accent-c`), không có màu cứng trong class. |

---

## Lịch sử: Bước nhỏ 1 — thanh bên (đã xong)
T-01…T-10 đã hoàn thành ở PR #165 (`t04` và `t05` được PO cho phép cập nhật ở bước 2 cho phù hợp vị trí và màu logo mới).
