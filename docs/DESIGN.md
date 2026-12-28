# DESIGN.md: AHWorkflow (ohta_teams_rust_preview.html)

Hướng thiết kế suy ra từ giao diện hiện tại, để antislop (R-37) có direction. Sửa lại nếu sai ý bạn.

Dial: ENERGY 1 / RHYTHM 1 / MOTION 1

Reading this as: công cụ nội bộ để dựng và chạy workflow xử lý đơn kim loại tấm, cho kỹ sư OHTA dùng cả ngày, phong cách bảng điều khiển đặc, dial ENERGY 1 / RHYTHM 1 / MOTION 1.

## Lý do từng quyết định (R-31)

- **Nền tối là mặc định, có nút chuyển sáng.** Người dùng ngồi lâu cạnh bản vẽ CAD tối; chế độ sáng cho văn phòng. Cả hai theme phải đủ tương phản.
- **Màu:** nền xám trung tính, một màu nhấn xanh dương (`--accent-c`) cho hành động chính. Xanh lá, vàng, đỏ chỉ dành cho trạng thái (đạt, cảnh báo, lỗi). Màu từng luồng do người dùng chọn.
- **Bố cục đều (RHYTHM 1).** Màn hình công cụ cần vị trí cố định để quen tay: thanh trái, vùng làm việc giữa, khung Hoạt động khối bên phải.
- **Mật độ cao, chữ nhỏ (`text-xs`).** Nhiều thông tin trên một màn hình. Chuột giữ kích thước gọn; màn hình cảm ứng tự nâng vùng bấm lên 44px (`@media (pointer: coarse)`).
- **Lưới nền `.cad-grid` chỉ ở canvas sơ đồ.** Giúp căn khối theo bước 10px, đúng với cách đọc bản vẽ CAD.
- **Icon nét mảnh, bo tròn, tự vẽ inline.** Đồng nhất với nhau và không phụ thuộc thư viện ngoài. Chỉ dùng icon khi có nghĩa; nhiều nút chỉ có chữ.
- **Chuyển động tối thiểu (MOTION 1).** Hover và đổi trạng thái. Chạy mô phỏng chỉ đánh dấu khối đang chạy. Tôn trọng `prefers-reduced-motion`.
- **Tab Lịch được chuyển động nhiều hơn (G28).** PO chọn các mẫu Lucian UX/UI #031, #431, #470 cho riêng tab này: trượt khi đổi tuần, thẻ nảy vào ô khi thả, nút Hoàn tác đếm ngược. Các trang khác giữ MOTION 1. Vẫn tắt hết khi `prefers-reduced-motion`.
- **Logo (gradient xanh dương sang xanh lá):** logo hiện có của AHWorkflow, giữ nguyên. Cần bạn xác nhận đây là logo của bạn (R-23).

## Kiểm tra tự động

Mỗi lần sửa file HTML, chạy:

```powershell
node tools/check-ui.mjs "C:\Users\oftby\Desktop\ohta_teams_rust_preview.html"
```

Nếu thêm hoặc đổi class Tailwind, build lại CSS tĩnh (thay cho script Tailwind trên mạng):

```powershell
node tools/build-css.mjs "C:\Users\oftby\Desktop\ohta_teams_rust_preview.html"
```
