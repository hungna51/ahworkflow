# Kế hoạch G18h: phần màn hình AHW

## 1. Cách làm

| Phần | Tệp |
|---|---|
| Đọc câu trả lời, dựng câu hỏi, so cũ và mới, phân trang | `crates/ahw-core/src/plugin_kho_du.rs` |
| Bảng dùng chung, khung bên phải, số bẻ, cách hỏi máy chủ | `crates/ahw-app/src/plugin_kho_bang.rs` |
| Đơn hoàn thành | `crates/ahw-app/src/plugin_kho_don.rs` |
| Tab, cột và bộ lọc vật liệu | `crates/ahw-app/src/plugin_kho.rs` |
| Giữ danh sách cũ khi nhận câu trả lời nhẹ | `crates/ahw-app/src/plugin_tab.rs` |

## 2. Cách nói chuyện với máy chủ

Lệnh tab `kho-tri-thuc` nhận `{"hoi":[{"khoa","cong_cu":"du-lieu"|"kho-don","args"}]}`, kèm `"lenh"` khi có thay đổi (chạy trước).
Trả về `{"view":"kho_tri_thuc","loi","xong","hoi":{khoa: kết quả}}`, không có gì khác.
Màn hình chỉ nêu các câu hỏi nó cần; câu hỏi đổi thì hỏi lại, lệnh khác đang chạy thì chờ.

## 3. Test

`crates/ahw-core/tests/g18h_kho_don.rs` (đọc, dựng yêu cầu, cũ và mới, phân trang, hình, nhóm tệp) và test trong hai tệp màn hình mới.
