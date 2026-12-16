# G8: Tab của plugin, ô nhập và kiểu hiển thị mới (bước 1)

Trạng thái: **bước 1 (Specify), chờ PO duyệt.** Câu hỏi mở ở cuối là việc của bước 2.

Nguồn: PO yêu cầu trong chat ngày 16/12/2026, sau khi G7 xong: làm nhóm tab trước. Nhu cầu đến từ plugin Teams (repo `hungna51/ahw-plugin-teams`, `specs/plugin-teams.md`, các mục KH1, KH2, KH9): tab Tài khoản cần ô nhập nhãn, tab Đơn cần bấm một dòng để mở chi tiết, chi tiết đơn cần hiện chuỗi tin nhắn cạnh bảng tệp và ô soạn tin.

Trong tài liệu này "module" là thứ đặt trên canvas, theo G6a. "Tab" là trang của một plugin ở thanh bên trái (G5b).

## Mục tiêu

Một plugin dựng được màn hình làm việc thật trong tab của nó mà không cần ứng dụng biết gì về nghiệp vụ của plugin:

- người dùng **nhập dữ liệu** rồi bấm nút, thay vì nút chỉ chạy một lệnh cố định;
- **bấm một dòng của bảng** để mở chi tiết của dòng đó;
- xem **chuỗi tin nhắn** (người gửi, giờ, nội dung, ảnh, tệp kèm);
- xếp **nhiều phần** trong một màn hình (ví dụ: các cột của đơn, chuỗi tin, bảng tệp);
- lệnh của tab **nhận cài đặt của plugin** như module và công cụ đang nhận.

Mọi khái niệm mới là khái niệm chung. Không có chữ nào riêng của Teams hay đơn hàng trong lõi và giao diện.

## Hiện trạng (đọc từ code, `staging` dd6136a)

- **Ba kiểu hiển thị:** `table` (cột và dòng chữ), `list` (tiêu đề và dòng phụ), `text`. Tối đa 500 dòng, 1 MB chữ (`ahw-core/src/plugin_tab.rs`).
- **Nút:** `actions` là danh sách `{label, command}`. Bấm nút chạy `command`; kết quả là một màn hình mới thay màn hình cũ. Không có ô nhập. Lệnh chỉ được trỏ vào thư mục plugin hoặc `PATH`.
- **stdin của lệnh tab luôn là `{}`.** Không có cách nào gửi dữ liệu người dùng nhập.
- **Lệnh tab không nhận cài đặt của plugin:** `run_tab` chạy với môi trường rỗng, khác module và công cụ (nhận `AHW_SETTING_*`, bí mật được che thành `***`).
- **Thời hạn cố định 30 giây** cho mọi lệnh tab và mọi nút.
- **Lệnh lỗi thì mất màn hình:** vùng tab hiện lỗi và nút "Thử lại"; màn hình đang xem không còn.
- **Dòng của bảng không bấm được.**

## Phạm vi

### A. Cài đặt của plugin tới lệnh tab

1. Lệnh của tab, lệnh của nút và lệnh bấm dòng nhận cài đặt của plugin qua biến môi trường `AHW_SETTING_<KHÓA>`, đúng như module và công cụ của plugin đó.
2. Giá trị của cài đặt kiểu bí mật không hiện ra ở bất kỳ chỗ nào của tab: trong mọi chữ của màn hình (ô bảng, tin nhắn, nhãn nút) và trong thông báo lỗi, nó thành `***`.

### B. Ô nhập trên nút

3. Một nút khai thêm được `inputs`: danh sách ô nhập. Mỗi ô có `name` (khóa), `label` (nhãn hiện), `kind` và tùy chọn `default`, `required`.
4. Năm kiểu ô: `text` (một dòng), `multiline` (nhiều dòng), `choice` (chọn một trong `choices`), `date` (ngày), `file` (chọn một tệp trên máy).
5. Nút có `inputs`: các ô hiện cùng nút đó. Bấm nút thì lệnh chạy với stdin `{"inputs": {<name>: <giá trị>}}`. Giá trị là chuỗi: ngày theo dạng `YYYY-MM-DD`, tệp là đường dẫn tuyệt đối. Ô để trống gửi chuỗi rỗng.
6. Ô `required` còn trống: không chạy lệnh, báo ngay tại ô đó.
7. Nút không có `inputs` chạy như hôm nay, stdin vẫn là `{}`.
8. `choice` nhận danh sách lựa chọn từ chính JSON của màn hình, nên plugin đưa được danh sách lấy lúc chạy (ví dụ thành viên của một kênh). Mỗi lựa chọn có giá trị gửi đi và chữ hiện.

### C. Thời hạn và lỗi của nút

9. Một nút khai được `timeout_s`, từ 1 đến 600 giây. Không khai thì 30 giây như hôm nay. Lệnh của chính tab (lần mở đầu) giữ 30 giây.
10. Trong lúc lệnh của một nút chạy: nút đó hiện đang chạy và không bấm lại được; các nút khác của màn hình cũng không bấm được.
11. Lệnh của nút hoặc lệnh bấm dòng lỗi: **màn hình đang xem giữ nguyên**, kể cả chữ người dùng đã nhập; lỗi hiện phía trên màn hình. Chỉ lệnh mở đầu của tab lỗi mới thay cả vùng bằng thông báo lỗi và nút "Thử lại" như hôm nay.

### D. Bấm dòng của bảng

12. Màn hình `table` khai thêm được `row_action` (một lệnh) và mỗi dòng có thêm `id`.
13. Bảng có `row_action`: mỗi dòng bấm được bằng chuột và bằng bàn phím. Bấm thì lệnh chạy với stdin `{"row": "<id của dòng>"}`; kết quả là màn hình mới, như một nút.
14. Bảng không có `row_action`, hoặc dòng không có `id`: dòng đó không bấm được, như hôm nay.

### E. Kiểu hiển thị `thread`

15. Kiểu mới `thread`: danh sách tin nhắn theo thứ tự plugin đưa. Mỗi tin có người gửi, giờ, nội dung (chữ thuần, giữ xuống dòng), và tùy chọn: danh sách ảnh, danh sách tệp kèm.
16. Ảnh là tệp trên máy do plugin chỉ đường dẫn. Ứng dụng hiện ảnh thu nhỏ trong tin; không tải ảnh từ mạng.
17. Tệp kèm hiện tên. Tệp có đường dẫn trên máy thì có nút mở thư mục chứa nó.
18. Nội dung tin là chữ thuần. HTML trong nội dung hiện nguyên văn như chữ, không được dựng thành thẻ.
19. Tối đa 500 tin mỗi màn hình; quá thì cắt và báo, như bảng.

### F. Kiểu hiển thị `sections`

20. Kiểu mới `sections`: nhiều phần xếp từ trên xuống. Mỗi phần có tiêu đề (tùy chọn), một thân thuộc một trong bốn kiểu `table`, `list`, `text`, `thread`, và các nút riêng của phần đó.
21. `sections` không lồng trong `sections`.
22. Giới hạn 500 dòng và 1 MB chữ áp cho từng phần. Tối đa 12 phần.
23. Màn hình `sections` vẫn có `actions` chung ở cuối như các kiểu khác.

### G. Chung

24. Plugin đã có (ba kiểu cũ, nút không có `inputs`) chạy y như trước.
25. JSON sai dạng ở phần mới (kiểu ô lạ, `timeout_s` ngoài khoảng, `sections` lồng nhau, ảnh không phải tệp trên máy) làm cả màn hình bị từ chối kèm lý do nêu đúng chỗ sai, như cách màn hình sai dạng đang bị từ chối.
26. Mọi điều khiển mới dùng được bằng bàn phím và có tên truy cập. Hiển thị đúng ở theme sáng, theme tối và cửa sổ rộng 375 px.
27. Chữ mới trên giao diện dùng "module" khi nói về thứ trên canvas, không dùng "khối".
28. `plugins-mau/don-mau` có thêm ví dụ cho từng phần mới (một nút có ô nhập, bảng bấm được dòng, một màn hình `sections` có `thread`), để người viết plugin có mẫu và để bấm thử.

## Ngoài phạm vi

- Cài đè một plugin đã có và giữ cài đặt (KH7 của plugin Teams): spec riêng.
- Module gọi workflow khác (KH6): spec riêng.
- Tab tự làm mới theo chu kỳ, hoặc plugin đẩy cập nhật lên tab. Người dùng bấm nút làm mới do plugin khai.
- Ô nhập kiểu mật khẩu, số, bật/tắt; chọn nhiều tệp; chọn nhiều giá trị. Bí mật vẫn nhập ở trang cài đặt của plugin.
- Sắp xếp, lọc, phân trang bảng ở phía ứng dụng. Plugin tự lọc theo ô nhập.
- Nội dung tin có định dạng (đậm, liên kết, bảng), thẻ Adaptive dựng thành giao diện.
- Xem ảnh cỡ lớn, tải tệp từ mạng bởi ứng dụng. Plugin tự tải rồi đưa đường dẫn.
- Trợ lý AI đọc hay bấm tab của plugin.
- Nút "Quay lại" do ứng dụng tự thêm. Plugin tự khai nút quay lại nếu cần.

## Yêu cầu không chức năng

- N1. Mọi test đã khóa trước G8 vẫn qua mà không sửa.
- N2. Bí mật của plugin không xuất hiện trong tab, trong thông báo lỗi của tab, và trong nhật ký.
- N3. Một lệnh tab treo không làm đứng giao diện: nó chạy ngoài luồng giao diện và bị dừng khi hết thời hạn, như hôm nay.
- N4. Giá trị người dùng nhập chỉ tới lệnh qua stdin; không bao giờ được ghép vào dòng lệnh.

## Câu hỏi mở (bước 2), kèm đề xuất của AI

- **Q1. Ô nhập của nút hiện ở đâu?** (a) Luôn hiện ngay cạnh nút, trong màn hình. (b) Bấm nút thì mở một hộp nhỏ để nhập rồi xác nhận. Đề xuất: **(a)**. Lý do: ô soạn tin và ô lọc cần hiện sẵn; ít bước hơn; không thêm hộp thoại.
- **Q2. Ảnh trong `thread` được nằm ở đâu trên máy?** (a) Bất kỳ đâu, miễn là tệp ảnh (png, jpg, gif, webp) dưới 10 MB. (b) Chỉ trong thư mục của plugin. Đề xuất: **(a)**. Lý do: plugin để dữ liệu ngoài thư mục của nó (thư mục plugin bị xóa khi cài lại); và lệnh của plugin vốn đã chạy với quyền của người dùng, nên việc hiện một ảnh nó chỉ tới không mở thêm quyền gì.
- **Q3. Thời hạn tối đa của một nút là 600 giây?** Đề xuất: **có**, bằng trần của module `process`. Dùng cho tải và đính tệp lớn.
- **Q4. Lệnh bấm dòng có nhận thêm ô nhập không?** Đề xuất: **không**. Chỉ gửi `id` của dòng. Cần nhập thì màn hình chi tiết có nút riêng.
- **Q5. Sau khi nút chạy xong, ô nhập giữ hay xóa chữ đã nhập?** Đề xuất: **theo màn hình mới**. Lệnh trả về màn hình nào thì hiện màn hình đó với `default` của nó; ứng dụng không tự giữ chữ cũ. Riêng khi lệnh lỗi thì giữ nguyên (điều 11).
- **Q6. Tệp kèm trong `thread`: bấm thì làm gì?** Đề xuất: **mở thư mục chứa tệp** nếu có đường dẫn trên máy; không có thì chỉ hiện tên. Ứng dụng không tự mở tệp bằng chương trình khác.
- **Q7. Tên thư mục giai đoạn là G8?** Đề xuất: **có**.
