# G18f: nhóm công ty, các chi nhánh của một hãng dùng chung quy chuẩn

Ngày: 23/12/2026. Người viết: AI. Tên công ty trong ví dụ là tên bịa.
Trạng thái: **PO đã duyệt (23/12/2026), gồm đề xuất F1–F9.**
Nền: [G18c](../G18c-kho-tri-thuc/spec.md) và [G18e](../G18e-cong-ty-hai-ten/spec.md), cả hai đang dùng.

PO yêu cầu (23/12/2026): một hãng có nhiều văn phòng, mỗi văn phòng là một mục riêng trong kho. Cần liên kết các mục này để chúng dùng chung quy chuẩn.

## 1. PO đã chọn

| Câu hỏi | Trả lời |
|---|---|
| Chi nhánh có phải là cấp 2 không | Không. Cấp 2 chỉ dùng cho công ty đặt qua công ty khác |
| Các chi nhánh | Vẫn là các công ty riêng, có liên kết với nhau |
| Quy chuẩn ghi ở một chi nhánh | Cả nhóm cùng có; chọn được "chỉ chi nhánh này" |
| Công ty đặt qua nhiều chi nhánh | Là một công ty trong nhóm; quy chuẩn của nó có hiệu lực qua chi nhánh nào cũng được |
| Tìm đơn cũ | Tìm một chi nhánh thì ra đơn của cả nhóm, có ghi rõ chi nhánh |
| Đơn mới thiếu tên chi nhánh | Vào nhóm, có quy chuẩn chung ngay, và chờ người chọn chi nhánh |
| Chi nhánh mới | Tự vào nhóm; người gỡ ra được |

## 2. Yêu cầu

### Điều 1. Nhóm công ty

1. Nhóm có tên tiếng Nhật, phiên âm và phần tên chung để nhận ra chi nhánh. Ví dụ 港鋼材, MINATO, 港鋼材.
2. Thành viên là công ty cấp 1. Một công ty thuộc nhiều nhất một nhóm.
3. Nhóm không phải là công ty và không có giá riêng.
4. Người tạo, đổi tên, bỏ nhóm, thêm và gỡ thành viên. Không việc nào làm mất công ty, đơn hay quy chuẩn riêng. Nhóm còn quy chuẩn chung thì không bỏ được.
5. Kho không tự tạo nhóm.

### Điều 2. Quy chuẩn chung và riêng

1. Ô "Áp dụng cho" chọn sẵn "Cả nhóm"; người đổi được sang "Chỉ chi nhánh này".
2. Thứ tự ưu tiên: 注意 của đơn, công ty cấp 2, chi nhánh, nhóm, quy chuẩn chung của OHTA.
3. Ở đâu cũng ghi rõ quy chuẩn là của nhóm hay của chi nhánh nào.
4. Quy chuẩn có từ trước khi vào nhóm giữ là riêng. (F1)

### Điều 3. Công ty đặt qua nhóm

Trong một nhóm, công ty cấp 2 cùng tên là một công ty. Ngoài nhóm thì giữ luật cũ.

### Điều 4. Đơn vào chi nhánh nào

1. So tên sau khi bỏ 株式会社, ㈱, khoảng trắng và đuôi 営業所, 支店, 支社.
2. Bỏ ghi chú đã biết (支給材, 国産材指定) rồi xét lại. Tên gốc trên đơn giữ nguyên. (F2)
3. Chi nhánh chưa có: phần sau cách ra bằng khoảng trắng, hoặc kết thúc bằng 営業所, 支店, 支社, 工場, 本社 thì tạo chi nhánh. Viết liền, ví dụ 「港鋼材工業」, thì hỏi người. (F3)
4. Tên chỉ có tên nhóm: vào thành viên mang đúng tên đó nếu có, nếu không thì chờ người chọn chi nhánh.
5. Chi nhánh người chọn cho một đơn còn nguyên khi nạp lại đơn. (F4)
6. Công ty mới từ database giá theo cùng luật.

### Điều 5. Tra cứu

`tra-thong-so` lọc theo một chi nhánh hoặc tên nhóm thì ra đơn của cả nhóm. Có lựa chọn "chỉ chi nhánh này".

### Điều 6. Màn hình Công ty khách

```
⌄  港鋼材  (3)                Nhóm
   MINATO
   │  港鋼材 東浜             Chi nhánh
   │  港鋼材 西浜             Chi nhánh
   │  空機械                  Đặt qua nhóm

Cần xác nhận
   Đơn 900100 ghi 「MINATO」. Chi nhánh nào?   [chọn chi nhánh]  [Để sau]
```

1. Dùng lại dạng cây, mũi tên và cách nhớ nhánh của G18e.
2. Mở nhóm: thấy thành viên, quy chuẩn chung, nút thêm và gỡ chi nhánh. Mở chi nhánh: thấy quy chuẩn chung trước, rồi quy chuẩn riêng.
3. Đúng ở nền sáng, nền tối và 375px.

## 3. Kiểm nhận ở app

| Mã | Đạt khi |
|---|---|
| KT-F1 | Ô "Áp dụng cho" gửi đúng phạm vi: cả nhóm, hoặc một chi nhánh |
| KT-F6 | Đơn chưa rõ chi nhánh và công ty tên viết liền hiện ở "Cần xác nhận" |
| KT-F8 | Ô "Chỉ chi nhánh này" ở phần tra đơn thu hẹp kết quả |
| KT-F13 | App thật đúng ở nền sáng, nền tối và 375px, có ảnh chụp |

Các mã còn lại (KT-F2 đến F5, F7, F9 đến F12) kiểm ở repo kho.

## 4. Ngoài phạm vi

Đổi tên khách trên Teams; ghi vào database giá; tự gợi ý nhóm; tính giá theo nhóm.
