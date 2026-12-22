# Kế hoạch G18d: vật liệu tự lấy từ bảng FNAME DATA

Spec: [spec.md](spec.md). Mã: `ahw-ohta-ontology` (kho) và `ahworkflow` (màn hình), mỗi nơi nhánh `feat/vat-lieu-tu-bang`.

## Quyết định

- **Đọc bảng:** `https://docs.google.com/spreadsheets/d/<id>/gviz/tq?tqx=out:csv&sheet=catalog`. Đọc theo tên tab, không theo số tab, nên link trỏ vào tab nào cũng được. Không theo chuyển hướng: bảng bị đổi sang riêng tư thì Google chuyển sang trang đăng nhập, kho báo lỗi rõ.
- **Ô trống là dòng sai.** Google để trống ô có kiểu khác với phần lớn cột. Một dòng thiếu tên hoặc thiếu độ dày thì từ chối cả lần lấy, để không mất độ dày mà không ai biết. Cột `Loai` cũng bắt buộc, cùng lý do.
- **Cột `nguon` của `vat_lieu`:** thêm hai giá trị `bang` (theo bảng) và `bang_cu` (không còn trong bảng). Không đổi giản đồ.
- **Trạng thái** (lần thử cuối, lần được cuối, lỗi, dòng bỏ qua) nằm trong `meta`, khóa `bang_vat_lieu`, nên còn sau khi khởi động lại.
- **Xác nhận mất nhiều:** nút xác nhận gửi kèm số vật liệu mất mà người đã thấy. Bảng mất nhiều hơn số đó thì hỏi lại.
- **Hoàn tác:** ghi trong cùng giao dịch với mọi thay đổi khác nhưng không để lại điểm hoàn tác.
- **Lịch chạy:** một luồng trong `serve`, mỗi phút xem giờ thật. Không dùng ngủ 24 giờ vì máy ngủ đông sẽ lệch.

## Việc

1. Kho: `tri_thuc/bang.rs` (đọc, kiểm, so, ghi, lịch), `tu-vung cap-nhat-bang`, khóa sửa loại và độ dày, cài đặt `bang_vat_lieu`, README. Test `kt_bang.rs` (KT-D1 đến KT-D14).
2. App: dòng nguồn, nút "Cập nhật từ bảng", nhãn, khóa ô. Test trong `g18c_kho_tri_thuc.rs` và `plugin_kho.rs` (KT-D15).
3. Bấm thử hai nền và 375px, mở hai PR.
