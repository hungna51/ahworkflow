# G33: đối chiếu spec với mã

Ngày 01/01/2027. "App thật" là bản debug chạy trên AI-OFT với Teams giả và Claude giả (`tools/fake-phone/thu.mjs`). "Android" là máy giả lập Android 14 trên AI-OFT, khóa bằng mã PIN, không có vân tay.

| Nghiệm thu (spec mục 10) | Kiểm bằng gì | Kết quả |
|---|---|---|
| 1. Điện thoại dùng 4G thấy danh sách phiên | Chưa: cần Tailscale của PO | **Chưa thử** |
| 2. Bước và nhật ký đổi theo trong 3 giây | Trang web với máy chủ giả, đọc lại mỗi 2 giây | Đạt |
| 3. Trả lời từ điện thoại, phiên chạy tiếp | App thật | Đạt |
| 4. Duyệt gửi, bấm hai lần một tin | App thật, Teams giả. Chưa gửi ở đơn 132307 | Đạt với Teams giả |
| 5. Hủy xác nhận thì không làm gì | Android, hủy hộp mã PIN | Đạt |
| 6. Gọi cổng thiếu khóa, thiếu chữ ký bị từ chối | Test `phone::http` qua cổng thật, app thật | Đạt |
| 7. Máy ngoài Tailscale không nối được | Test: máy gọi ngoài `100.64.0.0/10` bị từ chối. Cổng chỉ mở ở địa chỉ Tailscale | Đạt ở test |
| 8. Mã ghép một lần, 5 phút; gỡ máy mất quyền ngay | Test `phone::tests`, `phone::http`; Android ghép bằng mã đọc từ hình QR thật của app, gỡ thì app báo và dừng | Đạt |
| 9. Tắt AHWorkflow: báo mất kết nối, khóa nút | Android | Đạt |
| 10. Màn hình khóa không lộ nội dung | Android: "Đơn AB-7 chờ bạn trả lời" | Đạt |
| 11. 1280×800, 1024×768, 375, hai nền, xoay khi đang gõ | Trình duyệt; xoay trên Android | Đạt |
| 12. Duyệt một dòng, dòng rời danh sách, ghi đúng người | Kho thật của `ohta-plugin` chạy với dữ liệu trống trên AI-OFT: xác nhận bằng chứng, xác nhận nhiều dòng. Điền giá trị và chọn một trong hai mới có test lệnh gửi đi. Chưa bấm hoàn tác | Đạt một phần |
| 13. Khổ sai bị từ chối, chữ còn nguyên | Máy chủ giả | Đạt ở giao diện |
| 14. Xác nhận nhiều dòng, bỏ qua đúng dòng | Kho thử: 3 dòng có bằng chứng được ghi, 3 dòng không có ở lại | Đạt |
| 15. Dòng vừa đổi hoặc vừa duyệt thì không ghi đè | Kho thử: dấu cũ bị chặn, duyệt lần hai báo không còn chờ | Đạt |
| 16. Người không có quyền xác nhận | Kho thử: kho chỉ nhận thành **đề nghị**, dòng vẫn chờ; điện thoại hiện đúng câu kho trả lời "xác nhận 0 dòng, đề nghị 1 dòng" | Đạt, khác chữ trong spec |
| 17. Tắt công tắc thì cổng đóng | Test `phone::http` | Đạt |

## Khác với spec

- **Android 11 trở lên.** Bản cũ hơn không ký được bằng vân tay hoặc mã khóa màn hình theo cách này.
- **Nhóm "Vừa xong" và "Đã dừng" gộp thành "Đã nghỉ".** AHWorkflow không phân biệt phiên xong lượt với phiên bị dừng.
- **Hình trong câu hỏi** hiện chung ở đầu thẻ, có chú thích, không nằm trong từng lựa chọn.
- **Thẻ cần gõ khóa API** chỉ làm được trên máy tính.
- **Chuyển câu hỏi cho người phụ trách** cũng hỏi vân tay, vì đó là gửi lên Teams.

## Soát độc lập

Một người soát không biết cách làm đã đọc toàn bộ phần này trước khi gộp: 12 lỗi, không có đường vào thiếu khóa, không có gửi trùng. Cả 12 đã xử lý. Một chỗ để PO biết: nhắn Trợ lý "mở phiên làm đơn X" từ điện thoại thì Trợ lý mở phiên mà không hỏi vân tay. Đó là luật G25 (Trợ lý làm không hỏi) và spec điều 8, 21 cho nhắn tin không cần vân tay.

## Khóa ký APK

Nằm ở `C:\dev\android\ahw-ky.jks` trên AI-OFT, mật khẩu ở `ahw-ky.txt` cạnh đó. Không có trong repo. Mất khóa thì bản APK mới không cài đè lên bản cũ được: phải gỡ rồi ghép lại.
