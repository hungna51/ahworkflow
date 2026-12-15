# G6c: Menu chuột phải trong khung Files

Trạng thái: PO duyệt spec và Q1 đến Q4 (2026-12-16); đã làm xong.

## Vấn đề

Trong khung Files, người dùng thấy file nhưng không nhảy được tới chỗ file đó trong Windows, và không lấy được đường dẫn để dán sang chỗ khác.

## Tính năng phải làm gì

1. Bấm chuột phải vào một dòng trong cây (file hoặc thư mục) thì hiện một menu nhỏ ngay tại con trỏ.
2. Menu có hai mục:
   - **Hiện trong thư mục**: mở File Explorer của Windows, tô sẵn đúng file hoặc thư mục đó.
   - **Chép đường dẫn**: chép đường dẫn đầy đủ vào clipboard. Với file là đường dẫn file, với thư mục là đường dẫn thư mục.
3. Menu đóng khi: chọn một mục, bấm ra ngoài, nhấn Esc, hoặc cuộn cây.
4. Dùng được bằng bàn phím: khi một dòng đang được chọn, phím Menu hoặc Shift+F10 mở menu; mũi tên lên/xuống đổi mục, Enter chọn, Esc đóng và trả tiêu điểm về dòng đó.
5. Chép xong thì hiện một dòng báo ngắn "Đã chép đường dẫn" (vùng `role="status"`), tự mất.
6. Mở Explorer lỗi, hoặc file đã bị xóa: hiện dòng báo lỗi trong khung, app không sập.
7. Khung vẫn chỉ đọc: menu không có mục sửa, đổi tên hay xóa.

## Để mở cho plugin

8. Menu vẽ từ **một danh sách mục**, không viết cứng trong giao diện. Mỗi mục có: mã, chữ hiển thị, biểu tượng, áp dụng cho file / thư mục / cả hai, và hành động.
9. Hai mục ở điều 2 là hai mục đầu tiên của danh sách đó, do app cấp.
10. **Vòng này chưa cho plugin thêm mục.** Việc plugin khai mục trong `plugin.toml` và chạy hành động của plugin là một spec riêng sau. Vòng này chỉ bảo đảm: thêm một mục mới là thêm một phần tử vào danh sách, không phải sửa giao diện menu.

## Ngoài phạm vi

- Mục do plugin thêm (xem điều 10).
- Menu chuột phải trên tab file, trên phần xem trước, trên vùng trống của cây.
- Đổi tên, xóa, tạo file, kéo thả.
- macOS và Linux (app hiện chỉ chạy Windows).

## Đề xuất cần PO chốt

- **Q1. Chữ trên menu tiếng Việt ("Hiện trong thư mục", "Chép đường dẫn") thay vì tiếng Anh như ảnh mẫu?** Đề xuất: tiếng Việt, vì cả app đang tiếng Việt.
- **Q2. "Chép đường dẫn" trên file thì chép đường dẫn của chính file (không phải thư mục chứa nó)?** Đề xuất: đúng vậy, và chữ mục giữ là "Chép đường dẫn" cho cả file lẫn thư mục.
- **Q3. Chưa làm phần plugin thêm mục ở vòng này, chỉ dựng danh sách mở?** Đề xuất: đúng vậy. Lý do: cho plugin chạy lệnh trên file bất kỳ là việc cần bàn riêng về an toàn.
- **Q4. Làm sau khi PR #414 gộp, thành một PR riêng?** Đề xuất: đúng vậy, vì cả hai cùng sửa `files_dock.rs`.
