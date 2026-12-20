# G16 đợt 1 (A7): kế hoạch cửa sổ đơn

Spec: `g16-spec/spec.md` điều 16 đến 20 (ngoài repo). Hợp đồng plugin: `docs/hop-dong-cua-so-don.md` của repo `ahw-plugin-teams` (PR 53).

## Cách làm

- **Dữ liệu thuần** ở `ahw-core/src/order_window.rs`: lệnh `tab cua-so-don <lenh>` (đổi từ lệnh `tab don`, như `che-do-xem-luu`), đọc `doc`, ô đã sửa (`OrderEdit`, chỉ gửi ô đã chạm, rỗng thành `null`), tệp đính kèm có hoàn tác 5 giây (`Files`), danh sách cửa sổ tối đa 8 (`Windows`), vị trí nhớ trong `order-windows.json` (`Places`), lịch tháng.
- `plugin_tab::run_json` và `form_of_groups`: chạy lệnh không phải màn hình và đọc `groups` bằng đúng bộ đọc form G13.
- **Giao diện** ở `ahw-app/src/order_view.rs` (vẽ theo trạng thái, một kiểu `Act` cho mọi thao tác) và `order_window.rs` (mở cửa sổ gốc bằng `DesktopContext::new_window`, thanh tiêu đề tự vẽ, trạng thái, gọi plugin, hỏi khi đóng).
- Bấm dòng bảng Đơn mở cửa sổ (`plugin_tab::Loaded`); lưu xong gửi sự kiện, bảng hỏi lại với đúng chế độ xem và bộ lọc (`OrdersScreen`). Thoát app khi còn đơn chưa lưu thì hỏi (`main.rs`).
- Bỏ banner và thanh đỏ của G13 ở `FormView` (điều 18.2). Test BG-20, BG-30 đổi theo; BG-31 không đổi.

## Không làm ở đợt này

Cột trò chuyện (A8: chỉ để chỗ 360 px), menu chuột phải "Edit"/"Xem" và Edit khi chọn một đơn (A6), sửa nhiều đơn (A6 dùng lại form).
