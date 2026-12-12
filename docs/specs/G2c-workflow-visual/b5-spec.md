# Spec G2c, bước nhỏ 5: bảng lắp ráp và thanh công cụ

Trạng thái: **bước 7 xong** (PO ủy quyền cho AI quyết các phương án, 2026-12-12; tests duyệt và khóa theo ủy quyền đó). Tiếp theo: bước 8, robot làm theo thẻ trên board.

## Mục tiêu
Vùng canvas nhìn giống "Bảng lắp ráp Workflow" của mẫu: một khung có viền, tiêu đề kèm số khối và số dây, dòng gợi ý, thanh công cụ nằm ở góc phải tiêu đề, ngăn "Thêm khối" bật tắt thay cho bảng khối luôn mở bên trái. Không đổi hành vi (kéo khối vào canvas, hoàn tác, xếp gọn, fit, ẩn Inspector).

## Hiện trạng (đọc từ code và ảnh chụp, 2026-12-12)
- Bảng khối (Đầu vào, Chạy Tool, Điều phối, Đầu ra) luôn mở thành cột bên trái, rộng khoảng 190, chiếm chỗ canvas; ở cửa sổ 1000 x 640 canvas chỉ còn khoảng 200 px.
- Thanh công cụ (Hoàn tác, Làm lại, Căn vừa khung, Xếp gọn, Ẩn hoạt động) trôi ở góc dưới canvas, không có tiêu đề, không có số khối và số dây, không có nút phóng to thu nhỏ.

## Mẫu có gì (`wf-canvas-panel`)
- Khung nền `--surface`, viền `--border-c`, bo 8, đệm 12; hàng đầu có tiêu đề "Bảng lắp ráp Workflow" (cỡ chữ 14, đậm), thẻ nhỏ "N khối · M dây nối" (chữ đơn cách), dòng gợi ý cỡ 12 màu nhạt: "Kéo từ cổng ra (OUT) sang cổng vào (IN) bất kỳ · Giữ Ctrl + cuộn chuột để phóng to/thu nhỏ".
- Bên phải hàng đầu: nhóm phóng to thu nhỏ (`-`, phần trăm, `+`; bấm phần trăm thì về 100%), "Vừa khung", "Ẩn hoạt động" (đổi thành "Hiện hoạt động"), "+ Thêm khối" (nền màu nhấn), "Xếp gọn". Cao 32, chữ 12, bo 6.
- "+ Thêm khối" mở ngăn ngay dưới hàng đầu (nền `--surface-2`, viền, bo 8) liệt kê các loại khối, có nút Đóng. Canvas nằm dưới trong khung viền bo 8, nền `--bg`, lưới.

## Phạm vi bước này (AI quyết theo ủy quyền của PO)
1. Bỏ cột bảng khối cố định bên trái.
2. Vùng canvas nằm trong một khung theo mẫu: tiêu đề "Bảng lắp ráp Workflow", thẻ "N khối · M dây nối" (đếm thật từ workflow đang mở, cập nhật khi thêm, xóa), dòng gợi ý như mẫu (sửa chữ cho đúng thao tác có thật của app).
3. Thanh công cụ ở góc phải hàng đầu theo thứ tự của mẫu: nhóm phóng to thu nhỏ (`-`, phần trăm hiện tại, `+`; bấm phần trăm về 100%; dùng lại giới hạn zoom có sẵn 25% đến 300%), Vừa khung, Ẩn/Hiện hoạt động, + Thêm khối (nền màu nhấn), Xếp gọn. **Hoàn tác** và **Làm lại** (app có, mẫu không có) giữ lại, đặt ngay sau Xếp gọn, cùng kiểu nút.
4. "+ Thêm khối" bật tắt một ngăn dưới hàng đầu liệt kê các loại khối đã đăng ký theo bốn nhóm với màu nhóm như bảng cũ; kéo một loại từ ngăn thả vào canvas thì thêm khối như hiện nay (cùng lệnh `drop_command`); có nút Đóng. Ngăn mặc định đóng. Không thêm cách "bấm để thêm" mới.
5. Khung, nút, thẻ dùng biến màu của theme, đúng ở tối và sáng; ở cửa sổ 1000 x 640 hàng công cụ tự xuống dòng thay vì tràn, canvas chiếm hết chiều ngang còn lại.

## Ngoài phạm vi
- Hàng tiêu đề workflow, mô tả "Luồng chuẩn: ...", các tab con "Sơ đồ luồng, Model & Chi phí, Quản lý", nút Chạy luồng và Qua 1 nhịp (bước 6).
- Inspector bên phải: tiêu đề "Hoạt động khối", chip nhóm, khung Terminal, thanh kéo đổi độ rộng (bước 6).
- Khung Files, nút trợ lý nổi, chuông có số (G5).
- Đường tự cuộn của vùng canvas như mẫu (canvas vô hạn của app giữ nguyên).

## Quyết định (AI quyết thay PO theo ủy quyền, 2026-12-12)
- Q1. Hoàn tác và Làm lại giữ lại trong thanh công cụ, vì là tính năng thật.
- Q2. Thêm nhóm nút phóng to thu nhỏ vì app đã có zoom; không thêm tính năng mới.
- Q3. Ngăn "Thêm khối" chỉ kéo thả, giống hành vi hiện tại.
- Q4. Số khối và số dây đếm thật.

## Test khóa có thể bị ảnh hưởng
Test bảng khối (`palette.rs`, V21), test thanh công cụ và vai trò `toolbar` (`canvas/draw.rs`, V19, V25) và test bố cục ở `shell.rs`. Plan liệt kê; test nào đỏ thì robot dừng, lập danh sách, hỏi PO (qua tôi), không tự sửa.
