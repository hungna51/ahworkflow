# Spec G2c, bước nhỏ 4: dây và cổng

Trạng thái: **bước 2 xong** (PO trả lời Q1 đến Q4 ngày 2026-12-12). Tiếp theo: bước 3 và 4 (plan, checklist), chờ PO và QA duyệt. Làm sau bước 3 (thẻ #170).

## Mục tiêu
Dây nối và cổng trên canvas nhìn giống mẫu. Không đổi hành vi (kéo dây từ cổng ra sang cổng vào, luật kiểu cổng, chọn dây, xóa dây).

## Hiện trạng (đọc từ code, 2026-12-12)
- Dây là đường cong mềm (`wire_curve`), nét liền 2 px, màu xám (`--text-muted`) nếu chưa chọn màu riêng; không có mũi tên, không có số.
- Cổng là chấm tròn bán kính 5, tô theo kiểu cổng (`port_color`), nhãn cổng ở trong khối (bước 3 làm).
- Đang kéo dây thì nét đứt `6 4`; cổng vào không hợp kiểu bị mờ 30%.

## Mẫu có gì (`renderWires`, `.node-port`)
- Dây là đường gấp khúc vuông góc, tránh các khối (`routeOrthogonal`), nét 2 px.
- Mỗi dây một màu, xoay vòng trong bảng màu luồng (`FLOW_COLORS`), trừ khi dây có màu riêng.
- Giữa dây có tam giác chỉ chiều, trong tam giác là số thứ tự dây (1, 2, 3...); có nút × đỏ để xóa.
- Dây xuất phát từ khối đang tắt: nét đứt `5 5`, mờ 35%.
- Cổng vào là ô vuông bo 3 px, 14 x 14, viền 2 px xám, nằm đè lên mép trái; cổng ra là chấm tròn 14 x 14, viền 2 px màu nhấn, nằm đè lên mép phải. Rê chuột thì viền và nền đổi màu nhấn.

## Phạm vi bước này
1. Dây là đường gấp khúc vuông góc, bo góc nhẹ, **tự tránh các khối** (đi vòng quanh khối nằm giữa hai đầu), như mẫu. Hai dây không chạy đè lên nhau khi có đường khác.
2. Màu dây: dây chưa có màu riêng lấy màu xoay vòng theo thứ tự như mẫu; dây đã có màu riêng giữ màu đó.
3. Tam giác chỉ chiều và số thứ tự ở giữa dây; số là thứ tự dây trong workflow.
4. Dây từ khối đang tắt: nét đứt, mờ 35%.
5. Cổng vào là ô vuông bo góc, cổng ra là chấm tròn, cỡ 14, nằm đè lên mép khối; viền theo kiểu cổng (giữ màu kiểu đã có); rê chuột thì tô nền.
6. Dây đang được chọn nét 4 px như hiện nay; cổng không hợp kiểu vẫn mờ khi đang kéo dây.

## Ngoài phạm vi
- Nút × ở giữa dây: app đã có thanh công cụ dây (`wire_tools`) để xóa và đổi màu, giữ nguyên.
- Đổi cách kéo, nối, chọn, luật kiểu, bàn phím nối dây.

## Quyết định của PO (bước 2, chốt 2026-12-12)
- **Q1.** Dây vuông góc **và tự tránh khối** (PO chọn khác đề xuất ban đầu, đề xuất là ba đoạn không tránh khối). Phần tìm đường là việc lớn nhất của bước này.
- **Q2.** Có tam giác chỉ chiều và số thứ tự dây ở giữa dây.
- **Q3.** Dây chưa có màu riêng lấy màu xoay vòng theo bảng màu luồng của mẫu; dây có màu riêng giữ màu đó.
- **Q4.** Cổng vào ô vuông bo góc, cổng ra chấm tròn, cỡ 14; viền giữ theo màu kiểu cổng của app.

## Test khóa có thể bị ảnh hưởng
Test dây và cổng của G2 (V20, V23, V24 trong `canvas/draw.rs`) có thể đọc hình dạng dây (`path`, `circle`). Danh sách đầy đủ viết ở bước plan; cần PO cho phép sửa trước khi đổi.
