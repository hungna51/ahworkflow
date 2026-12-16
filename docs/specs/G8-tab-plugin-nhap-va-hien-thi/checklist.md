# Checklist G8 (bước 4)

Soát `spec.md` và `plan.md` đủ và rõ chưa. Soát bởi AI ngày 2026-12-16; PO duyệt cùng ngày. Mục ghi "thiếu, đã chốt" là chỗ soát ra và đã sửa: spec thêm mục H (điều 29 đến 43), plan thêm T16, T17.

- [x] Làm gì nói rõ được: lệnh tab nhận cài đặt; nút có ô nhập năm kiểu; bấm dòng của bảng; hai kiểu hiển thị mới `thread` và `sections`; thời hạn riêng của nút; lỗi của nút giữ màn hình.
- [x] Bảy câu hỏi của spec đều đã chốt (PO, 16/12/2026) và có chỗ ở plan.
- [x] Hai chỗ plan lệch spec đã được PO duyệt và spec đã sửa theo: plugin mẫu mới `tab-mau` (điều 28); giới hạn 30 MB ảnh mỗi màn hình (điều 16).
- [x] Không có phần giả: không tự làm mới, không ô mật khẩu, không định dạng trong tin, không cài đặt "mở bằng"; đều ghi ở "Ngoài phạm vi".
- [x] Mỗi điều đo được: stdin lệnh nhận được (plugin giả in lại), biến môi trường nó thấy, HTML dựng ra, trạng thái của `Panel`, lý do từ chối màn hình.
- [x] Dữ liệu người dùng không vào dòng lệnh: chỉ qua stdin (N4, T5).
- [x] Bí mật không lộ: che trên chữ thô trước khi đọc JSON (điều 2, T4), kể cả khi việc che làm JSON hỏng (điều 43).
- [x] Phần cũ không đổi: ba kiểu cũ và nút không có ô chạy như trước (điều 24); các kiểu mà test đã khóa dựng trực tiếp không thêm trường (plan, mục "Ràng buộc").
- [x] **Thiếu, đã chốt:** khai báo ô nhập sai (tên trùng, tên rỗng, quá nhiều ô) chưa có luật. Thêm điều 29.
- [x] **Thiếu, đã chốt:** ô `choice` không có lựa chọn, không có `default`, hoặc `default` lạ. Thêm điều 30. Trường hợp không có lựa chọn là thật: danh sách thành viên có thể rỗng khi tài khoản thiếu quyền.
- [x] **Thiếu, đã chốt:** dạng của `default` và của chữ gõ trong ô `date`; ô `file` chưa có cách bỏ chọn. Thêm điều 31, 32.
- [x] **Thiếu, đã chốt:** độ dài chữ nhập không có trần. Thêm điều 33.
- [x] **Thiếu, đã chốt:** Enter trong ô nhập làm gì; hai nút cùng có ô thì ô nào của nút nào. Thêm điều 34, 35.
- [x] **Thiếu, đã chốt:** thời hạn của lệnh bấm dòng; lệnh bấm dòng trỏ ra ngoài thư mục plugin. Thêm điều 36, 37.
- [x] **Thiếu, đã chốt:** tin thiếu trường; tổng chữ của `thread`; ảnh mất sau khi đọc JSON; tệp kèm có đường dẫn tương đối hoặc đã mất. Thêm điều 38, 39, 40.
- [x] **Thiếu, đã chốt:** một phần của `sections` bị cắt thì báo thế nào (điều 41); rời tab lúc lệnh đang chạy (điều 42).
- [x] **Mâu thuẫn, đã sửa:** plan cũ định không che bí mật ngắn hơn 4 ký tự trong stdout để khỏi hỏng JSON, trái điều 2. Giờ luôn che; JSON hỏng thì màn hình bị từ chối (điều 43).
- [ ] **Chưa rõ, để lại cho bước 7:** câu chữ chính xác của các nhãn mới ("Chưa chọn", "Chưa có lựa chọn", lỗi tại ô, nút bỏ chọn tệp). Spec nêu nội dung phải có; test giao diện sẽ khóa câu chữ.
- [ ] **Chưa rõ, để lại cho PR 3:** bấm nút tab có vào nhật ký thao tác của ứng dụng không. Hôm nay phải xem `Loaded` có ghi không; G8 giữ đúng như hôm nay, không thêm không bớt.
- [ ] **Chưa kiểm được trước khi làm:** ba điều ở mục 7 của plan (ô ngày của WebView2, khung Files đang đóng, kho khóa đọc từ giao diện).

## Lệch giữa spec và plan sau khi soát

Không còn. Mọi điều từ 1 đến 43 đều đã gán vào một PR ở mục 3 của plan (điều 27, 28 thuộc PR 5).
