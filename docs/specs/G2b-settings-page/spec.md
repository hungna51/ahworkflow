# Spec G2b: Cài đặt thành trang trong app

Trạng thái: **NHÁP, chờ PO duyệt (bước 1 và 2)**. Thẻ: #156. Nguồn: bước 9 của G2 (bấm thử app thật).

## Mục tiêu
Người dùng mở được Cài đặt bằng một nút nhìn thấy trong app, và Cài đặt là một trang trong cửa sổ chính như giao diện mẫu (`docs/prototype/ohta_teams_rust_preview.html`, mục `view-settings`), không phải cửa sổ riêng che app.

## Hiện trạng
- Chỉ mở được bằng Ctrl + `,`, không có nút.
- Hiện thành cửa sổ riêng 760 x 520, đè lên và chặn cửa sổ chính; cửa sổ này chỉ có nút X.

## Câu chuyện người dùng
1. Là người mới, tôi thấy nút **Cài đặt** ở khung chính và bấm vào là mở được, không cần biết phím tắt.
2. Cài đặt hiện ngay trong cửa sổ chính; tôi vẫn bấm được thanh bên và các tab khác, và có nút quay lại Workflow.
3. Tôi đổi Sáng/Tối, màu nhấn, lưới canvas thì app đổi ngay.
4. Phím Ctrl + `,` vẫn mở trang Cài đặt cho người quen phím tắt.

## Ngoài phạm vi
- Thêm mục cài đặt mới (thuộc G5: Files, Plugin, Trợ lý nổi).
- Các màn Đơn hàng, Plugin, Thử nhanh, Mẫu vẽ.

## Câu hỏi cần PO trả lời (bước 2)
- **Q1.** Cài đặt mở thành *trang thay thế vùng làm việc* (như mẫu), hay *tab cạnh tab workflow*? Đề xuất: trang thay thế, có nút "Quay lại".
- **Q2.** Bỏ hẳn cửa sổ Cài đặt riêng, hay giữ làm lựa chọn? Đề xuất: bỏ.
- **Q3.** Nút Cài đặt đặt ở đâu? Đề xuất: cuối thanh bên trái, dưới danh sách workflow.

## Tiêu chí nghiệm thu (nháp)
- Có nút Cài đặt trong khung chính, có tên truy cập; Ctrl + `,` vẫn dùng được.
- Cài đặt hiện trong cửa sổ chính, không chặn app, có đường quay lại.
- Đổi theme có hiệu lực ngay; đúng ở hai theme và 375px.
- Test khóa của V16 trở đi không bị sửa; test cũ về cửa sổ Cài đặt riêng cần PO duyệt trước khi đổi.
