# G14: Bảng có nhãn màu, thẻ người, màu dòng và nhóm (bước 1)

Trạng thái: **bước 1 đến 4 PO duyệt ngày 17/12/2026; bước 5 (`tasks.md`), 6 (cùng tệp) và 7 (`tests.md`) đã viết; PO khóa bộ test ngày 17/12/2026. Được code A1, B1.**

Nguồn: PO yêu cầu trong chat ngày 17/12/2026. Khi thử tab Đơn của plugin Teams (chế độ xem, issue 35 của repo plugin), PO thấy bảng "xấu quá" và muốn làm theo bảng đơn của ứng dụng OHTA Teams (ảnh PO gửi). Bảng đó có:

- tiêu đề cột chữ nhỏ, in hoa, màu mờ;
- dòng nhóm trải hết bề ngang: mũi tên thu/mở, "Cột: giá trị", số đếm trong một huy hiệu tròn;
- ô lựa chọn là nhãn màu bo tròn; một ô có thể có nhiều nhãn;
- ô người là thẻ có chấm màu và tên;
- nền cả dòng tô màu theo điều kiện (đang check: vàng; đang triển khai: xanh; quá hạn: hồng);
- mỗi dòng một hàng chữ, không xuống dòng.

Spec có hai phần, như G13:

- **Phần A (AHW):** bảng `table` của tab plugin nhận thêm ô giàu (nhãn màu, thẻ người), màu dòng và dòng nhóm. Lõi và giao diện không có chữ nào riêng của Teams.
- **Phần B (plugin Teams):** tab Đơn dùng các khả năng đó, lấy màu từ SharePoint.

Phần B chạm đúng màn bảng mà PR 38 của máy 2 đang sửa. Phần B làm **sau khi PR 38 đã gộp**.

## Hiện trạng (AHW `staging` sau PR 520; plugin `main` 648cb09 và PR 38)

- `table` của G8 có `columns` và `rows`. Mỗi ô là chuỗi chữ trơn. Dòng có thể có `id` để bấm mở (G8). Tối đa 500 dòng.
- G13 (A2) đã có cách vẽ nhãn màu, thẻ người và hàm chọn màu chữ đọc được trên nền màu (`pill_colors`) cho biểu mẫu.
- PR 38 vẽ dòng nhóm là một dòng bảng thường, có chữ "▼ …" ở cột đầu và các cột khác trống. Dòng nhóm không có `id`.
- Plugin đã đọc được màu lựa chọn của cột (G13 B1, `bieu_mau.rs`).
- Màu dòng trên SharePoint (đã đọc trên danh sách thật, chỉ đọc) nằm ở `CustomFormatter` của chế độ xem. Khóa `additionalRowClass` là một biểu thức định dạng của SharePoint, gồm:
  - phép so sánh `<`, `>=`, `==`;
  - `&&`, `||`;
  - `indexOf` trên cột nhiều lựa chọn;
  - `Date()`, `toDateString()`, `@now`;
  - chọn nhánh bằng `:` (ba ngôi).
  Kết quả là lớp màu `sp-css-backgroundColor-Bg<Tên>`.

## Phần A: bảng giàu (AHW)

### Dữ liệu

1. Một ô của `table` có thể là chuỗi (như hiện nay) hoặc một đối tượng:
   - `{"text": "…"}`: chữ.
   - `{"pills": [{"label", "color"}]}`: một hay nhiều nhãn màu.
   - `{"people": [{"name", "color"}]}`: một hay nhiều thẻ người.
   `color` tùy chọn, dạng `#rrggbb`.
2. Một dòng có thể có `color` (`#rrggbb`): màu nền của cả dòng.
3. Một dòng có thể là **dòng nhóm**: `{"group": {"label": "…", "count": N, "level": 1|2}}`. Dòng nhóm không có ô và không có `id`.
4. Các dòng sau một dòng nhóm thuộc nhóm đó, cho tới dòng nhóm kế tiếp cùng cấp hoặc cấp cao hơn.
5. Bảng cũ (ô là chuỗi, không có `color`, không có dòng nhóm) đọc và vẽ y như trước.

### Hiển thị

6. Tiêu đề cột: chữ nhỏ, in hoa, màu mờ, nằm trên một hàng; tên dài cắt bằng "…".
7. Mỗi dòng dữ liệu cao một hàng chữ, không xuống dòng. Chữ dài cắt bằng "…"; di chuột vào ô thì hiện đủ chữ.
8. Nhãn màu và thẻ người vẽ y như trong biểu mẫu G13: cùng màu, cùng cách chọn màu chữ, cùng viền khi nền gần màu nền của theme. Thẻ người có chấm màu bên trái tên.
9. Dòng có `color`: nền cả dòng là màu đó, pha nhạt theo theme để chữ vẫn đọc được ở cả theme sáng lẫn tối. Chữ thường trên dòng màu vẫn đạt tương phản ≥ 4,5.
10. Dòng nhóm trải hết bề ngang bảng, nền khác dòng thường. Dòng nhóm có:
    - mũi tên thu/mở;
    - nhãn nhóm;
    - số đếm trong huy hiệu tròn;
    - nhóm cấp 2 thụt vào so với cấp 1.
11. Bấm dòng nhóm, hoặc Enter/Space khi dòng nhóm đang được chọn, thì thu hoặc mở các dòng của nhóm đó. Lúc đầu mọi nhóm đều mở. Trạng thái thu/mở mất khi màn hình được dựng lại.
12. Bấm dòng dữ liệu có `id` vẫn mở như G8. Dòng nhóm không chạy lệnh nào.
13. Bảng rộng hơn vùng tab thì cuộn ngang trong khung của bảng; trang không cuộn ngang. Cột đầu (thường là mã) giữ cố định khi cuộn ngang.

### Giới hạn

14. Mỗi ô tối đa 20 nhãn hoặc 20 người. Thừa thì ô hiện thêm "+N".
15. Dòng nhóm tính vào giới hạn 500 dòng của G8.
16. JSON sai (ô kiểu lạ, màu sai dạng, dòng nhóm có ô) thì cả màn hình bị từ chối như JSON sai ở G8, kèm thông báo nêu dòng và cột.

## Phần B: tab Đơn của plugin Teams

17. Ô của cột lựa chọn và nhiều lựa chọn là nhãn màu, màu lấy từ định dạng cột của SharePoint (G13 B1).
18. Ô của cột người là thẻ người, màu theo định dạng cột người nếu có.
19. Màu dòng lấy từ `additionalRowClass` trong định dạng của chế độ xem đang chọn. Plugin tính biểu thức cho từng đơn rồi gửi `color` của dòng. Biểu thức dùng thứ không hỗ trợ thì dòng đó không có màu, không lỗi.
20. Nhóm của chế độ xem thành dòng nhóm (điều 3), có số đếm như hiện nay.
21. Chế độ xem tự tạo trong ứng dụng (issue 35) chưa có màu dòng. Đề xuất cách tô màu cho chúng để ở câu hỏi mở 3.

## Ngoài phạm vi

- Ô chọn (checkbox) ở đầu dòng để chọn nhiều đơn.
- Sắp xếp bằng cách bấm tiêu đề cột.
- Ảnh đại diện trong thẻ người.
- Định dạng JSON khác của SharePoint cho cột (biểu tượng, thanh tiến độ); chỉ lấy màu nhãn và màu người.

## Yêu cầu không chức năng

- N1. Mọi màn hình và test cũ (G8, G13, PR 38) không đổi hành vi.
- N2. Bàn phím: Tab tới được dòng nhóm và dòng dữ liệu; Enter mở dòng hoặc thu/mở nhóm. Dòng nhóm báo trạng thái thu/mở cho trình đọc màn hình (`aria-expanded`).
- N3. Hai theme và cửa sổ 375 px: chữ đọc được trên mọi màu dòng và màu nhãn; không cuộn ngang trang.
- N4. 500 dòng có ô giàu vẽ xong không chậm hơn bảng chữ trơn quá 0,5 giây.

## Đã chốt ở bước 2 (PO đồng ý cả 4 đề xuất, 17/12/2026)

1. **Cột đầu cố định khi cuộn ngang (điều 13):** cần không? Đề xuất: **có**. Bảng đơn rộng 14 cột; mất cột mã thì không biết đang xem đơn nào.
2. **Lúc đầu nhóm mở hay thu (điều 11)?** Đề xuất: **mở hết**, như OHTA Teams trong ảnh.
3. **Chế độ xem tự tạo trong ứng dụng có màu dòng không (điều 21)?** Đề xuất: **dùng màu dòng của chế độ xem mặc định của danh sách**, nếu chế độ xem đó có định dạng. Đề xuất này không thêm ô cài màu.
4. **Thứ tự làm:** phần A ở máy này ngay bây giờ; phần B sau khi PR 38 gộp, cũng ở máy này. Đề xuất: **đồng ý**.
