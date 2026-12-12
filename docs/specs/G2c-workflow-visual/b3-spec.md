# Spec G2c, bước nhỏ 3: khối trên canvas

Trạng thái: **bước 1 và 2 xong** (PO chốt Q1 đến Q4 ngày 2026-12-12). Tiếp theo: bước 3 (plan), 4 (checklist), rồi 5 đến 7. Thuộc `spec.md` của G2c. Ảnh chuẩn: `docs/prototype/screens/workflow-toan-man-hinh.png` (vùng "Bảng lắp ráp Workflow"); mẫu: `ohta_teams_rust_preview.html` dòng 1148 (`NODE_W = 228`) và 1753 đến 1781 (thẻ khối).

## Mục tiêu
Khối trên canvas nhìn giống thẻ khối của mẫu: đủ rộng để đọc tên, gọn, có phần đầu thẻ theo màu nhóm, cổng nằm thành hàng có nhãn. Không đổi hành vi (kéo, nối dây, bật tắt, chọn).

## Hiện trạng (đọc từ code, 2026-12-12)
- Khối rộng 160 (`BLOCK_WIDTH`), đầu thẻ cao 40, mỗi cổng một hàng 20; tên cỡ 13, mô tả cỡ 11, vẽ bằng SVG.
- Tên dài bị cắt ("Theo dõi thư ..."); công tắc là hình chữ nhật xanh nhỏ ở góc.
- Đầu thẻ không có màu nhóm, không có nhãn loại khối.

## Mẫu có gì (thẻ khối)
Rộng 228; viền mảnh bo góc 8; đầu thẻ có nền chuyển màu nhẹ theo màu nhóm, hàng trên là nhãn loại khối (chữ in hoa nhỏ, có màu nhóm) và tên kỹ thuật (chữ đơn cách), công tắc ở bên phải; dưới là tên khối (cỡ 12, đậm), mô tả (cỡ 11, xám), rồi các hàng cổng vào ở trái, cổng ra ở phải; khối tắt mờ còn 45%; khối chọn viền màu nhấn.

## Phạm vi bước này
1. Khối rộng 228 (đổi `BLOCK_WIDTH`), chiều cao tính theo đầu thẻ và số hàng cổng.
2. Viền khối pha màu nhóm (khoảng 40%) như mẫu, khi không chọn; đầu thẻ: nhãn loại khối (theo nhóm: Đầu vào, Chạy Tool, Điều phối, Đầu ra) với màu nhóm đã có ở bảng khối; công tắc bên phải đúng cỡ mẫu.
3. Tên khối và mô tả theo cỡ chữ của mẫu; tên dài thì cắt bằng dấu ba chấm, có `title` hiện đủ tên khi rê chuột.
4. Cổng vào ở mép trái, cổng ra ở mép phải, nhãn cổng cạnh chấm; màu chấm theo kiểu cổng (đã có).
5. Khối tắt mờ 45%; khối chọn viền màu nhấn; khối lỗi giữ viền đỏ như G2.

## Ngoài phạm vi
Thanh trượt mức M1 đến M5, chip công cụ, tên mô hình AI (app chưa có dữ liệu này). Dây và cổng (bước 4). Đổi cách kéo, nối, chọn.

## Câu hỏi cho PO (bước 2)
- **Q1.** Rộng 228 và đầu thẻ có nhãn loại khối (ví dụ "ĐẦU VÀO") kèm màu nhóm như mẫu, có đúng ý không?
- **Q2.** Hàng trên của đầu thẻ trong mẫu có "tên kỹ thuật" (ví dụ tên mô hình). App dùng **mã loại khối** (ví dụ `folder_watch`) cho chỗ này, chữ đơn cách, xám. Có đúng không?
- **Q3.** Khối tắt mờ 45% có đúng ý không (hiện app chỉ đổi màu công tắc)?
- **Q4.** Cỡ khối đổi nên các khối đã đặt trên canvas có thể chồng nhau. Có cần tự dãn vị trí không, hay chỉ cần nút **Xếp gọn** đã có?

## Test khóa có thể bị ảnh hưởng
Test hình học dùng `BLOCK_WIDTH`/kích thước khối ở `canvas/geometry.rs` và `canvas/draw.rs`. Danh sách đầy đủ viết ở bước plan; cần PO cho phép sửa trước khi đổi.

## Quyết định của PO (bước 2, chốt 2026-12-12)
PO "Đồng ý cả bốn" theo đề xuất: Q1 rộng 228 và nhãn nhóm tô màu; Q2 mã loại khối chữ đơn cách màu xám; Q3 khối tắt mờ 45%; Q4 chỉ dùng nút **Xếp gọn** có sẵn, không tự dãn vị trí.

## Đối chiếu lại với mẫu đã dựng (2026-12-12)
Robot đã dựng mẫu HTML bằng Edge ẩn danh và chụp ở 1920 x 1080 để xem tận mắt (ảnh chuẩn của PO ở `docs/prototype/screens/` cùng nội dung). Kết luận: spec trên khớp mẫu ở bề rộng, đầu thẻ tô màu theo nhóm, tên/mô tả/mã loại, công tắc bên phải, khối tắt mờ. Bổ sung sau khi xem:
- Viền khối pha màu nhóm (đã thêm vào phạm vi mục 2).
- Cổng **vào** của mẫu là ô vuông bo góc, cổng **ra** là chấm tròn; đây thuộc **bước 4 (dây và cổng)**, không làm ở bước 3.
- Mẫu mở ở mức phóng 66%, nên khối trông nhỏ; mức phóng mặc định của app thuộc bước riêng nếu PO muốn.
- Chip công cụ, thanh trượt M1 đến M5, tên mô hình vẫn ngoài phạm vi (app chưa có dữ liệu).
