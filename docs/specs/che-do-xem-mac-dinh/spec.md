# Chế độ xem mặc định của bảng đơn

Bước 1 (Specify) của quy trình spec-driven. PO duyệt rồi mới sang bước 2 (Clarify). Chỉ nói **phải làm gì**; cách làm ở `plan.md` (bước 3).

Gắn với `docs/specs/G14-v2/hop-dong.md` mục "Chế độ xem" và lệnh `tab che-do-xem-luu`. Việc đụng **hai repo**: app `hungna51/ahworkflow` (menu, tự chuyển chế độ xem) và plugin `hungna51/ahw-plugin-teams` (lưu chế độ mặc định, bỏ "Tiến độ").

## Vấn đề

Menu Chế độ xem của bảng đơn có `ALL`, `Tiến độ` (dựng sẵn trong plugin) và các chế độ người dùng đã lưu (ví dụ `Tiến độ2`). Người dùng muốn chỉ còn `ALL` và những chế độ họ tự thêm, và muốn bảng tự vào chế độ họ chọn mỗi lần mở tab đơn, thay vì luôn là `ALL`.

## Điều phải làm

**1. Bỏ chế độ cũ**

- 1.1. Menu Chế độ xem của một danh sách chưa có chế độ đã lưu chỉ hiện `ALL` và "+ Thêm chế độ xem".
- 1.2. Chế độ dựng sẵn `Tiến độ` không còn: không có trong `ds_che_do_xem`, không chọn được, tên `Tiến độ` không còn là tên giữ chỗ (đặt tên `Tiến độ` cho chế độ mới là hợp lệ). Chỉ còn `ALL` là tên giữ chỗ.
- 1.3. Chế độ đã lưu `Tiến độ2` bị xóa khỏi dữ liệu đã lưu trên máy. Đây là việc làm một lần trên dữ liệu thật của PO (sao lưu trước), không phải tính năng của app.
- 1.4. Yêu cầu truy vấn còn ghi `che_do_xem: "Tiến độ"` (workflow, lệnh cũ) không được làm lỗi: theo hợp đồng sẵn có, tên không còn thì dùng chế độ mặc định của danh sách và ghi vào `ghi_chu`.

**2. Đặt chế độ xem mặc định**

- 2.1. Bấm chuột phải vào một chế độ xem trong menu hiện menu ngữ cảnh có mục "Đặt làm mặc định".
- 2.2. Chế độ mặc định lưu **riêng cho từng danh sách đơn, trên máy này** (cùng nơi và cùng cách với chế độ đã lưu).
- 2.3. Chưa đặt thì mặc định là `ALL`. `ALL` cũng đặt làm mặc định được (để quay về).
- 2.4. Chế độ mặc định có nhãn nhỏ "Mặc định" trong menu. Chuột phải vào nó hiện thêm "Bỏ mặc định" (về `ALL`).
- 2.5. Xóa hoặc đổi tên chế độ đang là mặc định: xóa thì mặc định về `ALL`; đổi tên thì nó vẫn là mặc định.

**3. Tự chuyển tới chế độ mặc định**

- 3.1. Mỗi lần người dùng mở tab đơn, bảng hiện ngay chế độ mặc định của danh sách đó, kể cả khi lần trước người dùng đã đổi sang chế độ khác.
- 3.2. Mặc định chỉ quyết định chế độ lúc **mở** tab. Trong lúc dùng, người dùng đổi chế độ thoải mái; việc đó không đổi mặc định.
- 3.3. Chế độ mặc định không còn (tệp lưu hỏng, bị xóa ngoài app): dùng `ALL` và báo trong `ghi_chu`, không lỗi.
- 3.4. Tag và ô tìm kiếm không thuộc chế độ xem: mở tab thì giữ cách hoạt động hiện tại của chúng.

**4. Lưu bộ lọc**

- 4.1. Chuột phải vào chế độ xem đang chọn hiện thêm mục "Lưu bộ lọc" **chỉ khi** nhóm, sắp xếp hoặc lọc hiện tại khác với chế độ đã lưu (so bộ ba `{nhom, sap_xep, loc}`; tag và tìm kiếm không tính).
- 4.2. Với chế độ đã lưu, "Lưu bộ lọc" ghi đè bộ ba của chính chế độ đó. Tên và trạng thái mặc định giữ nguyên.
- 4.3. `ALL` là dựng sẵn, không ghi đè được. Với `ALL`, mục đổi thành "Lưu thành chế độ mới…": hỏi tên, tạo chế độ đã lưu mới theo luật đặt tên của G14 v2 (1 đến 80 ký tự, không trùng).
- 4.4. Bộ ba lưu vẫn được kiểm bằng bộ đọc truy vấn như hiện nay: chế độ sai không được lưu, báo câu tiếng Việt.

**5. Hợp đồng plugin (thay đổi so với G14 v2)**

- 5.1. `ds_che_do_xem` bỏ phần tử `Tiến độ`; mỗi phần tử có thêm `mac_dinh: true | false` (đúng một phần tử `true`).
- 5.2. `che_do_xem` của yêu cầu: vắng thì dùng chế độ mặc định của danh sách (trước đây là `ALL`). App mở tab đơn **không gửi** `che_do_xem` nên nhận mặc định.
- 5.3. `tab che-do-xem-luu` thêm `thao_tac`: `mac_dinh` (`ten`) và `bo_mac_dinh`; `luu` vẫn tạo chế độ mới; thêm ghi đè theo tên cho "Lưu bộ lọc" (cách đặt ở `plan.md`).
- 5.4. Không ghi gì lên SharePoint.

## Không làm

- Không đồng bộ chế độ mặc định giữa các máy.
- Không đặt mặc định riêng cho từng người dùng Teams hay từng tài khoản; chỉ theo máy và danh sách.
- Không đổi chế độ xem của SharePoint, không đổi tag.
- Không thêm chế độ dựng sẵn nào khác ngoài `ALL`.

## Câu hỏi để PO chốt ở bước 2 (Clarify)

1. **Workflow đang dùng `Tiến độ`?** Có workflow hay lệnh nào của PO truyền `che_do_xem: "Tiến độ"` không? Theo 1.4 chúng chạy với mặc định và có ghi chú, nhưng kết quả sẽ khác trước.
2. **Đổi mặc định khi đang xem chế độ khác:** 3.2 nói đổi chế độ trong lúc dùng không đổi mặc định. Đúng ý PO chưa, hay "Đặt làm mặc định" phải là bước riêng duy nhất?
3. **Mục "Lưu bộ lọc" khi chỉ đổi cột hiện:** cột hiện không thuộc bộ ba nên không bật mục này. Đồng ý?
4. **Tab đơn mở lại trong cùng phiên:** đóng tab rồi mở lại có tính là "mở tab đơn" (về mặc định) không? Mặc định đề nghị: có.
5. **Danh sách có nhiều tab đơn cùng nguồn:** mỗi tab dùng chung một mặc định của nguồn. Đồng ý?

## Rủi ro

- Bỏ `Tiến độ` làm đổi hợp đồng đã khóa của G14 v2 (5.1, 5.2): các test đang đòi `Tiến độ` phải sửa theo, không sửa để cho code qua mà sửa vì spec đổi (PO duyệt).
- Menu chuột phải là chỗ mới của bảng đơn: phải kiểm 2 theme (dark/light) và màn hình 375 px ở bước 9.
- Xóa `Tiến độ2` đụng dữ liệu thật ở `%LOCALAPPDATA%\ahw-plugin-teams\che-do-xem.json`, dùng chung với bản app đang dùng thật.

## Kết quả Clarify (bước 2)

PO duyệt spec chung, không trả lời từng câu; các câu dưới chốt theo đề nghị mặc định ghi ở trên.

1. Không tìm thấy workflow nào truyền `che_do_xem` trong `D:\dev\ahw-test\AHWorkflow\workflows`. Chưa soát thư mục workflow của app thật; nếu có, 1.4 đã bảo đảm không lỗi.
2. Đổi chế độ trong lúc dùng không đổi mặc định; chỉ "Đặt làm mặc định" đổi.
3. Chỉ đổi cột hiện thì không bật "Lưu bộ lọc".
4. Đóng rồi mở lại tab đơn tính là mở tab: về chế độ mặc định.
5. Nhiều tab đơn cùng nguồn dùng chung một mặc định của nguồn.
