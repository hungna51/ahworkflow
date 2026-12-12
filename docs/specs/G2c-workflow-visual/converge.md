# G2c: hội tụ (bước 9)

Trạng thái: **đã chạy thử app thật, còn 5 điểm cần PO xem** (mục "Cần PO quyết"). Ngày chạy: 2026-12-13. Bản chạy: `staging` tại `98a3ce2` (đã có bước 1 đến bước 6, PR #195 và #197).

## Cách chạy thử

- Dựng `cargo build -p ahw-app` (debug) từ `staging`, mở `ahw-app.exe` thật trong hồ sơ riêng (`USERPROFILE` trỏ vào thư mục tạm, `settings.json` đặt theme và cỡ cửa sổ, 6 workflow mẫu trong `examples/` chép vào). Không đụng dữ liệu của người dùng.
- Điều khiển bằng UI Automation của Windows (tìm điều khiển theo tên truy cập) và chuột thật; chụp ảnh cửa sổ thật. Cùng cách với QA của bước 3, 4, 5.
- Bốn tổ hợp: **tối** và **sáng**, mỗi theme ở **1000 x 640** (cửa sổ hẹp nhất mà spec G2c đặt) và **1600 x 900**. Mỗi tổ hợp chạy 34 bước bấm; kết quả: **34 OK, 0 lỗi** ở cả bốn (`shots/step9-<theme>-<cỡ>-log.txt`).
- Ảnh: `shots/step9-<theme>-<cỡ>-<số>-<tên>.png`, mười ảnh mỗi tổ hợp (40 ảnh). Các ảnh bước nhỏ đã duyệt trước đó (`b3-*` đến `b6-*`) giữ nguyên.

Các điều khiển đã bấm, ở cả bốn tổ hợp: Thu gọn (đóng rồi mở), Cài đặt, Workflow, chọn tab, ⋯ của tab, nút + của thanh tab, Vừa khung, +, -, đặt lại phần trăm, Xếp gọn, Hoàn tác, Làm lại, Ẩn hoạt động, Hiện hoạt động, + Thêm khối, Đóng ngăn, chọn khối, hai tab của Inspector (Thông tin, Trạng thái), Xóa khối rồi Hoàn tác, Chạy luồng, Dừng, Qua 1 nhịp, chuông.

## Bảng đối chiếu

| Bước | Mục spec | Chỗ chứng minh | Còn thiếu |
|------|----------|----------------|-----------|
| 1 | Thanh bên: logo, mục Workflow có vạch khi chọn, Cài đặt ở cuối | Ảnh `…-01-initial`, `…-04-settings`; test thanh bên trong `shell.rs`, `a11y.rs` (V39) | Không có |
| 1 | Nút Thu gọn: co thành cột biểu tượng, bấm lại thì mở, không đổi trang | Ảnh `…-02-sidebar-collapsed`; bấm hai lần ở cả bốn tổ hợp | Tên truy cập và gợi ý khi rê chuột chưa thử bằng chuột thật; việc "không lưu vào settings" chỉ dựa vào test |
| 2 | Thanh tab: tab, ⋯ (Đổi tên, Xóa), nút + (Tạo workflow, Nhập từ thư mục, danh sách) | Ảnh `…-07-tab-menu`, `…-08-add-menu`; test `Menu` trong `tabs.rs` | Chưa bấm Tạo workflow, Nhập, Đổi tên, Xóa đến cùng (hộp thoại, chọn thư mục); Esc đóng menu có bấm nhưng không chụp |
| 3 | Khối rộng 228, nhãn nhóm đúng màu, tên, cổng vào ra, công tắc | Ảnh `…-14-tidy`, `…-21-block-selected`; `BLOCK_WIDTH = 228` ở `canvas/geometry.rs:10`; test `v19_*` | Chưa thử: khối tắt (mờ 45%), khối lỗi (viền đỏ), tên dài bị cắt bằng dấu ba chấm |
| 4 | Dây gấp khúc, tránh khối, tam giác có số, màu xoay vòng; cổng vào vuông, ra tròn | Ảnh `…-14-tidy`, `…-21-block-selected`; `route_wire` ở `canvas/geometry.rs:526`; test `v20_*`, `v23_*`, `v24_*` | Chưa thử: kéo nối dây bằng chuột, rê chuột lên cổng, dây từ khối tắt nét đứt. Xem điểm 4 |
| 5 | Khung canvas: tiêu đề, thẻ "N khối · M dây nối" đếm thật | Ảnh `…-01-initial`; thẻ đổi "3 khối · 2 dây nối" thành "2 khối · 0 dây nối" khi Xóa khối rồi trở lại khi Hoàn tác | Không có |
| 5 | Thanh công cụ theo thứ tự mẫu; Hoàn tác, Làm lại tắt khi chưa có việc | Nhật ký ghi `Hoàn tác enabled=True/False`, `Làm lại enabled=…` đúng sau mỗi lần bấm; ở 1000 x 640 hàng tự xuống dòng | Không có |
| 5 | Ẩn hoạt động: ẩn Inspector, canvas chiếm hết chiều ngang | Nút đổi thành "Hiện hoạt động", bấm lại thì Inspector trở về | Không có |
| 5 | + Thêm khối: ngăn bốn nhóm màu nhóm | Ảnh `…-19-add-block-drawer` | Chưa thử kéo một loại khối thả vào canvas. Xem điểm 1 và 2 |
| 6 | Hàng tiêu đề: tên workflow, Chạy luồng (màu nhấn, tam giác), Dừng, Qua 1 nhịp, trạng thái | Ảnh `…-01-initial`, `…-22-running`; test H-01 đến H-04 (`run.rs:530-587`) | Dòng mô tả chỉ có test, 6 workflow mẫu không có mô tả nên chưa thấy trên ảnh thật |
| 6 | Nút theo engine: khi chạy thì Chạy luồng và Qua 1 nhịp tắt, Dừng bật, nhãn "Đang chạy"; Dừng thì quay lại | Nhật ký trạng thái từng nút trước và sau; ảnh `…-22-running` | Không có |
| 6 | Inspector là khung "Hoạt động khối" kèm tên workflow; chưa chọn thì dòng hướng dẫn | Ảnh `…-01-initial`; test H-05 (`inspector.rs:530`) | Không có |
| 6 | Chọn khối: chip nhóm màu nhóm, tên, tab Thông tin và Trạng thái, Xóa khối, ô Cấu hình | Ảnh `…-21-block-selected`, `…-21b-inspector-state`; test H-06 (`inspector.rs:553`) | Xem điểm 3 |
| 6 | Nhật ký kiểu terminal bằng dữ liệu thật | Test H-06 (`status.rs:511`); ảnh `b6-*-log` trên bước 6 | Ở lượt này nhật ký trống ("Chưa có sự kiện nào") vì workflow mẫu chờ nhập tay, chưa thấy nhật ký có sự kiện thật trong lượt này |
| 6 | Khoảng cách canvas và Inspector 12 px, hai khung cùng cao, Inspector tối đa một phần ba chiều ngang ở 1000 x 640 | Ảnh `…-1000x640-21-block-selected`; test H-07 (`a11y.rs:334`) | Không có |
| Chung | Hai theme, biến màu, không màu cứng | Ảnh sáng và tối ở bốn tổ hợp trông đúng; test H-07 | Xem điểm 5 |
| Chung | Test khóa G2 không bị sửa ngoài phạm vi PO cho phép | Các lần sửa test khóa ở #181 (v19_05, v19_07, v19_09), #185 (v20_03) và #195 (v39_01, v39_02, v30_03) đều có PO duyệt ghi trong thân thẻ | Không có |

## Cần PO quyết (chưa sửa, chưa mở thẻ)

1. **Ngăn "+ Thêm khối" ở 1000 x 640 chiếm khoảng hai phần ba chiều cao khung canvas**, canvas chỉ còn khoảng 90 px khi ngăn mở (ảnh `step9-dark-1000x640-19-add-block-drawer`). Đóng ngăn thì lại bình thường. Spec bước 5 chưa nói gì về chiều cao ngăn.
2. **Phím Esc không đóng ngăn "+ Thêm khối" và menu chuông**; Esc chỉ đóng menu tab và thoát Cài đặt. Hai chỗ này đều có nút hoặc bấm lại để đóng; chuông mở rồi bấm lại thì đóng.
3. **Theme sáng: ô "Tên hiển thị" và "Mã" của Inspector** có chữ xám trên nền xám, nhìn như ô bị tắt (ảnh `step9-light-1000x640-21-block-selected`); theme tối thì bình thường. Cần PO xem bằng mắt có chấp nhận không.
4. **"Vừa khung" tính theo khối, không tính đường dây vòng ngoài khối**: ở 1600 x 900, sau Vừa khung, mũi tên số 2 và đường dây của khối thứ ba bị cắt ở mép dưới khung (ảnh `step9-dark-1600x900-21-block-selected` và `step9-light-1600x900-21-block-selected`). Ở 1000 x 640 vừa sát mép nhưng còn thấy.
5. **Workflow mẫu trong `examples/` không có tọa độ khối**, mở ra thì ba khối chồng lên nhau và khung nhìn không tự vừa; phải bấm Vừa khung rồi Xếp gọn mới xem được. Đây là dữ liệu mẫu, không phải lỗi giao diện G2c, nhưng người dùng mở thử các mẫu sẽ thấy ngay.

## Chưa làm

- Chưa thử các thao tác cần hộp thoại hay chọn thư mục (Tạo, Nhập, Đổi tên, Xóa workflow).
- Chưa thử kéo thả bằng chuột (kéo khối, kéo dây, kéo loại khối từ ngăn, kéo thanh đổi độ rộng Inspector).
- Chưa thử khối tắt, khối lỗi, tên khối dài; chưa thử workflow có mô tả và nhật ký có sự kiện thật.
- Chưa chạy `cargo test --workspace` riêng cho lượt này, và `gh run list` không có lần chạy CI nào gắn đúng `98a3ce2`. Bằng chứng test gần nhất là CI xanh của PR #197 (445 test, `check`, `lint`, `scope`).
