# G14: Checklist (bước 4)

Trạng thái: **PO duyệt và đồng ý cả 4 đề xuất ngày 17/12/2026.** Bốn điểm dưới đây là quyết định đã chốt. Soát `spec.md` và `plan.md` ngày 17/12/2026.

## Đã đủ và rõ

| Soát | Kết quả | Ở đâu |
|---|---|---|
| Ô giàu: kiểu, màu, nhiều nhãn | Rõ | Điều 1, 8, 14 |
| Màu dòng đọc được ở hai theme | Rõ, có cách kiểm bằng số | Điều 9, plan 3 |
| Dòng nhóm: dữ liệu, hiển thị, thu/mở, cấp 2 | Rõ | Điều 3, 4, 10, 11 |
| Bấm dòng | Rõ, như G8; dòng nhóm không chạy lệnh | Điều 12 |
| Cuộn ngang, cột đầu cố định | Rõ | Điều 13, bước 2 câu 1 |
| JSON sai, giới hạn | Rõ | Điều 14 đến 16 |
| Màn hình cũ không đổi | Rõ, plan giữ nguyên kiểu cũ | N1, plan 1 |
| Màu lấy từ SharePoint | Rõ, đã đọc trên dữ liệu thật | Điều 17 đến 19, plan 4 |
| Chế độ xem tự tạo | Rõ | Bước 2 câu 3 |
| Thứ tự làm và chỗ chạm PR 38 | Rõ | Bước 2 câu 4, plan 5 |

## Còn thiếu hoặc mơ hồ (kèm đề xuất)

1. **Thu một nhóm rồi bấm "Làm mới":** spec nói mất trạng thái thu/mở khi màn hình dựng lại (điều 11). Người dùng có thể thấy phiền khi thu nhiều nhóm.
   Đề xuất: **giữ như spec**: mất khi dựng lại, mở hết. Lý do: đơn giản, không phải lưu gì. Muốn nhớ thì làm sau.
2. **Màu dòng khi đơn vừa được chọn (bấm mở):** OHTA Teams không có chọn dòng. Đề xuất: **không thêm** trạng thái chọn; chỉ có viền focus khi dùng bàn phím (N2).
3. **Biểu thức có `@me` (người đang đăng nhập)** có thể xuất hiện ở chế độ xem khác. Đề xuất: plugin hiểu `@me` là email của tài khoản đang chọn ở tab, như "của tôi" của issue 35.
4. **Ngày theo múi giờ nào khi so với `@now`:** đề xuất **giờ của máy**, như cách G5a đọc ngày (cùng múi với người dùng ở Teams).
