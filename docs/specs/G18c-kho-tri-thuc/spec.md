# G18c: màn hình Kho tri thức (phần app)

PO duyệt ngày 22/12/2026, gồm mẫu `mau.html`. Dữ liệu và luật nằm ở plugin (`ahw-ohta-ontology`); app chỉ đọc và vẽ.

## App phải làm gì

1. Tab của plugin có lệnh kết thúc bằng `tab kho-tri-thuc` hiện sáu phần: Chờ xác nhận, Vật liệu, Công ty khách, Quan hệ đơn, Tra tấm, Lịch sử.
2. Ba cảnh riêng: đang tải, kho trống, không tới được máy chủ (có Thử lại, không hiện dữ liệu cũ).
3. Mỗi thay đổi có nút Hoàn tác trong 8 giây. Kho từ chối thì ô bên giữ nguyên chữ đã gõ và ghi lý do.
4. Công ty có hai cấp. Mở khách cấp 2 thấy quy chuẩn của nó trước, rồi tới quy chuẩn của cấp 1.
5. Tab Chờ xác nhận hiện tối đa ba tên gần giống kèm lý do. Không chọn sẵn; bấm "Chọn" chỉ điền vào ô.
6. Dùng được ở hai theme và khi vùng hiển thị hẹp: dưới 860px ô bên phủ lên danh sách, cột phụ ẩn đi.

## Dữ liệu trao đổi

- Vào (stdin): `{}` để mở; `{"lenh": {"cong_cu", "args"}, "tra": {...}}` để sửa hoặc tra.
- Ra: `{"view": "kho_tri_thuc", "ban", "tu_la", "vat_lieu", "cong_ty", "quan_he", "lich_su", "tam", "cat_bot", "loi", "xong"}`.
- `loi` là lời từ chối của kho, đi kèm dữ liệu. `xong` có số bản để hoàn tác.
