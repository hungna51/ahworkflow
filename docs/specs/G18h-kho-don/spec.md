# G18h: màn hình kho đơn hoàn thành và dữ liệu gia công, giá trong AHW

Ngày: 23/12/2026. Người viết: AI. Dữ liệu trong ví dụ là bịa.
Trạng thái: **PO đã duyệt spec chung G18g và G18h (23/12/2026).** Tệp này chỉ ghi phần màn hình AHW.
Nền: [G18c](../G18c-kho-tri-thuc/spec.md), [G18f](../G18f-nhom-cong-ty/spec.md).

## 1. Tab mới trong màn Kho tri thức

1. **Gia công**, **Bảng giá**, **Thuật ngữ**, **Trường hợp**: xem theo trang, tìm chữ, lọc «Cần xác nhận». Bấm một dòng mở khung bên phải để thêm, sửa, bỏ, xác nhận, xem lịch sử và hoàn tác.
2. **Trường hợp** có hai bảng: trường hợp đã gặp và lỗi đã gặp ở đơn. Cột của mỗi bảng do máy chủ kho gửi, màn hình không ghi cứng.
3. Sửa dòng giá hoặc số bẻ phải xem số cũ và số mới rồi mới ghi. Bỏ dòng nào cũng hỏi lại.
4. Bảng giá và Gia công ghi: «CAD và web tính tiền chưa đọc từ đây.»
5. Dòng công đoạn có «Xem liên quan»; dòng khuôn có «Số bẻ theo khuôn».
6. **Đơn hoàn thành**: danh sách có tìm, lọc «Cần xem», tìm chữ trong mọi chat. Mở đơn thấy đầu đơn (ghi chú, tệp chat không còn tải được, dấu «Đã chốt», chốt và mở chốt), lỗi đã gặp ở đơn (trên phần tấm), từng tấm, tệp theo năm phần, chat, lịch sử của đơn (gập lại). Tấm chỉ cắt ghi «Chỉ cắt» (không phải cảnh báo) và mở được file S, không có thì file A. Đơn từng lỗi có dấu «Từng lỗi» trong danh sách.
7. Tấm có hình: «Đã tách», «Đã xem», «Cần xem» (kèm lý do và nút «Đã xem»), «Lấy từ đơn X» mở đơn đó. Câu so khổ tấm hiện nguyên văn; «Chưa có số khổ» là dòng mờ, câu khác là cảnh báo.
8. Tệp mở bằng chương trình mặc định. Loại không an toàn hoặc không có trên máy thì nói rõ.

## 2. Tab Vật liệu

1. Thêm cột nhóm vật liệu, bề mặt, chế độ cắt; lọc theo từng cột và theo loại bẻ; sửa được ba trường mới.
2. Khi đã chép một lần từ bảng FNAME DATA, vật liệu sửa được trong AHW và dòng nguồn ghi đã tắt cập nhật hằng ngày.
3. Khung vật liệu có mục «Số bẻ»: chọn độ dày rồi xem từng nhóm số.
4. Có thêm hai danh sách «Bề mặt» và «Khổ tấm».

## 3. Ngoài phạm vi

Số đếm trên nhãn các tab mới. Công thức tính bẻ và tính tiền.
