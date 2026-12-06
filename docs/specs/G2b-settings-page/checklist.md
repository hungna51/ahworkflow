# Checklist G2b (bước 4, QA soát spec)

Trạng thái: **chờ QA duyệt**. Spec: `spec.md`.

- [ ] Mỗi câu chuyện người dùng có ít nhất một tiêu chí đo được. Câu 1: nút nhìn thấy và có tên truy cập. Câu 2: không chặn app, có đường quay lại. Câu 3: đổi theme có hiệu lực ngay. Câu 4: Ctrl + `,` vẫn mở.
- [ ] Spec nói rõ khi bấm Cài đặt lần hai (đang ở trang Cài đặt) thì làm gì. **Thiếu:** cần ghi "không đổi gì".
- [ ] Spec nói rõ phím Esc có quay lại không. **Thiếu:** cần PO chốt (đề xuất: Esc quay lại Workflow).
- [ ] Spec nói rõ khi đang kéo khối hoặc có hộp thoại mở thì Ctrl + `,` làm gì. **Thiếu:** đề xuất không đổi trang.
- [ ] Trạng thái canvas (tab đang mở, vùng nhìn, khối đang chọn) còn nguyên khi quay lại. **Thiếu trong spec**, đề xuất thêm.
- [ ] Hai theme và cửa sổ hẹp (1000 x 640 tối thiểu; bước 9 còn thử 375px) đều có tiêu chí.
- [ ] Danh sách test khóa bị đổi đã nêu và chờ duyệt (V16-03 và test của cửa sổ riêng). Plan đã nêu.
- [ ] Mọi chuỗi mới có trong `strings.rs` bằng tiếng Việt (nút Cài đặt, Quay lại).

Kết luận tạm: **3 chỗ thiếu** (Esc, thao tác dở, giữ trạng thái canvas) cần quay lại bước 2 để PO chốt trước khi sang bước 5.
