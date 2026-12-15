# Spike G6 (T0), kết quả 2026-12-15

Máy: Windows 11, `dx` 0.7.11 (app dùng Dioxus 0.7.10, `dx` báo "dx and dioxus versions are incompatible" nhưng vẫn build; CI nên cài `dx` đúng 0.7.10). Cài thử vào `D:\dev\ahw-spike-install` rồi gỡ sạch.

## S1: `dx bundle` ra `setup.exe`: ĐẠT, có hai lưu ý
- Lệnh: `dx bundle --release --platform windows --package-types nsis -p ahw-app` (build lạnh khoảng 9 phút, đóng gói lại khoảng 13 giây).
- Ra `target\dx\ahw-app\bundle\windows\nsis\AhwApp_<ver>_x64-setup.exe`. Cần `Dioxus.toml` có `identifier`, `publisher` (đã thêm ở `crates/ahw-app/Dioxus.toml`).
- Khóa đọc được: `[bundle.windows] webview_install_mode`, `[bundle.windows.nsis] install_mode`, `start_menu_folder`. Mặc định nhúng bộ cài WebView2 offline làm file 259 MB; đặt `DownloadBootstrapper` thì còn 9,8 MB.
- **Lưu ý 1:** tên sản phẩm luôn là `AhwApp` (lấy từ tên crate); thử `[application] name`, `[bundle] name/title/product_name`, `[bundle.windows] name/product_name` đều không đổi. Muốn "AHWorkflow" phải dùng `template` NSIS riêng (khóa `template` của `NsisSettings`), chưa thử.
- **Lưu ý 2:** mẫu NSIS của `dx` không có cờ tự mở lại app, không kiểm app đang chạy.

## S2: cài im lặng: ĐẠT; mở lại app: CẦN LÀM RIÊNG
- `setup.exe /S /D=<thư mục>` cài theo người dùng, không hỏi quyền quản trị, thoát mã 0 sau khoảng 9 giây. Tạo `ahw-app.exe`, `uninstall.exe`, khóa HKCU `...\Uninstall\com.ahworkflow.app`, thư mục Start Menu và lối tắt Desktop. Gỡ bằng `uninstall.exe /S` sạch hết.
- Cờ `/S` đúng như U-07 đoán, không phải sửa test.
- Mẫu không có `/R`: app phải được mở lại bằng một tiến trình tách rời (ví dụ PowerShell `Start-Process -Wait setup.exe /S` rồi `Start-Process ahw-app.exe`). Chưa thử.

## S3: ký minisign: ĐẠT
- Công cụ: `cargo install rsign2 --locked` (bản 0.7.0).
- **Phải dùng `-E` (Ed25519).** Mặc định `rsign` sinh khóa SLH-DSA mà `minisign-verify` 0.3 không đọc được.
- Sinh khóa: `rsign generate -E -W -p pub.key -s sec.key` (`-W` không mật khẩu). Ký: `rsign sign setup.exe -s sec.key -p pub.key -W -x setup.exe.minisig -t "AHWorkflow 0.1.0"`.
- Khóa công khai cho app là dòng thứ hai của `pub.key` (`PublicKey::from_base64`). `minisign-verify` xác nhận chữ ký đúng và từ chối file bị đổi một byte.

## S4: cài đè khi app đang chạy: CHƯA KẾT LUẬN
- Lần thử: app cài thử thoát ngay sau khi mở (`HasExited` đúng sau 6 giây, có thể do chạy với dữ liệu thử hoặc thoát vì lý do khác), nên không có lúc nào "app đang chạy khi cài". Cài lần hai thoát mã 0.
- Cần thử lại: mở app thật, giữ nguyên cửa sổ, rồi chạy `setup.exe /S` và xem có lỗi ghi đè `ahw-app.exe` không. Trong plan app tự thoát trước khi cài nên rủi ro thấp, nhưng cần xác nhận.
