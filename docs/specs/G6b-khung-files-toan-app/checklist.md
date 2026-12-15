# G6b: Soát spec (bước 4)

Trạng thái: **PO duyệt trong chat (2026-12-15)**. Soát `spec.md` đã đủ và rõ chưa.

| # | Câu soát | Kết quả | Căn cứ |
|---|----------|---------|--------|
| 1 | Mục tiêu nói rõ người dùng thấy gì khác | Đạt | Mục "Mục tiêu", hai phần tách nhau |
| 2 | Mỗi nhóm hành vi có trạng thái đầu, thao tác, kết quả | Đạt | Điều 9 đến 28 |
| 3 | Trường hợp rỗng | Đạt | Điều 17 (chưa có file), 21 (không có gì để mở nhanh), 8 (module chưa có dữ liệu) |
| 4 | Trường hợp lỗi | Đạt | Điều 19 (file mất), 28 (gốc mất), 35 (file trạng thái hỏng) |
| 5 | Giới hạn bằng con số | Đạt | 360 px, 640 px, 1280 px, 8 dòng mở nhanh, 20 file gần đây, 500 mục, 1 MiB |
| 6 | An toàn và quyền riêng tư | Đạt | Mục G: chỉ đọc, chặn liên kết ra ngoài, không mở rộng quyền của Trợ lý và plugin, không ghi nội dung file vào nhật ký |
| 7 | Dữ liệu cũ | Đạt | Điều 7 (`view.json` cũ) |
| 8 | Nhớ trạng thái: nhớ gì, ở đâu, hỏng thì sao | Đạt | Mục H |
| 9 | Trợ năng | Đạt | Điều 1, 9, 14, 37 |
| 10 | Bề rộng cửa sổ | Đạt | Điều 3, 4, Q1; plan mục 4 |
| 11 | Mỗi điều có tiêu chí kiểm được | Đạt một phần | Xem "Chỗ còn mỏng" |
| 12 | Ngoài phạm vi ghi rõ | Đạt | 12 mục |
| 13 | Câu hỏi mở đã chốt | Đạt | PO đồng ý cả 6 câu |
| 14 | Test khóa bị đụng được nêu trước | Đạt | Bảng "Test khóa bị đụng"; chi tiết ở bước 7 |

## Chỗ còn mỏng, sẽ lấp ở bước 7 bằng test, không cần quay lại bước 2

- **Điều 12, 13, 14** (cuộn ngang hàng tab, `title` khi trùng tên, bàn phím) chưa có tiêu chí N riêng. Bước 7 thêm test cho từng điều.
- **Điều 23** (20 file gần đây, bỏ file đã mất), **25** (không thêm trùng gốc, hủy hộp thoại), **35** (file trạng thái hỏng) chưa có tiêu chí N riêng. Bước 7 thêm test mô hình.
- **Điều 31** (không mở rộng quyền) không kiểm được bằng thao tác tay. Bước 7 thêm test: sau khi thêm gốc, danh sách thư mục mà Trợ lý và plugin được đọc không đổi.
- **Ổ mạng chậm:** spec không đặt giới hạn thời gian đọc. Plan ghi cách xử lý: thấy treo thì mở thẻ riêng.

Kết luận: spec đủ và rõ để sang bước 5. Không cần quay lại bước 2.
