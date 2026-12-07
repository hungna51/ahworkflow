# Spec G2c: Màn Workflow giống giao diện mẫu

Trạng thái: **bước 1 và 2 xong** (PO chốt Q1 đến Q5 ngày 2026-12-07). Tiếp theo: bước 3 (plan) và bước 4 (checklist) cho **bước nhỏ 1: thanh bên**; các bước nhỏ còn lại viết sau khi PO duyệt ảnh của bước 1. Nguồn: bước 9 của G2, PO ngày 2026-12-07: "còn khác xa bản mẫu". Mẫu: `docs/prototype/ohta_teams_rust_preview.html`, mục `view-workflow`.

## Mục tiêu
Màn Workflow của app nhìn giống màn Workflow của mẫu ở cả hai theme: màu, cỡ chữ, cỡ khối, thanh bên, thanh công cụ. Không đổi hành vi, không thêm tính năng.

## Hiện trạng (chụp ảnh app ngày 2026-12-07, theme sáng, cửa sổ 1280 x 800)
- Khối trên canvas có chữ tên rất to, bị cắt ("...ôi thư ..."), công tắc xanh lớn; khối trong mẫu rộng 228 px, chữ nhỏ.
- Thanh bên, thanh tab, thanh công cụ, bảng khối trông như danh sách thô, chưa có bố cục của mẫu.
- Thanh tiêu đề trắng trơn, chưa có phong cách của mẫu.

## Cách làm theo từng bước (PO yêu cầu)
Mỗi bước chỉ đổi một vùng, rồi chụp màn hình app thật, PO kiểm tra bằng mắt rồi mới sang bước sau.
1. **Thanh bên trái (PO chọn làm đầu tiên, ảnh mẫu ngày 2026-12-07):** logo AHWorkflow ở đầu thanh, mục Workflow có biểu tượng và vạch xanh khi đang chọn, mục Cài đặt ở cuối thanh theo mẫu của Plugin, nút Thu gọn co thanh về cột biểu tượng, chữ và khoảng cách như mẫu, hai theme.
   Thanh bên không còn danh sách workflow và các nút Tạo, Nhập, sửa, xóa (xem Q5).
2. **Khung và màu:** nền, thanh tiêu đề, viền, màu chữ theo biến của mẫu ở hai theme.
3. **Khối trên canvas:** rộng 228, tên, mô tả, cổng, công tắc đúng cỡ như mẫu.
4. **Dây và cổng:** nét dây, màu theo kiểu, cổng.
5. **Bảng khối và thanh công cụ:** nhóm khối, nút Chạy, Dừng, Qua 1 nhịp, Hoàn tác, Xếp gọn.
6. **Tab và Inspector:** thanh tab, ô cấu hình bên phải.

## Ảnh chuẩn và cách tự kiểm (PO yêu cầu 2026-12-07)
Ảnh chuẩn nằm ở `docs/prototype/screens/`: `workflow-toan-man-hinh.png` (cả màn Workflow của mẫu, theme tối) và `thanh-ben.png` (thanh bên). Mỗi bước nhỏ làm xong thì robot: (1) chụp app thật, (2) mở ảnh chuẩn đặt cạnh ảnh chụp, so đúng vùng vừa làm, (3) chưa giống thì làm lại rồi chụp lại, (4) báo PO rõ phần nào còn lệch, rồi mới đưa ảnh cho PO duyệt. Ảnh chụp lưu ở `docs/specs/G2c-workflow-visual/shots/`.

## Ngoài phạm vi
Màn khác (Đơn hàng, Plugin, Thử nhanh, Mẫu vẽ), nút chưa có chức năng của mẫu, đổi hành vi.

## Câu hỏi cho PO (bước 2)
- **Q1.** Mức giống: giống mắt nhìn (màu, cỡ, bố cục) và bỏ qua hiệu ứng phụ (đổ bóng, chuyển động) có được không?
- **Q2.** Thứ tự sáu bước như trên có đúng ý không?
- **Q4 (PO chốt 2026-12-07: làm luôn nút Thu gọn).** Nút Thu gọn ở cuối thanh bên: bấm thì thanh bên co thành cột chỉ có biểu tượng (có tên truy cập và gợi ý khi rê chuột), bấm lại thì mở rộng. Thu gọn không đổi trang đang mở. Đề xuất: trạng thái thu gọn chỉ giữ trong lúc app đang chạy, không lưu vào cài đặt (không đổi cấu trúc settings). Đơn hàng, Plugin, ô chọn dự án và tên người dùng của ảnh mẫu vẫn không vẽ vì chưa có chức năng. Có đúng không?
- **Q5 (PO nêu 2026-12-07).** Thanh bên không hiện danh sách workflow nữa (mau, test, nút sửa, xóa, "+ Tạo workflow", "Nhập từ thư mục"), vì tên workflow đã có ở thanh tab. Việc tạo, nhập, đổi tên, xóa vẫn phải làm được, nên cần chỗ mới. Đề xuất: nút **+** ở cuối thanh tab mở một menu nhỏ gồm danh sách workflow (bấm để mở thành tab), "Tạo workflow", "Nhập từ thư mục"; đổi tên và xóa làm trong menu chuột phải hoặc nút ⋯ của tab. Test khóa của G2 về danh sách ở thanh bên cần PO cho phép sửa. - **Q3.** Mỗi bước dừng lại chờ PO duyệt ảnh chụp rồi mới làm bước sau, đúng không?

## Tiêu chí nghiệm thu (nháp)
- Mỗi bước có ảnh chụp app thật ở theme tối, theme sáng và cửa sổ nhỏ nhất (1000 x 640), PO duyệt từng ảnh.
- Test khóa của G2 không bị sửa; mọi class màu dùng biến của giao diện, không màu cứng.

## Quyết định của PO (bước 2, chốt 2026-12-07)
Q1 đến Q5 đều theo đề xuất ở trên (PO: "Đồng ý"; Q3 chính là yêu cầu của PO "từng bước một, chụp ảnh lại để tôi kiểm tra"; Q4 PO yêu cầu "làm luôn nút Thu gọn").
- **Test khóa được phép sửa (2026-12-07):** `v17_01_the_left_bar_lists_every_catalog_workflow` và `v18_the_left_bar_offers_create_import_and_per_workflow_rename_delete` trong `crates/ahw-app/src/tabs.rs`, đổi thành "danh sách, tạo, nhập, đổi tên, xóa nằm ở menu của nút + trên thanh tab"; `v16_03`/S-01 của thanh bên đổi cho khớp (có Workflow, Cài đặt, nút Thu gọn). Không sửa test khóa nào khác.
