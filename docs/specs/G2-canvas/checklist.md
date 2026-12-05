# G2: Checklist (bước 4)

Trạng thái: duyệt 2026-12-05, mọi đề xuất A1 đến A14 được đồng ý và đã ghi vào `spec.md`.

Soát `spec.md` và `plan.md` xem đủ rõ để viết test chưa. Mục **thiếu** cần chốt trước khi sang bước 5 (theo quy trình: quay lại bước 2). Mỗi mục có đề xuất sẵn; duyệt checklist này là đồng ý các đề xuất, trừ mục nào bạn ghi là đổi.

## A. Còn thiếu hoặc chưa rõ

| # | Thiếu gì | Đề xuất |
|---|----------|---------|
| A1 | **Xóa khối.** Spec không có câu chuyện nào về xóa khối (chỉ lớp lệnh có `RemoveBlock`), và không nói dữ liệu của khối bị xóa thì sao. | Thêm câu chuyện: chọn khối rồi bấm `Delete` hoặc nút Xóa trong Inspector; dây nối vào và ra khối bị gỡ cùng. **Không xóa** workspace và nhật ký của khối (G1 không tự xóa). Hoàn tác được. Bị chặn theo A2 nếu còn job dở. |
| A2 | **"Chặn và hỏi bạn" ở câu chuyện 15 tự mâu thuẫn.** Chặn thì không hỏi, hỏi thì không chặn. Và G1 không có lệnh hủy job, nên khối có job kẹt (ví dụ khối lỗi giữ hàng đợi) sẽ không bao giờ xóa được. | **Chặn hẳn**, hiện lý do nêu khối và số job (ví dụ "Khối c còn 3 job chờ"), không có nút bỏ qua. Muốn xóa thì chờ job chạy xong. Lệnh hủy job nằm ngoài G2; ghi rõ đây là giới hạn đã biết. |
| A3 | **Màn hình trống và màn hình lỗi.** Spec chưa nói gì khi chưa có workflow, canvas trống, hoặc `workflow.json` hỏng, có `schema_version` mới hơn engine, hoặc không qua `validate`. | Chưa có workflow: hiện nút Tạo workflow và Nhập từ thư mục (A4). Canvas trống: gợi ý kéo khối từ bảng khối. Workflow không mở được: tab hiện thẻ lỗi nêu lý do và đường dẫn, kèm nút Mở thư mục; không sửa, không chạy. |
| A4 | **Làm sao đưa 5 workflow mẫu vào ứng dụng.** Tiêu chí nghiệm thu đòi mở 5 mẫu trong `examples/`, nhưng không có câu chuyện nào cho việc đó. | Thêm lệnh **Nhập từ thư mục**: chọn một thư mục có `workflow.json`, ứng dụng **chép** nó vào `workflows/` (không dùng tại chỗ, để `state/` và `workspaces/` không ghi vào repo). Tên trùng thì thêm số. |
| A5 | **"Dừng gọn" nghĩa là gì.** Story 9 và 17 nói dừng gọn, chưa nói chờ job đang chạy hay ngắt, chờ bao lâu, và tiến trình con của plugin thì sao. | Nút Dừng và đóng ứng dụng cùng một quy tắc: đặt cờ dừng, không nhận job mới, hiện "Đang dừng...", chờ job đang chạy tối đa 5 giây. Hết hạn thì dừng tiến trình con của plugin và thoát; job ở lại `inflight` và chạy lại ở đúng khối khi mở lại (đúng G1). |
| A6 | **Hoàn tác gồm những gì.** Story 14 nói mọi thay đổi, chưa nói công tắc khối, chạy, dừng có nằm trong đó không, kéo khối liên tục là mấy bước, và hoàn tác bị chặn thì sao. | Hoàn tác chỉ gồm sửa workflow: thêm, xóa, di chuyển, đổi tên, nối, gỡ, đổi màu dây, đổi cấu hình. **Không** gồm chạy, dừng, công tắc khối, tạo job. Một lần kéo là một bước. Hoàn tác bị chặn (ví dụ hoàn tác "thêm khối" khi khối đã có job) thì báo lý do và giữ nguyên. Cài đặt có hoàn tác riêng trong cửa sổ Cài đặt. |
| A7 | **Thao tác canvas bằng bàn phím.** Story 18 nói mọi điều khiển tới được bằng Tab, nhưng kéo khối và nối dây chỉ có chuột. | Tab chọn khối; phím mũi tên di chuyển 10px (Shift là 50px); nối dây: chọn cổng ra rồi `Enter`, mũi tên hoặc Tab sang cổng vào hợp lệ, `Enter` để nối, `Esc` để hủy; `Delete` xóa khối hoặc dây đang chọn. |
| A8 | **Giới hạn và hiệu năng.** Spec không có con số nào, nên không kiểm được "đủ nhanh". | Kéo mượt (từ 30 khung hình/giây) với 100 khối và 200 dây. Danh sách job hiện 200 job mới nhất, có nút tải thêm (hàng đợi có thể hàng nghìn). Nhật ký hiện 500 dòng mới nhất. Zoom từ 25% đến 300%. |
| A9 | **Plugin đã cài trong G2.** Ngoài phạm vi ghi "Plugin cài từ kho", nhưng chưa nói khối của plugin đã có trong `plugins/` có hiện ở bảng khối không. | Có: lúc khởi động ứng dụng nạp `plugins/` bằng bộ nạp của G1 và hiện khối của plugin trong nhóm Chạy Tool. Không có màn cài hay gỡ (G5). Plugin nạp lỗi thì báo ở chuông, không chặn ứng dụng. Mục cấu hình thiếu mô tả thì form suy kiểu từ giá trị mặc định. |
| A10 | **Một cửa sổ chính và nhớ trạng thái.** Chưa nói mở ứng dụng hai lần thì sao, và mở lại có giữ vị trí, tab, vùng nhìn của canvas không. | Chỉ một cửa sổ chính: mở lần hai thì đưa cửa sổ đầu lên trước rồi thoát. Lưu kích thước, vị trí cửa sổ và các tab đang mở trong `settings.json` của ứng dụng; pan và zoom của từng canvas lưu ở `state/view.json` trong workflow (không đưa vào `workflow.json`, để không tạo revision). |
| A11 | **Chuông thông báo.** Story 11 nói có thông báo ở chuông, chưa nói nội dung, đánh dấu đã đọc, giữ bao lâu. | Mỗi lần khối tạm dừng vì lỗi (và mỗi lỗi nạp plugin) thêm một dòng: workflow, khối, lý do, giờ. Số chưa đọc hiện trên chuông; bấm dòng thì tới khối; có nút Đánh dấu đã đọc. Danh sách chỉ trong bộ nhớ, tối đa 100 dòng, mất khi đóng ứng dụng; trạng thái lỗi thật vẫn nằm ở khối và còn khi mở lại. |
| A12 | **Đổi tên: mã và tên hiển thị.** Story 2 và 7 cho đổi tên workflow và khối, nhưng `Block.id` và tên thư mục workflow là khóa của hàng đợi và dây. | Mã khối cố định (sinh dạng `<loại>-<số>`), chỉ đổi `title`. Workflow có tên hiển thị `name` đổi được; tên thư mục không đổi, vì đổi sẽ làm lệch hàng đợi và dữ liệu đang có. |
| A13 | **Qua 1 nhịp và khối tạm dừng.** Đọc code: `Engine::step` tự giữ khóa engine (`engine.rs`), và chỉ chạy khối đang `Running`. Trong ứng dụng, nhịp khi engine đang chạy sẽ tranh khóa với chính nó. | Nút Qua 1 nhịp chỉ bấm được khi engine **dừng**; khi đang chạy thì mờ và có chú thích. Khối tạm dừng (lỗi hoặc tắt tay) bị nhịp bỏ qua, giữ nguyên hàng đợi, đúng hành vi G1 có sẵn. |
| A14 | **Nút của prototype không có trong spec.** Prototype có Xếp gọn, Ẩn hoạt động, mức kiểm tra M1 đến M5, tab Model và Chi phí, tab Quản lý. Spec chưa nói cái nào vào G2. | G2 làm **Xếp gọn** (căn khối vào lưới, một bước hoàn tác) và **Ẩn hoạt động** (ẩn Inspector). M1 đến M5 và hai tab còn lại ngoài phạm vi (G4). Cái chưa làm thì không hiện, không có nút giả. |

## B. Đã rõ

- [x] Mỗi câu chuyện 1 đến 18 có kết quả kiểm được (lệnh, trạng thái, hoặc thao tác ở bước 9)
- [x] Lớp lệnh, đối tượng thay đổi, revision, nạp lại giữa job: có tiêu chí và có test ở `ahw-core` (plan mục 5)
- [x] Luật nối kiểu, chặn vòng: dùng nguyên của G1
- [x] Cửa sổ Cài đặt riêng, hai trang, lưu ngay, mở lại thì đưa lên trước
- [x] Bố cục lấp đầy chiều cao ở mọi cỡ từ 1000 x 640
- [x] Khối tạm dừng khi lỗi hay khi tắt tay, và Chạy tiếp từ đây (dùng đúng `ahw pause` và `ahw resume`)
- [x] Ngoài phạm vi ghi rõ

## C. Lưu ý khi kiểm

- Tiêu chí "dựng lại `1-chain` bằng chuột" và "nối sai kiểu bị từ chối" kiểm ở bước 9 bằng tay (chụp màn hình và ghi vào `converge.md`), không có test tự động. Logic bên dưới (lệnh, kiểu, vòng) có test ở `ahw-core`.
