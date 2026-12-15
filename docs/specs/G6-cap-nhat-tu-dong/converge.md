# Converge G6 (bước 9), cập nhật 2026-12-15

Trạng thái: **chưa xong.** Code T1 đến T7 đã viết; còn kiểm tay trên app thật và phát hành thử (T8 phần chạy app, T9).

| Mục spec | Chỗ code/test chứng minh | Còn thiếu gì |
|---|---|---|
| Hiện số phiên bản (A1) | `UpdatePage`, U-01, U-22 | nhìn thật trong app |
| So phiên bản đúng (A2) | `is_newer`, U-02 | không |
| Lỗi mạng/JSON không ồn ào (A3) | `check`, `Updater::find`, U-03, U-04, U-11 | không |
| Sai băm/chữ ký không chạy (A4) | `verify`, `DownloadJob::run`, U-05, U-06, U-14 | thử với khóa thật (cần PO) |
| Có workflow chạy thì không tự khởi động lại (A5) | `Updater::install`, U-12 | thử tay với workflow thật; xem rủi ro bên dưới |
| Tắt tự kiểm thì không có yêu cầu mạng (A6) | `Updater::on_start`, U-09 | không |
| Tag lệch thì workflow thất bại (A7) | `check-tag.mjs`, U-19, `release.yml` | chạy thật ở T9 |
| Cập nhật thật `0.1.0` lên `0.1.1` (A8) | `install_command` (U-07), `release.yml` | T9: cần khóa, Environment, hai lần Approve |
| Giao diện hai theme, cửa sổ hẹp (A9) | U-17, U-18, `app.css` không đổi (`--check` sạch) | nhìn thật dark/light và 375 px |
| Tag không thuộc `main` thì thất bại (A10) | `check-tag.mjs`, U-20 | không |
| Báo bản mới bằng chuông, một lần mỗi phiên bản | `Updater::find`, U-10, `Row::info` | nhìn thật chuông |
| Ghi chú phát hành là tiêu đề PR | `make-latest-json.mjs`, U-21 | không |

## Chưa kiểm được (cần người hoặc cần khóa)

- **S4 vẫn chưa kết luận, và lần thử trước sai cách.** App chỉ cho chạy một bản (`instance.rs`): lần thử cài trong spike thoát ngay vì máy đang có sẵn một AHWorkflow chạy, không phải vì cài đè thất bại. Cần đóng AHWorkflow đang chạy rồi thử lại.
- **Cập nhật khi có workflow đang chạy:** hiện đi qua hộp "Dừng và thoát", app thoát mà chưa cài; người dùng bấm "Cập nhật" lần nữa ở lần mở sau. Spec nói "dùng đường Dừng và thoát", chưa nói rõ có tự cài tiếp không; xem lại với PO nếu muốn cài ngay sau khi dừng.
- **`UPDATE_PUBKEY` còn rỗng** cho tới khi PO sinh khóa (việc a); rỗng thì mọi bản tải về bị từ chối.
- **Tên sản phẩm của trình cài là "AhwApp"** (spikes.md); cần template NSIS riêng nếu muốn "AHWorkflow".
- **Chưa chạy `release.yml` lần nào.** YAML đã parse đúng; kiểm bằng T9.
