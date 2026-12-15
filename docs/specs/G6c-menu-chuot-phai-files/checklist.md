# G6c: Checklist soát spec

Trạng thái: chờ QA duyệt (bước 4).

- [x] Làm gì nói rõ: chuột phải trên dòng cây hiện menu hai mục (điều 1, 2).
- [x] Mỗi mục nói rõ kết quả: mở Explorer tô sẵn mục đó; chép đường dẫn đầy đủ của chính mục đó (điều 2, Q2).
- [x] Cách đóng menu đủ: chọn mục, bấm ngoài, Esc, cuộn (điều 3).
- [x] Bàn phím: mở, đổi mục, chọn, đóng, trả tiêu điểm (điều 4).
- [x] Phản hồi: dòng báo sau khi chép (điều 5); lỗi không làm sập app (điều 6).
- [x] Giữ chỉ đọc (điều 7).
- [x] Phần mở cho plugin kiểm được bằng test: thêm một phần tử vào danh sách thì menu có thêm mục, không sửa giao diện (điều 8 đến 10).
- [x] Ngoài phạm vi ghi rõ.
- [x] Chữ: tiếng Việt (Q1).
- [x] Không lệch DESIGN.md: dùng màu và bo góc của menu sẵn có.

Còn thiếu: không.

## Test dự kiến (khóa ở bước 7)

- C1: `for_entry(false)` và `for_entry(true)` đều trả hai mục, đúng thứ tự.
- C2: thêm một mục `Target::Dir` vào danh sách: có ở thư mục, không có ở file.
- C3: `show_in_folder` gọi `reveal` với đường dẫn đầy đủ của mục.
- C4: `copy_path` gọi `copy` với đường dẫn đầy đủ; file thì là đường dẫn file.
- C5: file đã mất: trả lỗi, không gọi `reveal`.
- C6: `rel` thoát gốc (`..`): bị chặn, không gọi gì.
- C7: `menu = None`: HTML không có `role="menu"`.
- C8: `menu = Some`: có `role="menu"`, hai `role="menuitem"` có tên, đặt đúng tọa độ.
- C9: sau khi chép: có `files-notice` chứa "Đã chép đường dẫn".
- C10: mọi test đã khóa trước G6c qua mà không sửa.
