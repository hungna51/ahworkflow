# Tests G2c, bước nhỏ 6: hàng tiêu đề workflow và Inspector (bước 7)

Trạng thái: **đã duyệt và khóa (theo ủy quyền của PO, 2026-12-12)**. Robot viết test code H-01…H-07 từ bảng này trước, rồi mới viết code; không sửa bảng này. Không sửa test khóa nào của G2 nếu PO chưa xác nhận trực tiếp trong chat của robot.

| Mã | Test |
|----|------|
| H-01 | Hàng tiêu đề hiện tên workflow đang mở, cắt bằng dấu ba chấm khi dài; có `title` hiện đủ tên khi rê chuột. |
| H-02 | Trong hàng tiêu đề có đủ Chạy luồng, Dừng, Qua 1 nhịp và nhãn trạng thái theo thứ tự này; mỗi nút có tên truy cập; Chạy luồng có nền màu nhấn và biểu tượng. |
| H-03 | Bật tắt nút theo trạng thái engine như cũ (V30-01): dừng thì Chạy và Qua 1 nhịp bật, Dừng tắt; đang chạy thì ngược lại; chạy ở nơi khác thì cả ba tắt. |
| H-04 | Dòng mô tả chỉ hiện khi workflow có mô tả, không có thì không vẽ phần tử trống. |
| H-05 | Inspector là một khung có hàng đầu "Hoạt động khối" kèm tên workflow; chưa chọn khối thì có dòng hướng dẫn. |
| H-06 | Chọn một khối: Inspector hiện chip nhóm đúng màu nhóm, tên khối, form cấu hình, khung nhật ký chữ đơn cách; nhật ký lấy từ dữ liệu thật của khối. |
| H-07 | Khung canvas và khung Inspector cách nhau 12 px; chỉ dùng biến màu theme; không có tab con, nút Files, chuông số hay trợ lý nổi trên màn Workflow; 100 khối vẽ trong ngưỡng V20-05. |

## Test khóa của G2 có thể phải sửa (cần PO xác nhận trước)
V30 (`run.rs`), V26 đến V29 và V35 (`inspector.rs`), V39 (`a11y.rs`) và test thứ tự Tab. Robot đọc, lập danh sách test thật sự đỏ, dừng và hỏi.
