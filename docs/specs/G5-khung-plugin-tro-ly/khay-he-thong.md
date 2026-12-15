# Khay hệ thống: nút X chỉ ẩn, "Thoát" ở khay mới tắt hẳn

Trạng thái: PO yêu cầu và chốt ba điểm ngày 2026-12-15 (xem "Đã chốt"). Làm một lượt, ghi cả spec, test và kết quả chạy tay ở đây.

## Vấn đề

Nút "Đóng cửa sổ" tự vẽ trong app chỉ ẩn cửa sổ (chế độ `WindowHides`), còn Alt+F4 thì tắt hẳn. Không có icon nào ở khay hệ thống, nên người dùng thấy app "tắt rồi mà vẫn chạy ngầm" và không có cách nào tắt hẳn ngoài Task Manager.

## Hành vi mới (giống app Claude)

- Icon logo AH hiện ở khay hệ thống (cạnh đồng hồ) khi app chạy.
- Nút X, Alt+F4, đóng từ thanh tác vụ: chỉ **ẩn** cửa sổ xuống khay. App và workflow vẫn chạy.
- Chuột trái (hoặc bấm đúp) vào icon: hiện lại cửa sổ. Mở app lần hai cũng hiện lại cửa sổ đang ẩn (như trước).
- Chuột phải vào icon: menu có "Mở AHWorkflow" và "Thoát".
- "Thoát" khi không có workflow chạy: tắt hẳn ngay.
- "Thoát" khi có workflow đang chạy: hiện cửa sổ và hộp hỏi "Thoát AHWorkflow? Đang có workflow chạy..." với "Hủy" và "Dừng và thoát". "Dừng và thoát" dừng gọn các workflow (tối đa 5 giây, hiện "Đang dừng..."), job dở chạy tiếp khi mở lại, rồi tắt hẳn (V38 giữ nguyên).
- Vị trí cửa sổ được lưu mỗi khi đóng xuống khay và khi thoát.

## Đã chốt (PO, 2026-12-15)

1. Nút X và Alt+F4: ẩn xuống khay.
2. Chuột trái mở cửa sổ, chuột phải ra menu.
3. Thoát khi đang có workflow chạy: hỏi xác nhận trước, rồi dừng gọn.

## Test

| Mã | Kiểm | Nơi |
|----|------|-----|
| TR-01 | Menu khay có "Mở" và "Thoát", id lạ bị bỏ qua | `tray.rs::tray01_*` |
| TR-02 | Chữ của khay và hộp hỏi có trong bảng chuỗi | `tray.rs::tray02_*` |
| TR-03 | Test khóa V38 của lõi (`Shutdown::begin`, hết giờ 5 giây) vẫn xanh, không sửa | `ahw-core/tests/v38_*` |

Phần cửa sổ thật không test tự động được; xem chạy tay.

## Chạy tay trên app thật (2026-12-15, Windows 11, bản debug, dữ liệu tạm)

Ảnh: `shots/khay-menu-khay.png`, `shots/khay-hoi-thoat.png`.

- Bấm nút "Đóng cửa sổ": tiến trình còn, cửa sổ ẩn, icon AH có ở khay.
- Chuột phải vào icon: menu "Mở AHWorkflow", "Thoát".
- "Thoát" khi rảnh: tiến trình thoát trong dưới 2 giây.
- "Thoát" khi workflow `mau` đang chạy: hiện hộp hỏi; "Dừng và thoát": thoát hẳn trong dưới 2 giây, không còn WebView2 con.

## Chưa làm

- "Mở AHWorkflow" trong menu và chuột trái vào icon chưa bấm tay (cùng đường đi với menu, có test id). Bản mở lần hai (`instance.rs`) đã có từ trước.
- Cách đóng khay chỉ thử trên Windows 11, màn hình 1080p, 100% tỉ lệ.
