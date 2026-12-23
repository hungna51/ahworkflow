# G19 đợt 3: kế hoạch

Theo `spec.md` phần 4 và điều 65.

## Luật an toàn

1. **Một cổng gửi.** `ahw_core::donai::gate` quyết gửi ngay hay chờ duyệt. Chỉ `donai::outbox` tạo được `Permit`, mà `Sender::send` bắt buộc có `Permit`: không chỗ nào khác gọi gửi được, bắt ngay lúc biên dịch.
2. **Độ khó do app đọc** ngay lúc gửi, không lấy từ lời model. Đọc không được, để trống hay lạ thì coi là mức 5.
3. **Công tắc "Tự nhận và gửi đơn"** mặc định tắt: tắt thì mọi lần gửi chờ duyệt và không tự nhận việc.
4. **Không gửi trùng.** Mỗi lần gửi ghi vào `outbox.json` trước khi gửi. Cùng đơn, cùng việc, cùng nội dung thì không gửi lại. Không rõ kết quả (lỗi mạng, app tắt giữa chừng) thì đọc lại luồng tin; không thấy thì chờ người bấm, không tự gửi lại.
5. **Phiên đơn không đi vòng được cổng.** `claude::guard::check_order` từ chối hẳn: chạy `teams-plugin`, gọi mạng để gửi, công cụ MCP gửi hay xóa. Tiến trình Claude Code của phiên đơn được trỏ kho đăng nhập của plugin vào thư mục trống. Phiên đơn không có công cụ workflow của AHW.
6. **Người gửi** là tài khoản AI trong cài đặt của plugin, app tự đặt.
7. Thẻ "PO duyệt" là bản ghi trong `outbox.json`, không hết hạn.

Đây là các lớp chặn lỗi; một phiên cố ý phá bằng mã tự viết vẫn có thể đi vòng, vì nó chạy lệnh được trên máy.

## Phạm vi của "mọi lần gửi"

Cổng này áp cho việc **AI** gửi (phiên đơn và Điều phối). Người tự gửi ở cửa sổ đơn, thẻ chi tiết, sửa hàng loạt, và các luật tự động người dùng đã đặt vẫn như cũ.

## Việc

1. Lõi (PR 3a): `ahw-core/src/donai/{mod,outbox,intake,board}.rs`, `check_order`. Test `crates/ahw-core/tests/g19_don.rs` (G19-71 đến G19-84). Soát riêng trước khi gộp.
2. Giao diện và nối plugin (PR 3b): thẻ AI của cửa sổ đơn thành khung chat (bỏ phần chạy workflow trong thẻ đó), công cụ của phiên đơn (đọc tin, gửi check, nộp, hỏi), theo dõi tin tag, Người triển khai = AI, thẻ duyệt, chat Điều phối ghim, bảng tình trạng, dòng chuông người lạ, trang Cài đặt, giữ ấm đơn chờ check. Plugin giả để test.

## PR 3b phần 1: nối plugin, phiên đơn, thẻ AI

### Lõi (`ahw-core/src/donai/`)

- `order.rs`: một đơn là `(plugin, nguồn, id)`; khóa của đơn trong sổ gửi là mảng JSON của ba chữ đó. Tệp của đơn ở `<data>/don/<plugin>/<nguồn>/<id>/`. Cuộc chat ở `<data>/donai/chats/<plugin>/<nguồn>/<id>/`, ngoài lịch sử của trợ lý chính, và chỉ bộ chạy phiên đơn mở nó (luôn có `Agent::with_order`).
- `settings.rs`: `<data>/donai/settings.json`. Công tắc mặc định tắt; thiếu hoặc hỏng thì coi là tắt. Trạng thái ghi khi gửi check và khi nộp, người phụ trách, bảng quyền theo độ khó.
- `teams.rs`: `Sender` thật, chạy plugin qua trait `PluginRun`. Tài khoản gửi là tài khoản AI của plugin (`tab tai-khoan ai`); chưa đặt, hoặc plugin chưa biết gửi một lần (`mot_lan`), thì từ chối gửi. Lỗi rõ là chưa gửi → `Refused`; mọi lỗi khác → `Unknown`. `was_sent` trả lỗi khi không đọc được cả chuỗi tin, so giờ lệch được 10 phút. Gửi xong mới ghi cột và đính tệp; lỗi ở hai bước này chỉ cảnh báo, không gửi lại tin.
- `tools.rs`: công cụ của phiên đơn (`doc_don`, `doc_chuoi`, `gui_check`, `nop_bai`, và chính sách của `ask_user`). Đơn, cột và người được tag do app đặt. Tệp gửi phải nằm trong thư mục đơn. Trong một lượt, lần gửi thứ hai cùng loại phải chờ PO. Thẻ chờ mới thay thẻ chờ cũ cùng loại. Quá 3 vòng sửa thì không gửi nữa.
- Hỏi người phụ trách là một loại gửi mới (`SendKind::Question`), đi qua cùng cổng với quyền của gửi check; hình được khoanh hẳn vào ảnh.

### Plugin Teams (repo `ahw-plugin-teams`)

Cần sửa: khi Teams trả 5xx lúc tạo chuỗi, plugin đăng tin lần hai dạng link. Thêm tham số `mot_lan` cho `gui-tin` (không đăng lần hai sau 5xx) và lệnh đọc `tab tai-khoan ai`.

### Giao diện

Thẻ AI của cửa sổ đơn thành khung chat của phiên: dòng thời gian, thẻ câu hỏi (nút gửi người phụ trách), thẻ xin phép, thẻ duyệt gửi, hàng đợi, ô nhập; nút **Làm đơn** khi chưa có phiên. Cửa sổ hẹp dưới 1000px mở thẻ bằng nút trên thanh tiêu đề. Một `Board` cho cả app.

Test: `crates/ahw-core/tests/g19_phien.rs` (G19-85 đến G19-99), `crates/ahw-app/src/order_ai/tests.rs` (G19-100 đến G19-106).

Thêm khi làm: lần gửi đi được cũng bỏ thẻ chờ cũ cùng loại; thẻ AI báo ngay khi mở nếu thiếu Claude Code hoặc skill.

Chạy thử không cần Teams: `tools/fake-teams/` (plugin giả) và chữ `lamdon` của `tools/fake-claude`.
