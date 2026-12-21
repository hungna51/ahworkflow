# Quy tắc màu dòng của bảng đơn

Bước 1 (Specify) của quy trình spec-driven. PO duyệt rồi mới sang bước 2 (Clarify). Chỉ nói **phải làm gì**; cách làm ở `plan.md` (bước 3).

Đi cùng `docs/specs/che-do-xem-mac-dinh/spec.md` (cùng cách lưu theo máy, theo danh sách) và `docs/specs/G14-v2/hop-dong.md`. Đụng hai repo: app `hungna51/ahworkflow` (panel, nút) và plugin `hungna51/ahw-plugin-teams` (lưu và tính màu).

## Vấn đề

Màu dòng của bảng đơn lấy từ định dạng dòng của chế độ xem mặc định trên SharePoint; app chỉ đọc, người dùng không đổi được. Bên Teams/SharePoint có panel "Format rows" cho đặt quy tắc: "Nếu HẠN HOÀN THÀNH là trước hôm nay thì tô màu hồng", "Nếu TRẠNG THÁI chứa Đang triển khai thì tô màu xanh"… Người dùng muốn có cài đặt tương tự ngay trong app.

## Điều đã chốt với PO (grill 21/12/2026)

- Quy tắc lưu **chỉ trên máy này**, không ghi gì lên SharePoint.
- Panel mở bằng nút **biểu tượng bảng màu** đặt cạnh các nút Nhóm, Sắp xếp, Filters.
- Quy tắc áp **riêng từng chế độ xem**.
- Nhiều quy tắc cùng đúng thì lấy **quy tắc đứng trên cùng**; kéo để đổi thứ tự.
- Không có biểu thức tự do.

## Điều phải làm

**1. Nút và panel**

- 1.1. Thanh công cụ của tab đơn có nút biểu tượng bảng màu (chú thích khi rê chuột: "Màu sắc"), cạnh Nhóm, Sắp xếp, Filters. Bấm mở panel bên phải, bấm lại hoặc Esc thì đóng.
- 1.2. Panel hiện tên chế độ xem đang xem, danh sách quy tắc từ trên xuống, và "+ Thêm quy tắc" ở cuối (như ảnh mẫu của Teams).
- 1.3. Mỗi quy tắc hiện: một câu mô tả điều kiện, một ô màu có chữ mẫu ("Chữ mẫu") đúng màu sẽ tô, nút chọn màu, và nút "⋯".
- 1.4. Nút "⋯" có ba mục: "Sửa", "Đưa lên đầu", "Xóa". "Đưa lên đầu" ẩn ở quy tắc đã đứng đầu. Xóa quy tắc không hỏi lại nhưng có thể hoàn tác trong panel cho tới khi đóng panel.
- 1.5. Kéo một quy tắc để đổi thứ tự; có cách đổi bằng bàn phím (ví dụ Alt cộng mũi tên, như tag).

**2. Một quy tắc**

- 2.1. Gồm: một cột, một điều kiện, giá trị (nếu điều kiện cần), một màu.
- 2.2. Điều kiện chọn từ danh sách theo **kiểu cột**:
  - cột ngày: trước hôm nay, sau hôm nay;
  - cột chữ, chọn một, chọn nhiều, người: bằng, chứa.
  Cột kiểu khác (số, có/không…) chưa có điều kiện nên không chọn được cho quy tắc. Không có biểu thức tự do, không có điều kiện ghép AND hoặc OR trong một quy tắc (muốn ghép thì dùng hai quy tắc theo thứ tự).
- 2.3. Màu chọn từ **8 màu dịu** (hồng, cam, vàng, xanh lá, xanh dương, tím, xám, nâu) hoặc **nhập mã hex**. Chữ trong dòng phải đọc rõ ở dark và light với mọi màu, kể cả màu hex tự nhập (app đã trộn màu dòng với nền theo theme, dùng lại cách đó). Mã hex sai không lưu, báo ngay trong panel.
- 2.4. Thêm hoặc sửa quy tắc phải điền đủ cột, điều kiện, giá trị; thiếu thì báo ngay trong panel, không lưu.
- 2.5. Mỗi chế độ xem có tối đa **10** quy tắc. Đủ 10 thì nút "+ Thêm quy tắc" mờ đi và nói "Đã đủ 10 quy tắc".

**3. Tô màu bảng**

- 3.1. Mỗi dòng đơn lấy màu của quy tắc đầu tiên (từ trên xuống) mà dòng thỏa. Không quy tắc nào thỏa thì dòng không tô màu quy tắc.
- 3.2. Đổi quy tắc (thêm, sửa, xóa, đổi thứ tự, đổi màu) thì bảng cập nhật màu ngay, không cần tải lại từ SharePoint.
- 3.3. Chế độ xem **chưa có quy tắc nào** giữ màu như hiện nay (từ định dạng dòng của SharePoint). Có từ một quy tắc trở lên thì chỉ dùng quy tắc; định dạng của SharePoint bị bỏ qua cho chế độ xem đó.
- 3.4. Dòng nhóm (tiêu đề nhóm) không tô màu quy tắc.
- 3.5. Bộ quy tắc dùng luôn là của chế độ xem **đang chạy**. Khi mở tab đơn và bảng vào chế độ xem mặc định (`docs/specs/che-do-xem-mac-dinh/spec.md` điều 3), màu theo bộ quy tắc của chế độ đó.

**4. Lưu**

- 4.1. Quy tắc lưu trên máy, theo danh sách đơn và theo chế độ xem, cùng nơi lưu chế độ xem đã lưu.
- 4.2. `ALL` là chế độ dựng sẵn không lưu trong danh sách chế độ xem, nhưng vẫn có bộ quy tắc riêng của nó.
- 4.3. Đổi tên chế độ xem thì quy tắc đi theo; xóa chế độ xem thì quy tắc của nó xóa theo.
- 4.4. Tệp lưu hỏng: tab báo trong `ghi_chu`, tệp giữ nguyên, bảng dùng màu SharePoint, không lỗi.
- 4.5a. "Lưu thành chế độ mới…" (spec chế độ xem mặc định, điều 4.3) **chép toàn bộ quy tắc màu** của chế độ đang xem sang chế độ mới. Các lần lưu bộ lọc khác không đụng tới quy tắc màu.
- 4.5. Cột trong quy tắc không còn trong danh sách: quy tắc đó bị bỏ qua khi tô, vẫn hiện trong panel kèm chú thích "cột không còn" để người dùng sửa hoặc xóa.

## Không làm

- Không ghi định dạng lên SharePoint, không đổi định dạng của SharePoint.
- Không đồng bộ quy tắc giữa các máy hay các người dùng.
- Không tô màu từng ô hay màu chữ riêng; chỉ màu nền cả dòng.
- Không biểu thức, không điều kiện ghép trong một quy tắc, không quy tắc theo giá trị của dòng khác.
- Không đổi màu của tag.

## Kết quả Clarify (bước 2, PO trả lời từng câu 21/12/2026)

1. Bộ điều kiện: bớt cho gọn. Còn ngày trước/sau hôm nay, chữ bằng/chứa (điều 2.2). *Câu trả lời của PO là "Bớt cho gọn"; danh sách cụ thể là theo mô tả của lựa chọn đó. Nếu muốn giữ thêm "là hôm nay" hay "trống" thì nói ở bước duyệt.*
2. Bảng màu: 8 màu dịu và nhập mã hex (điều 2.3).
3. Có quy tắc thì bỏ hẳn màu SharePoint cho chế độ xem đó (điều 3.3).
4. Tối đa 10 quy tắc mỗi chế độ xem (điều 2.5).
5. Menu "⋯": Sửa, Đưa lên đầu, Xóa (điều 1.4).
6. "Lưu thành chế độ mới" chép toàn bộ quy tắc màu (điều 4.5a).
7. Theo chế độ xem mặc định (điều 3.5).

## Rủi ro

- Quy tắc theo **từng chế độ xem** làm phải đổi cả dữ liệu lưu: `DaLuu` thêm danh sách quy tắc, riêng `ALL` cần chỗ lưu riêng cho mỗi danh sách; chỗ này đụng cùng tệp `che-do-xem.json` với tính năng chế độ xem mặc định, hai việc phải làm cùng nhau hoặc phối hợp thứ tự.
- Dòng bảng tải theo trang và tối đa `MAX_RICH_ROWS`; so điều kiện theo giá trị ô đã đọc. Cột chưa nằm trong `cot_hien` thì không có giá trị để so (spec G14 v2 đã ghi chuyện này cho màu SharePoint): quy tắc dùng cột ẩn có thể không chạy được; chốt ở plan.
- Màu hex tự nhập có thể cực sáng hoặc cực tối; cần kiểm chữ còn đọc được với vài màu biên (trắng, đen) ở cả hai theme.
- Panel và nút mới phải kiểm 2 theme (dark/light) và 375 px ở bước 9.
