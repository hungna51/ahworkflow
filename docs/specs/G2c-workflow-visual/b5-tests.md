# Tests G2c, bước nhỏ 5: bảng lắp ráp và thanh công cụ (bước 7)

Trạng thái: **đã duyệt và khóa (theo ủy quyền của PO, 2026-12-12)**. Robot viết test code P-01…P-08 từ bảng này trước, rồi mới viết code; không sửa bảng này. Không sửa test khóa nào của G2 nếu PO chưa xác nhận trực tiếp trong chat của robot.

| Mã | Test |
|----|------|
| P-01 | Không còn phần tử bảng khối cố định bên cạnh canvas; khung canvas có tiêu đề "Bảng lắp ráp Workflow". |
| P-02 | Thẻ đếm hiện "N khối · M dây nối" bằng đúng số khối và dây của workflow; thêm một khối thì N tăng 1; xóa một dây thì M giảm 1. |
| P-03 | Thanh công cụ (`role="toolbar"`) nằm trong hàng đầu của khung, đủ các nút theo thứ tự: `-`, phần trăm, `+`, Vừa khung, Ẩn/Hiện hoạt động, + Thêm khối, Xếp gọn, Hoàn tác, Làm lại; mỗi nút có tên truy cập. |
| P-04 | Bấm `+` và `-` đổi zoom, không vượt 25% đến 300%; phần trăm hiển thị đúng `zoom * 100` làm tròn; bấm phần trăm về 100%. |
| P-05 | Ngăn "Thêm khối" mặc định đóng; bấm "+ Thêm khối" mở, bấm lại hoặc Đóng thì đóng; trạng thái không lưu xuống đĩa. |
| P-06 | Ngăn mở liệt kê đủ các loại khối đã đăng ký theo bốn nhóm Đầu vào, Chạy Tool, Điều phối, Đầu ra, mỗi nhóm đúng màu của nhóm. |
| P-07 | Thả một loại từ ngăn vào canvas tạo đúng một lệnh thêm khối tại vị trí thả theo `drop_command` (cùng kết quả như bảng cũ ở zoom và pan khác nhau). |
| P-08 | Hoàn tác, Làm lại, Xếp gọn, Vừa khung, Ẩn/Hiện hoạt động chạy như cũ; nút và khung chỉ dùng biến màu của theme; 100 khối vẽ trong ngưỡng của V20-05. |

## Test khóa của G2 có thể phải sửa (cần PO xác nhận trước)
Test bảng khối (V21 trong `palette.rs`), test thanh công cụ (`role="toolbar"`, V19 và V25 trong `canvas/draw.rs`), test bố cục cột ở `shell.rs`. Robot đọc, lập danh sách test thật sự đỏ, dừng và hỏi.
