# Plan G2c, bước nhỏ 4: dây và cổng

Trạng thái: **plan đã duyệt (PO, 2026-12-12)**. Nháp, chờ QA duyệt checklist và test.

## Cách làm
Mọi tính toán hình học viết thành hàm thuần trong `canvas/geometry.rs` (dễ test, không cần giao diện); `canvas/draw.rs` chỉ gọi và vẽ.

1. **Tìm đường dây.** Hàm `route_wire(from, to, obstacles, taken) -> Route`.
   - `Route` gồm danh sách điểm gấp khúc, điểm giữa và góc tại điểm giữa (cho tam giác chỉ chiều).
   - `obstacles`: hình chữ nhật của mọi khối, nới ra 16 mỗi phía. `taken`: các đoạn của dây đã vẽ trước đó trong cùng lượt, để dây sau tránh đè.
   - Thử nhanh trước (như mẫu): nếu `to.x >= from.x + 28` và đường ngang hoặc ba đoạn với vài vị trí giữa (lệch 0, ±20, ±40, ±60) không cắt khối và không trùng dây khác thì dùng.
   - Không được thì tìm đường trên lưới ô 10 (`GRID`) bằng A* bốn hướng, hàng đợi ưu tiên `BinaryHeap`, phạt rẽ 0,6 và phạt ô đã có dây. Chỉ xét hình chữ nhật bao hai đầu, nới 120 mỗi phía, để chi phí không tăng theo số khối.
   - Vẫn không có đường thì đi vòng theo một làn ngoài khối (như mẫu), không bao giờ trả lỗi hay đứng.
   - Đầu và cuối luôn có đoạn nhô ra 14 khỏi cổng, để dây không cắt qua thân khối của chính nó.
2. **Vẽ đường.** Điểm gấp khúc thành `path` với góc bo bán kính 8 (hàm `rounded_path`). Hàm cũ `wire_curve`/`Curve` và `curve_d`/`curve_points` được thay; vùng bấm rộng 12 px dùng chính các điểm mới.
3. **Màu và kiểu nét.** Màu dây: `w.color` nếu có, nếu không thì `FLOW_COLORS[i % 8]` với `i` là thứ tự dây (bảng màu của mẫu, ghi thành hằng số, khai báo kèm biến màu). Dây xuất phát từ khối tắt: `stroke-dasharray` `5 5`, độ mờ 0,35.
4. **Tam giác và số.** Tại điểm giữa vẽ `polygon` (tam giác bo) xoay theo góc, viền cùng màu dây, nền `--surface`; chữ số thứ tự cỡ 9 đơn cách. Không vẽ nút × (thanh công cụ dây đã có).
5. **Cổng.** `port_mark`: cổng vào là `rect` 14 x 14 bo 3, cổng ra là `circle` r 7; nền `--surface`, viền 2 px theo `port_color(kiểu)`; tâm đặt đúng mép khối (`port_position` không đổi tọa độ tâm). Rê chuột: nền đổi màu viền. Vùng bấm giữ nguyên (không nhỏ hơn hiện nay).
6. **Hiệu năng.** `route_wire` chạy cho mọi dây mỗi lần vẽ. A* giới hạn trong hình chữ nhật nhỏ; giữ bài V20-05 (100 khối, 200 dây) đạt ngưỡng cũ.

## Test khóa có thể bị ảnh hưởng
Phải đọc lại và xin PO cho phép trước khi sửa bất kỳ test nào trong số: `v20_01` (dây là `path`), `v20_02` (cổng mang kiểu, màu theo kiểu), `v20_05` (100 khối, 200 dây), `v23_01` đến `v23_05` (kéo dây, thả, hợp kiểu, chọn dây), `v24_03` (nối dây bằng bàn phím), `v31_02`. Dự kiến các test này kiểm theo thuộc tính `data-*`, nhưng nếu chúng đếm `circle`, đọc `r` hoặc `fill` của cổng thì phải sửa; robot không tự sửa, phải hỏi PO.

## Rủi ro
- Tìm đường làm chậm khi kéo khối (vẽ lại mỗi nhịp). Giảm bằng vùng tìm nhỏ và `BinaryHeap`.
- Dây đè nhau hoặc chồng lên nhãn cổng ở các trường hợp lạ; chấp nhận được nếu không cắt qua khối.
- Bước 3 đổi `BLOCK_WIDTH` và `HEADER_HEIGHT`; bước này làm sau khi bước 3 đã vào `staging`.
