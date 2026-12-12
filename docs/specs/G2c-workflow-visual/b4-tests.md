# Tests G2c, bước nhỏ 4: dây và cổng (bước 7)

Trạng thái: **nháp, chờ QA duyệt rồi khóa**. Robot viết test code W-01…W-10 từ bảng này **trước**, rồi mới viết code. Hàm tìm đường test ở `canvas/geometry.rs`; phần vẽ test ở `canvas/draw.rs`. Không sửa test khóa nào của G2 nếu PO chưa cho phép bằng văn bản.

| Mã | Test |
|----|------|
| W-01 | `route_wire` giữa hai cổng không có khối chắn: mọi đoạn nằm ngang hoặc dọc; điểm đầu đúng `from`, điểm cuối đúng `to`; từ cổng ra đi ngang ít nhất 14 rồi mới rẽ, và vào cổng vào cũng bằng đoạn ngang ít nhất 14. |
| W-02 | Có một khối nằm giữa hai đầu: không đoạn nào của dây cắt vào hình chữ nhật của khối đó (đã nới 16 mỗi phía); dây vẫn nối đúng hai đầu. Thử với khối chắn ngang, chắn dọc, và nhiều khối cạnh nhau. |
| W-03 | Hai dây cùng hai đầu hoặc cùng đi qua một hành lang: khi còn đường khác, dây thứ hai không có đoạn nào trùng hoàn toàn với đoạn của dây thứ nhất (`taken`). |
| W-04 | Cổng vào nằm bên trái cổng ra, hoặc hai đầu bị khối vây kín không có đường: `route_wire` vẫn trả về đường (đường vòng làn ngoài), không báo lỗi, không đứng; điểm đầu và cuối đúng. |
| W-05 | `rounded_path`: đường vẽ qua đủ các điểm gấp, góc bo bán kính tối đa 8; đoạn ngắn hơn hai lần bán kính không làm đường bị gãy hay ra `NaN`; hai điểm trùng nhau không sinh đoạn rỗng. |
| W-06 | Màu dây: dây có màu riêng giữ đúng màu đó; dây không có màu thì dây thứ `i` dùng `FLOW_COLORS[i % 8]` (8 màu của mẫu); không rải mã màu cứng trong phần vẽ. |
| W-07 | Dây từ khối đang tắt có `stroke-dasharray` `5 5` và độ mờ 0,35; dây từ khối đang bật nét liền, mờ 1; dây đang chọn nét dày 4, các dây khác 2. |
| W-08 | Mỗi dây vẽ đúng một dấu giữa dây (`data-role="wire-arrow"`): tam giác xoay theo góc tại điểm giữa và chữ số bằng thứ tự dây trong workflow (bắt đầu từ 1); không vẽ nút ×. |
| W-09 | Cổng: cổng vào là hình vuông 14 x 14 bo 3, cổng ra là hình tròn bán kính 7, tâm đúng `port_position`; viền 2 px theo `port_color` của kiểu; các thuộc tính `data-role`, `data-port`, `data-side`, `data-port-type`, `data-valid` giữ nguyên; vùng bấm không hẹp hơn hiện nay. |
| W-10 | Hành vi và hiệu năng: kéo dây, thả vào cổng vào hợp kiểu thì nối, vòng bị từ chối, chọn dây, nối bằng bàn phím (V23, V24) chạy đúng; vùng bấm dây 12 px còn đó; 100 khối và 200 dây vẽ trong ngưỡng của V20-05. |

## Test khóa của G2 có thể phải sửa (cần PO cho phép trước)
`v20_01`, `v20_02`, `v20_05`, `v23_01` đến `v23_05`, `v24_03`, `v31_02`, và mọi test đếm `circle` hoặc đọc `r`, `fill` của cổng. Robot đọc chúng ở bước đầu tiên, lập danh sách test nào thật sự đỏ, hỏi PO, rồi mới sửa đúng những test đó.

## Ngoài phạm vi test
Giống mẫu từng điểm ảnh (xem ảnh chụp ở bước 9 của PO); thứ tự màu cụ thể ngoài việc lấy từ `FLOW_COLORS`.
