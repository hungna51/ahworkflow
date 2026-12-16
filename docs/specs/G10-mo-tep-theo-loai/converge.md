# G10: Converge (bước 9)

Trạng thái: **mã nguồn B1 (#479, PR #495) và B2 (#480, PR #503) đã qua kiểm tra tự động và kiểm chứng bố cục hai theme/375 px qua Playwright; còn phần bấm tay trực tiếp trên cửa sổ WebView2 với hộp thoại `.exe` thật (`FL-G10-M1`..`M4`) cần PO bấm xác nhận trên bản dựng desktop.**

## Cách làm

- **Test tự động:** chạy `node tools/app-css/build.mjs --check`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -j 4 -- -D warnings`, và `cargo test --workspace -j 4` (với `NO_PROXY=127.0.0.1,localhost`). Kết quả sau sửa cuối ở B2: toàn bộ **534/534 test của `ahw-app`** (gồm `FL-G10-01`..`02`, `04`..`29`, `31`..`32`) và toàn bộ test tích hợp `ahw-core` (gồm `fl_g10_settings`: `FL-G10-03`, `FL-G10-30`) đều xanh. Chỉ sửa phần đếm/so mục menu của tệp (`2` -> `3` mục) trong `g6c_c1`, `g6c_c2`, `g6c_c8` đúng ngoại lệ PO đã duyệt ở bước 2.
- **Kiểm chứng bố cục hai theme & 375 px:** kết xuất HTML thật từ `SettingsFrame` (`Page::Files`) và `DockView` (`plan.dxf` đang mở trong chế độ chia đôi kèm luật `.dxf`) cùng `crates/ahw-app/assets/app.css`, chụp qua Edge headless (Playwright) ở `1000x640` và `375x700` cho cả `dark` và `light` (`shots/g10-*.png`). Tất cả 8 ảnh đo được `rootOverflow: false` và `elOverflow: false` (`settings-files`: `341/341` ở 375 px, `694/694` ở 1000 px; `dock-preview`: `374/374` ở 375 px, `999/999` ở 1000 px). Đường dẫn dài cắt gọn bằng `truncate` với đầy đủ đường dẫn trong thuộc tính `title`.

## Đối chiếu từng nhóm yêu cầu của spec

| Mục spec | Chứng minh | Còn thiếu |
|---|---|---|
| 1–12 Trang Cài đặt `"Files"`, chuẩn hóa/kiểm tra đuôi & `.exe`, lưu chịu lỗi vào `SettingsStore` và cập nhật nóng | `FL-G10-01`..`FL-G10-15`, `FL-G10-17` (`fl_g10_settings.rs`, `files_open.rs`, `files_dock.rs`); ảnh `g10-settings-files-{dark,light}-{1000,375}.png` | Bấm hộp thoại OS `rfd` thật và tắt mở lại `ahw-app.exe` trên máy (`FL-G10-M1`) |
| 13–21, 33–38 Khung Files dùng luật mở: xem nhanh, nút `"Mở bằng <app>"` cạnh nút mặc định cho `Other`/`Binary`/`ImageTooBig`, menu chuột phải 3 mục, mở từ module/Mở nhanh, bấm đúp & `Ctrl+Enter` | `FL-G10-16`, `18`..`25`, `g6c_c1`, `g6c_c2`, `g6c_c8` (`files_menu.rs`, `files_model.rs`, `files_dock.rs`); ảnh `g10-dock-preview-{dark,light}-{1000,375}.png` | Bấm đúp chuột / `Ctrl+Enter` / chọn menu trực tiếp trong WebView2 để mở Notepad thật (`FL-G10-M2`, `M3`) |
| 22–25, 39, 42 Báo lỗi thiếu `.exe`, lỗi khởi chạy, tệp đã xóa, giữ đường mặc định im lặng, đọc `settings.json` hỏng không làm mất cấu hình | `FL-G10-03`, `FL-G10-26`, `FL-G10-27`, `FL-G10-28` | Không |
| 26–29 Giới hạn an toàn: chỉ đọc trong gốc, chặn `OutsideLink`/thoát gốc, trợ lý/plugin không đọc/sửa `file_open_rules`, không tự mở ngoài khi mở app/khôi phục/bấm 1 lần | `FL-G10-29`, `FL-G10-30`, `FL-G10-31` | Không |
| 30–32, N1–N3 Trợ năng, 2 theme & 375 px, `strings.rs` không chứa `"khối"`, truyền tham số nguyên văn không qua `cmd.exe` và không chặn UI | `FL-G10-05`, `FL-G10-14`, `FL-G10-15`, `FL-G10-32`, `g6a_01`; đo tràn ngang Playwright (`rootOverflow: false`, `elOverflow: false`) | Bấm Tab tay kiểm focus ring trong cửa sổ WebView2 thật (`FL-G10-M4`) |

## Chưa kiểm trực tiếp trên cửa sổ app thật

- Chưa mở giao diện `ahw-app.exe` để bấm hộp chọn `.exe` của Windows (`rfd`), bấm đúp / `Ctrl+Enter` phóng chương trình ngoài thật (`notepad.exe`) và khởi động lại app (`FL-G10-M1`..`M4`), vì lượt chạy này kiểm chứng bằng test tự động (cộng `SystemRunner` spawn tiến trình `.exe` thật qua `CreateProcess` trong `fl_g10_05`) và chụp Playwright từ HTML SSR + `app.css`.
