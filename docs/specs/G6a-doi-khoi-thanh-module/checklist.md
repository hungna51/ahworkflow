# G6a: Soát spec (bước 4)

Trạng thái: **PO duyệt trong chat (2026-12-15)**. Soát `spec.md` đã đủ và rõ chưa.

| # | Câu soát | Kết quả | Căn cứ |
|---|----------|---------|--------|
| 1 | Mục tiêu nói rõ người dùng thấy gì khác | Đạt | Mục "Mục tiêu" |
| 2 | Mọi nơi có chữ "khối" đều được xếp vào "đổi" hoặc "giữ" | Đạt | Bảng hiện trạng 8 nhóm; điều 1 đến 9 (đổi), 10 đến 14 (giữ) |
| 3 | Quy tắc viết hoa đủ để hai người làm ra cùng kết quả | Đạt | Điều 2, Q1 |
| 4 | Dữ liệu cũ của người dùng được nói rõ | Đạt | Điều 11, 12; N4 |
| 5 | Test khóa: nói rõ được sửa gì và không được sửa gì | Đạt | Điều 15; danh sách từng test nộp ở bước 7 |
| 6 | Mỗi điều trong phạm vi có tiêu chí kiểm được | Đạt | A, B, C: N1. Điều 6: N2. D: N4. Điều 5: N6. Giao diện: N5 |
| 7 | Tiêu chí đo được, không dùng chữ mơ hồ | Đạt | N1 là 0 kết quả tìm; N3 là lệnh; N5 nêu tên 5 chỗ phải chụp |
| 8 | Có ranh giới ngoài phạm vi | Đạt | Mục "Ngoài phạm vi" |
| 9 | Trợ năng | Đạt | Điều 3: `aria-label` và `title` đổi theo |
| 10 | Câu hỏi mở đã chốt hết | Đạt | PO đồng ý cả 6 câu, 2026-12-15 |

## Chỗ còn mỏng, đã ghi nhận

- **N6 phụ thuộc khóa API.** Không có khóa thì không kiểm được trên model thật. Plan ghi cách xử lý: báo "chưa kiểm", không bịa.
- **Điều 2 có phần phán đoán** ở các chuỗi là mảnh câu. Plan bắt đọc lại từng dòng `git diff`; ảnh bước 9 là lần soát thứ hai.
- **Plugin bên ngoài** (điều 14) vẫn có thể hiện chữ "khối" trong mô tả của họ. Chấp nhận, vì app không sửa chữ của plugin.

Kết luận: spec đủ và rõ để sang bước 5. Không cần quay lại bước 2.
