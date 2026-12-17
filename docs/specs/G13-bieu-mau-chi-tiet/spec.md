# G13: Kiểu hiển thị biểu mẫu cho tab plugin (bước 1)

Trạng thái: **bước 1, 2, 4 PO duyệt; plan đã trả lời; bộ test khóa ngày 17/12/2026; đang làm bước 8 (Implement).**

Nguồn: PO yêu cầu trong chat ngày 17/12/2026, khi chạy thử plugin Teams trên dữ liệu thật: bấm vào một đơn thì chi tiết đơn phải hiện **y như ô xem một mục của Microsoft Lists trong Teams**. Ô đó có:

- đầu biểu mẫu tô màu (biểu tượng, nhãn nhỏ, số đơn chữ lớn);
- các mục có tiêu đề;
- lưới 3 cột, mỗi ô có biểu tượng, nhãn và giá trị;
- lựa chọn hiện thành nhãn màu, người hiện thành thẻ tên;
- ô trống hiện chữ mờ "Nhập …";
- danh sách tệp đính kèm;
- nút "Sửa tất cả", và bấm vào một ô để sửa riêng ô đó.

Spec này có hai phần:

- **Phần A (AHW):** một kiểu hiển thị chung `form` cho tab plugin. Lõi và giao diện không có chữ nào riêng của Teams hay đơn hàng, đúng nguyên tắc của G8.
- **Phần B (plugin Teams, repo `hungna51/ahw-plugin-teams`):** màn chi tiết đơn dùng kiểu `form`, dựng theo cách danh sách được trình bày trên SharePoint.

Phần B sẽ được chép sang `specs/plugin-teams.md` của repo plugin (mục GD10 trở đi) sau khi PO duyệt.

Trong tài liệu này, "tab" là trang của một plugin (G5b, G8). "Màn hình" là JSON mà lệnh của tab trả về (G8).

## Hiện trạng (đọc từ code, `staging` cf13b80 và plugin `main` 19c7b11)

- Tab plugin có 5 kiểu hiển thị: `table`, `list`, `text`, `thread`, `sections`. Không có kiểu nào trình bày được một mục theo từng ô có nhãn (`ahw-core/src/plugin_tab.rs`).
- Mỗi nút có ô nhập (`inputs`, G8): `text`, `multiline`, `number`, `date`, `choice`, `file`. Ô nhập chỉ hiện trong hộp của nút, không nằm trên màn hình.
- Màn chi tiết đơn của plugin Teams (`crates/teams-plugin/src/tab_chi_tiet.rs`) là `sections` gồm:
  - một khung chữ "Thông tin & Sửa đơn";
  - một bảng "Cột của đơn" (tên cột, giá trị);
  - một bảng tệp đính kèm;
  - một chuỗi tin.
  Sửa đơn bằng nút "Sửa đơn" có ô nhập.
- Giới hạn màn hình (G8): 12 khung, 1 MB chữ, 500 dòng mỗi bảng.

## Phần A: kiểu hiển thị `form` (AHW)

### A1. Dữ liệu

1. Một màn hình, hoặc một khung trong `sections`, có thể có `"view": "form"`. Kiểu `form` gồm:
   - `header` (tùy chọn): `title` (chữ lớn), `subtitle` (chữ nhỏ phía trên), `color` (màu nền).
   - `groups`: danh sách mục. Mỗi mục có `title` (tùy chọn) và `fields`.
   - `save` (tùy chọn): `{command, label}`. Đây là lệnh chạy khi người dùng lưu thay đổi.
2. Mỗi ô (`field`) có:
   - `name`: khóa, gửi đi khi lưu.
   - `label`: nhãn hiện trên ô.
   - `kind`: một trong `text`, `multiline`, `number`, `date`, `choice`, `multichoice`, `person`, `link`, `files`.
   - `value`: giá trị hiện tại; kiểu dữ liệu theo `kind`.
   - `choices` (cho `choice`, `multichoice`, `person`): danh sách `{value, label, color}`. `color` tùy chọn.
   - `editable`: sửa được hay không. Mặc định là không.
   - `placeholder`: chữ mờ khi ô trống. Mặc định là "Nhập giá trị".
   - `icon` (tùy chọn): một trong bộ biểu tượng có sẵn của AHW, chọn theo `kind` nếu không khai. Plugin không gửi ảnh biểu tượng.

### A2. Hiển thị

3. Đầu biểu mẫu là một dải màu `color` chứa `subtitle` (chữ nhỏ) và `title` (chữ lớn). Không khai `color` thì dải dùng màu nhấn của theme.
4. Mỗi mục có tiêu đề, rồi các ô xếp thành lưới:
   - 3 cột khi vùng tab rộng từ 900 px trở lên;
   - 2 cột khi rộng từ 600 đến dưới 900 px;
   - 1 cột khi hẹp hơn, kể cả cửa sổ 375 px.
5. `multiline` và `files` chiếm hết bề ngang của một hàng.
6. Mỗi ô hiện biểu tượng, nhãn ở trên và giá trị ở dưới:
   - `text`, `number`, `date`, `multiline`: chữ. `multiline` giữ xuống dòng. `date` hiện theo định dạng ngày đã cài trong ứng dụng.
   - `choice`, `multichoice`: mỗi giá trị là một nhãn bo tròn, nền là `color` của lựa chọn đó.
   - `person`: mỗi người là một thẻ có chữ cái đầu tên và tên.
   - `link`: chữ bấm được. Bấm thì mở trình duyệt mặc định; chỉ nhận `https://`.
   - `files`: danh sách tên tệp. Bấm một tệp thì chạy lệnh `open` của ô (xem điều 12).
   - Ô trống hiện `placeholder` bằng chữ mờ.
7. Chữ trên nhãn màu luôn đọc được ở cả hai theme. Ứng dụng chọn chữ sáng hay tối theo độ sáng của nền. Màu nền quá giống nền của theme thì nhãn có thêm viền.
8. Một nhãn hoặc một thẻ dài quá bề ngang ô thì cắt bằng dấu "…". Di chuột vào thì hiện đủ chữ.

### A3. Sửa

9. Ô có `editable` mới sửa được. Bấm vào ô đó thì ô thành ô nhập đúng `kind`:
   - `text`, `number`, `date`, `multiline`: như ô nhập của G8.
   - `choice`: danh sách chọn một. `multichoice`: chọn nhiều.
   - `person`: chọn trong `choices`, gõ để lọc.
   - `link`, `files`: không sửa được trong biểu mẫu.
10. Nút **Sửa tất cả** ở đầu biểu mẫu biến mọi ô sửa được thành ô nhập cùng lúc. Biểu mẫu không có ô nào sửa được thì không có nút này.
11. Khi có ô đang sửa, biểu mẫu hiện hai nút **Lưu** và **Hủy**:
    - **Lưu** chạy lệnh `save.command`. stdin nhận `{"inputs": {...}}`, chỉ gồm các ô đã đổi giá trị. Giá trị nhiều lựa chọn gửi thành danh sách.
    - Trong lúc lệnh chạy, biểu mẫu vẫn hiện và các nút bị khóa, như nút của G8 (G8 điều 10).
    - Lệnh xong thì màn hình nó trả về thay biểu mẫu.
    - Lệnh lỗi thì biểu mẫu giữ nguyên các giá trị đang sửa và hiện lỗi tại chỗ (G8 điều 11). Không mất chữ người dùng đã gõ.
    - **Hủy** bỏ mọi thay đổi chưa lưu.
    - Phím Esc là Hủy. Ctrl+Enter là Lưu.
12. Ô `files` có thể khai `open: {command}`. Bấm một tệp thì chạy lệnh đó, stdin là `{"file": <value của tệp>}`. Kết quả xử lý như kết quả của nút, gồm cả mở tệp trong khung Files (G8 điều 40).
13. Rời tab khi có ô đang sửa chưa lưu thì mất các thay đổi đó, như ô nhập của nút ở G8. Ứng dụng không hỏi lại.

### A4. Giới hạn và lỗi

14. Mỗi biểu mẫu tối đa 200 ô và 20 mục; mỗi ô tối đa 200 lựa chọn. Quá giới hạn thì phần thừa bị bỏ, và biểu mẫu hiện dòng "Đã ẩn bớt …" như khi bảng bị cắt ở G8.
15. JSON `form` sai (thiếu `name`, `kind` lạ, `value` sai kiểu) thì cả màn hình bị từ chối như JSON sai ở G8, kèm thông báo nêu ô sai.
16. Giá trị bí mật của plugin vẫn được che thành `***` trong mọi chữ của biểu mẫu (G8 điều 2).

## Phần B: chi tiết đơn của plugin Teams

17. Bấm một đơn ở tab Đơn thì màn chi tiết có khung đầu tiên là biểu mẫu `form` của đơn. Các khung tin nhắn và tệp như hiện nay vẫn ở bên dưới.
18. Biểu mẫu được dựng theo cách danh sách đó đang trình bày trên SharePoint:
    - **Đầu biểu mẫu, các mục, thứ tự ô:** lấy từ định dạng biểu mẫu của danh sách. Đây là JSON `ClientFormCustomFormatter` của loại nội dung, gồm đầu, thân với các mục và chân.
    - Danh sách không có định dạng biểu mẫu: không có đầu; một mục duy nhất gồm mọi cột hiện trong biểu mẫu mặc định, theo thứ tự cột của loại nội dung.
    - Ô bị ẩn trong biểu mẫu SharePoint thì không hiện.
19. **Màu của lựa chọn:** lấy từ định dạng cột của SharePoint (JSON `CustomFormatter` của cột). Các lớp màu `sp-css-backgroundColor-*` được đổi thành mã màu theo một bảng cố định trong plugin. Cột không có định dạng màu thì nhãn dùng màu trung tính.
20. **Kiểu ô** theo kiểu cột:
    - chữ một dòng → `text`; chữ nhiều dòng → `multiline`;
    - số → `number`; ngày → `date`;
    - lựa chọn → `choice` hoặc `multichoice`;
    - người → `person`; liên kết → `link`.
    - Tệp đính kèm là một ô `files` ở cuối biểu mẫu.
21. **Sửa được** khi tài khoản đang chọn có quyền sửa mục và cột không phải chỉ đọc. Lựa chọn của ô người lấy từ thành viên của nhóm, như nút "Tag người" hiện nay.
22. **Lưu** ghi các cột đã đổi vào đơn bằng đúng đường ghi hiện có của "Sửa đơn" (ghi nhãn tài khoản, như mọi hành động ghi). Lưu xong thì màn chi tiết được dựng lại từ dữ liệu mới.
23. Bấm một tệp đính kèm thì tải tệp về "Thư mục tải tệp" rồi mở trong khung Files. Tệp đã tải rồi thì không tải lại.
24. Khung chữ "Thông tin & Sửa đơn" và bảng "Cột của đơn" bị bỏ, vì biểu mẫu thay cả hai. Nút "Sửa đơn" được **giữ** ở cuối màn chi tiết làm cách sửa dự phòng (PO chọn (a) ở bước 7, 17/12/2026: test khóa `i_gd_02`, `i_gd_02b`, `i_gd_02c` dùng nút này).

## Thêm ở bước 4 (PO đồng ý 8 đề xuất của checklist, 17/12/2026)

25. **Kiểu `datetime`** (phần A, thêm vào danh sách `kind` ở điều 2):
    - giá trị dạng `YYYY-MM-DDTHH:MM`, giờ địa phương;
    - hiện ngày và giờ theo định dạng đã cài trong ứng dụng;
    - sửa bằng ô ngày cộng ô giờ.
    Phần B: cột SharePoint "ngày và giờ" là `datetime`, cột "chỉ ngày" là `date`.
26. **Làm trống một ô.** Ô sửa được có thể để trống, hoặc bỏ chọn hết. Lưu gửi `null` cho ô đó. Phần B ghi giá trị trống vào SharePoint.
27. **Ô bắt buộc** (phần A): ô có `required: true` thì:
    - nhãn có dấu `*`;
    - Lưu bị chặn khi ô đó trống, kèm lời báo ngay tại ô.
    Phần B: điền `required` theo cột bắt buộc của SharePoint.
28. **Chữ nhiều dòng dạng định dạng** (phần B): cột ghi chú có định dạng (HTML) được đổi thành chữ thường trước khi gửi cho AHW: bỏ thẻ, giữ xuống dòng. Ô đó không sửa được trong biểu mẫu.
29. **Hai người cùng sửa** (phần B): lưu chỉ ghi các ô đã đổi. Ô không đổi giữ giá trị mới của người khác. Không khóa, không báo xung đột. Lưu xong, màn chi tiết đọc lại từ SharePoint.
30. **Liên kết "Sao chép liên kết"** là liên kết tới đơn trên Lists: trang xem mục `DispForm.aspx?ID=` của danh sách. Thay cho chữ "tới đơn trên Teams" ở câu 3 của mục "Đã chốt ở bước 2".
31. **Biểu mẫu không có `save`** (phần A): mọi ô coi như không sửa được, không có nút "Sửa tất cả", không báo lỗi.
32. **Đầu biểu mẫu thiếu dữ liệu** (phần B): trong biểu thức đầu biểu mẫu, phần cột trống thành chuỗi rỗng. Cả `title` trống thì dùng giá trị cột Title; Title cũng trống thì dùng mã mục.

## Ngoài phạm vi

- Ảnh đại diện của người (thẻ người chỉ có chữ cái đầu).
- Công thức ẩn hiện ô theo điều kiện của SharePoint.
- Kiểm tra giá trị theo luật của danh sách trước khi gửi. SharePoint từ chối thì hiện lỗi SharePoint trả về.
- Định dạng JSON tùy ý khác của SharePoint (biểu tượng riêng, nút, biểu đồ). Chỉ đọc đầu, mục, thứ tự ô và màu lựa chọn.
- Chân biểu mẫu (dải cảnh báo) và ảnh ở đầu biểu mẫu: PO bỏ ngày 17/12/2026 (Q-plan-1, Q-plan-2).
- Thêm mục mới bằng biểu mẫu.
- Bình luận của mục trên Lists.

## Yêu cầu không chức năng

- N1. Mọi kiểu hiển thị và màn hình cũ chạy y như trước. Plugin không dùng `form` thì không thấy gì khác.
- N2. Biểu mẫu dùng được bằng bàn phím:
  - Tab đi qua các ô sửa được và các nút;
  - Enter hoặc Space mở ô để sửa;
  - Esc là Hủy, Ctrl+Enter là Lưu.
  Mỗi ô có tên truy cập là nhãn của nó.
- N3. Hiển thị đúng ở theme sáng, theme tối và cửa sổ 375 px. Không có cuộn ngang.
- N4. Mở chi tiết một đơn có 30 cột và 20 tệp không chậm hơn màn chi tiết hiện nay quá 1 giây. Định dạng biểu mẫu và định dạng cột được nhớ theo danh sách tối đa 10 phút. Sửa gì trong ứng dụng thì làm mới ngay (Q-plan-3): lưu biểu mẫu hay bất kỳ lệnh ghi nào vào danh sách đó xóa phần nhớ của danh sách đó, và nút "Làm mới" luôn đọc lại từ SharePoint.
- N5. Repo plugin công khai: test và spec của phần B không có tên công ty, tên người, tên tenant hay host thật.

## Đã chốt ở bước 2 (PO, 17/12/2026)

1. Có cả hai cách sửa: bấm một ô để sửa riêng ô đó, và nút "Sửa tất cả" (điều 9, 10).
2. Phải bấm Lưu; rời ô không tự lưu (điều 11).
3. Đầu biểu mẫu có nút "Sao chép liên kết" tới đơn trên Teams. Phần A: `header` nhận thêm `link` (`https://`); có `link` thì đầu biểu mẫu có nút chép liên kết đó vào bộ nhớ tạm. Phần B: plugin điền liên kết mở mục trên danh sách.
4. Máy này làm cả phần A và phần B (AI quyết, PO không đưa ý khác).
