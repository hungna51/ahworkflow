# Spec G2c, bước nhỏ 6: hàng tiêu đề workflow và Inspector

Trạng thái: **bước 7 xong** (PO ủy quyền cho AI quyết các phương án, 2026-12-12; tests duyệt và khóa theo ủy quyền đó). Tiếp theo: bước 8, robot làm theo thẻ trên board, **sau khi bước 5 (#190) vào `staging`** (cùng sửa `shell.rs` và `canvas/draw.rs`).

## Mục tiêu
Hàng trên của màn Workflow và khung Inspector bên phải nhìn giống mẫu. Không đổi hành vi (chạy, dừng, qua 1 nhịp, chọn khối, xem nhật ký, nút Mở thư mục, Chạy tiếp từ đây).

## Hiện trạng (đọc từ ảnh chụp, 2026-12-12)
- Dưới thanh tab có một hàng nút chữ "Chạy luồng, Dừng, Qua 1 nhịp, Đã dừng" không có tiêu đề workflow đi kèm.
- Inspector là cột trơn, không có khung, không có tiêu đề; khi chưa chọn khối chỉ có một dòng chữ.

## Mẫu có gì
- **Hàng tiêu đề:** tên workflow (cỡ 14, đậm, cắt bằng dấu ba chấm) kèm biểu tượng nhỏ; bên phải nút **Chạy luồng** nền màu nhấn có biểu tượng tam giác (cao 28, chữ 12 đậm) và nút **Qua 1 nhịp** viền mảnh (nền `--surface-2`).
- Dòng mô tả workflow cỡ 12 màu nhạt dưới tiêu đề.
- Các tab con "Sơ đồ luồng, Model & Chi phí, Quản lý, ..." gạch chân màu nhấn ở tab đang chọn.
- **Inspector** là một khung (nền `--surface`, viền `--border-c`, bo 8, đệm 12): hàng đầu "Hoạt động khối" (đậm) kèm tên workflow chữ đơn cách; khi chưa chọn khối có dòng hướng dẫn; khi chọn khối có chip nhóm, tên khối, nút "Cài đặt khối", thẻ mô tả công việc, và khung nhật ký kiểu terminal (chữ đơn cách, nền tối).

## Phạm vi bước này (AI quyết theo ủy quyền của PO)
1. Hàng tiêu đề workflow nằm dưới thanh tab: tên workflow đang mở, bên phải Chạy luồng (nền màu nhấn, biểu tượng tam giác), Dừng, Qua 1 nhịp, rồi nhãn trạng thái ("Đã dừng", "Đang chạy", "Đang chạy ở nơi khác") như hiện nay. Cao 28, chữ 12, bo 6.
2. Dòng mô tả dưới tiêu đề **chỉ hiện nếu workflow có mô tả** (nếu dữ liệu chưa có trường này thì không vẽ, không thêm trường mới).
3. Inspector thành khung theo mẫu: hàng đầu "Hoạt động khối" kèm tên workflow; chưa chọn khối thì dòng hướng dẫn (giữ chuỗi hiện tại); chọn khối thì chip nhóm có màu nhóm, tên khối, các mục cấu hình như cũ, và nhật ký sự kiện của khối trong khung kiểu terminal (chữ đơn cách, nền `--surface-2`, cuộn được). Nội dung và hành vi của Inspector (form cấu hình, nút Mở thư mục, Chạy tiếp từ đây) giữ nguyên, chỉ đổi khung và kiểu chữ.
4. Khoảng cách giữa khung canvas và khung Inspector 12 px như mẫu; hai khung cùng cao; ở cửa sổ 1000 x 640 Inspector không chiếm quá khoảng một phần ba chiều ngang.
5. Biến màu theme, tối và sáng.

## Ngoài phạm vi (vì app chưa có tính năng, không vẽ nút giả)
- Các tab con "Model & Chi phí", "Quản lý" và nút "..." (G4, G5).
- Thanh kéo đổi độ rộng Inspector và nút "Ẩn" nội tuyến (đã có "Ẩn hoạt động" ở thanh công cụ bước 5).
- Biểu tượng chuông có số, khung Files, nút trợ lý nổi, thanh bên Đơn hàng, Plugin, hồ sơ người dùng (G5).
- Thanh trượt M1 đến M5, chip công cụ, tên mô hình AI trên khối.

## Quyết định (AI quyết thay PO theo ủy quyền, 2026-12-12)
- Q1. Chỉ vẽ tab "Sơ đồ luồng"? Không: hàng tab con không vẽ cho tới G4, G5, vì một tab đơn không có ích.
- Q2. Dòng mô tả hiện khi có dữ liệu, không thêm trường mới.
- Q3. Dừng giữ lại cạnh Chạy luồng (mẫu không có, app có).
- Q4. Khung nhật ký dùng dữ liệu nhật ký thật, không văn bản mẫu.

## Test khóa có thể bị ảnh hưởng
Test thanh chạy (V30 trong `run.rs`), Inspector (`inspector.rs`, V26 đến V29, V35), test truy cập (`a11y.rs`, V39) và test thứ tự Tab. Robot đọc, lập danh sách test thật sự đỏ, dừng và hỏi; PO xác nhận trực tiếp trong chat của robot.
