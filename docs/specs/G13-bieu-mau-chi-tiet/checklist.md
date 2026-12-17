# G13: Checklist (bước 4)

Trạng thái: **chờ QA (PO) duyệt.** Soát `spec.md` (điều 1 đến 24, N1 đến N5, mục "Đã chốt ở bước 2") và `plan.md` (gồm mục 8 đã trả lời) ngày 17/12/2026.

## Đã đủ và rõ

| Soát | Kết quả | Ở đâu |
|---|---|---|
| Mọi kiểu ô có cách hiển thị | Đủ 9 kiểu | Điều 2, 6 |
| Ô trống hiện gì | Rõ | Điều 2, 6 |
| Bố cục theo bề rộng, có 375 px | Rõ | Điều 4, 5, N3 |
| Nhãn màu đọc được ở hai theme | Rõ, có cách chọn màu chữ | Điều 7, plan 3.2 |
| Sửa: từng ô, sửa tất cả, lưu, hủy, phím | Rõ | Điều 9 đến 11, bước 2 câu 1 và 2 |
| Lưu lỗi không mất chữ | Rõ | Điều 11 |
| Lưu chỉ gửi ô đã đổi | Rõ | Điều 11 |
| Rời tab khi đang sửa | Rõ (mất thay đổi, không hỏi) | Điều 13 |
| JSON sai, quá giới hạn, bí mật | Rõ | Điều 14 đến 16 |
| Plugin không dùng `form` không bị ảnh hưởng | Rõ | N1 |
| Lấy bố cục từ SharePoint, khi không có định dạng | Rõ, đã kiểm với dữ liệu thật | Điều 18, plan 2 |
| Màu lựa chọn từ SharePoint | Rõ, đã kiểm với dữ liệu thật | Điều 19, plan 2 |
| Quyền sửa | Rõ | Điều 21 |
| Làm mới sau khi sửa trong ứng dụng | Rõ | N4, plan 8 |
| Ngoài phạm vi | Rõ (ảnh đại diện, công thức ẩn hiện, chân, ảnh đầu, thêm mục, bình luận) | "Ngoài phạm vi" |

## Còn thiếu hoặc mơ hồ (quay lại bước 2)

Mỗi câu có đề xuất. Trả lời "đồng ý" thì AI ghi vào spec rồi sang bước 5.

1. **Cột ngày có giờ.** Danh sách thật có cột `DateTime`. SharePoint phân biệt cột "chỉ ngày" và "ngày và giờ"; spec chỉ có `date` dạng `YYYY-MM-DD`.
   Đề xuất: thêm kiểu `datetime`:
   - hiện ngày và giờ theo định dạng của ứng dụng;
   - sửa bằng ô ngày cộng ô giờ;
   - plugin chọn `date` hay `datetime` theo cách cột được khai.
2. **Xóa giá trị một ô.** Spec chưa nói có cho làm trống một ô đã có giá trị không.
   Đề xuất: có. Ô nhập để trống, hoặc bỏ chọn hết, thì lưu gửi `null`.
3. **Ô bắt buộc.** SharePoint có cột bắt buộc; spec chưa có.
   Đề xuất: ô có `required: true`:
   - nhãn có dấu `*`;
   - Lưu bị chặn khi ô đó trống, kèm lời báo tại ô;
   - plugin điền theo cột bắt buộc của SharePoint.
4. **Chữ nhiều dòng dạng định dạng (rich text).** Cột ghi chú của SharePoint có thể chứa HTML.
   Đề xuất:
   - plugin đổi HTML thành chữ thường, giữ xuống dòng, bỏ thẻ, trước khi gửi cho AHW;
   - ô rich text không sửa được trong biểu mẫu, để khỏi làm mất định dạng gốc.
5. **Hai người cùng sửa một đơn.** Người khác sửa đơn sau khi biểu mẫu mở mà trước khi lưu.
   Đề xuất: lưu ghi đè đúng các ô đã đổi; ô không đổi giữ giá trị mới của người kia. Lưu xong dựng lại từ SharePoint nên thấy ngay bản mới nhất. Không khóa, không báo xung đột.
6. **Liên kết trong "Sao chép liên kết".** Spec ghi "tới đơn trên Teams". Plan dùng trang xem mục của danh sách (`DispForm.aspx?ID=`), mở trong trình duyệt hoặc ứng dụng Lists, không mở thẳng trong Teams.
   Đề xuất: dùng liên kết `DispForm.aspx`, vì Teams không có liên kết thẳng ổn định tới một mục. Sửa chữ spec thành "liên kết tới đơn trên Lists".
7. **Ô `editable` khi biểu mẫu không có `save`.** Spec chưa nói.
   Đề xuất: AHW coi mọi ô là không sửa được, không hiện "Sửa tất cả". Không báo lỗi.
8. **Đầu biểu mẫu khi biểu thức nhắc tới cột không có giá trị.** Ví dụ `'No. ' + [$Title]` mà đơn chưa có Title.
   Đề xuất: phần cột trống thành chuỗi rỗng. Cả `title` trống thì dùng giá trị cột Title, hoặc mã mục nếu Title cũng trống.

## Soát plan

- Plan phủ mọi điều của spec: điều 1 đến 16 ở mục 3, điều 17 đến 24 ở mục 4, N1 đến N5 ở mục 3, 4 và 7.
- Mỗi PR dự kiến dưới 1500 dòng. A2 và A3 là hai phần lớn nhất; chia đúng như mục 6.
- Rủi ro test khóa đã ghi ở plan mục 5; bước 6 sẽ liệt kê từng dòng.
