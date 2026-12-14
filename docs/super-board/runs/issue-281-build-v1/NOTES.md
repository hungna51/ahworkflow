# Builder evidence, issue #281 (G5a T6: trang Nhật ký thao tác)

Bản debug thật, hồ sơ riêng (`USERPROFILE` đổi, `AHW_SECRETS=memory`), cửa sổ 1000 x 680 ngoài = 1000 x 640 trong (nhỏ nhất app cho phép; 375 x 700 không dựng được vì `window.rs` đặt `MIN_WIDTH` 1000).
Điều khiển bằng Windows UI Automation và chuột (`uia-act.ps1` dùng `uia-driver.ps1` của QA #279).

- `dark-1000x640-actions.png`, `light-1000x640-actions.png`: bảng nhật ký, mới nhất trên cùng, giờ theo `Display`, dòng lỗi có chữ đỏ
- `dark-filter-assistant.png`: lọc "Ai làm" = Trợ lý
- `dark-1000x640-empty.png`: nhật ký rỗng, ghi "Chưa có thao tác nào."
- `light-after-undo.png`: sau khi bấm "Hoàn tác việc này" ở dòng `move_block` của `1-chain` (canvas mở): thêm dòng `undo`, mọi nút hoàn tác tắt

Lệch so với mẫu: không có mẫu riêng cho trang này. Ở 1000 x 640 vùng nội dung chỉ rộng khoảng 490 px nên cột "Hoàn tác việc này" nằm ngoài, phải cuộn ngang trong bảng; thanh cuộn của bảng là kiểu sáng mặc định ở theme tối (app chưa đặt `color-scheme` cho `.theme-dark`).
