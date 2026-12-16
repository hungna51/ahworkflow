# G10: hội tụ (bước 9)

Trạng thái: **chưa bấm thử trên ứng dụng thật.** Ngày soát: 2026-12-16. Bản soát: `feat/g10-b2` (PR #501, dựng trên `staging` sau B1 #495). Phần dưới đối chiếu spec với test đã chạy xanh; mọi dòng `FL-G10-M1` đến `FL-G10-M4` và ba ô "theme sáng, theme tối, cửa sổ 375 px" còn nợ.

## Đã chạy

- `cargo test -j 4 -p ahw-app`: 538 passed (bin) cùng 3 + 1 test tích hợp, 0 failed.
- `cargo test -j 4 -p ahw-core --test fl_g10_settings --test fl_g10_tools`: 3 passed.
- Không chạy `cargo test --workspace` (máy thiếu RAM).

## Bảng đối chiếu

| Điều spec | Chỗ chứng minh | Còn thiếu |
|---|---|---|
| 1, 9 (trang Cài đặt "Files", trạng thái rỗng) | `FL-G10-06`, `FL-G10-08` trong `files_open.rs` | Chưa nhìn bằng mắt (`FL-G10-M1`) |
| 2, 6, 30 (thêm luật, kiểm `.exe`, lỗi tại ô) | `FL-G10-04`, `07`, `14` | Chưa chạy hộp chọn `.exe` thật |
| 3, 4, 41, 18, 19 (chuẩn hóa đuôi) | `FL-G10-01`, `02` | không |
| 5, 7, 8, 10, 11, 25, 26 (trùng đuôi, đổi, xóa, lưu luật) | `FL-G10-03`, `09`, `10`, `11`, `12`, `13` | Chưa tắt mở lại app thật (`FL-G10-M1`) |
| 12 (đổi luật thì tab cập nhật) | `FL-G10-17`: nút theo `rules` ở lượt vẽ kế | `FilesDock` đọc `SettingsStore` ở mỗi lần vẽ; chưa kiểm là dock có vẽ lại ngay khi đang mở tab và Cài đặt đổi (hai trang khác nhau, thường mở lại dock khi quay về) |
| 13, 34, 35 (bấm một lần chỉ ra tab; bấm đúp chạy 1 lần, một tab) | `FL-G10-22` (model, `double_click_cmd`) | **Rủi ro chưa kiểm:** ở chế độ không chia đôi, bấm một lần chọn tab và ẩn cây, nên lần bấm thứ hai của bấm đúp có thể rơi vào ô xem nhanh, không tới dòng tệp (spec đã ghi điểm này ở mục 18). Cần `FL-G10-M2` |
| 14, 15, 17 (nút trên tab mọi loại `Body`) | `FL-G10-16` | Chưa nhìn bằng mắt |
| 16, N2, N3 (đối số nguyên văn, không qua shell) | `FL-G10-05`, `18` | không |
| 20 (mục menu thứ 3) | `FL-G10-19`, `20`; sửa ba test khóa `g6c_c1`, `g6c_c2`, `g6c_c8` theo ngoại lệ PO | không |
| 21 (tệp từ module, tab plugin, Mở nhanh) | `FL-G10-21` (model: `open_path`, `open_ref`) | Chưa mở từ nút thật (`FL-G10-M3`) |
| 22, 39, 23, 24, 42 (thiếu `.exe`, lỗi `spawn`, mất tệp) | `FL-G10-26`, `27`, `28` | Chưa thử với `.exe` bị xóa thật |
| 26, 27 (không ghi đĩa; đường dẫn ra ngoài gốc bị từ chối) | `FL-G10-29` (có thử liên kết nếu hệ thống cho tạo) | Trên máy không có quyền tạo liên kết, phần liên kết trong test tự bỏ qua |
| 28 (trợ lý, plugin không đụng luật) | `FL-G10-30` | không |
| 29, N5, 36, P1, 37, 40, P4, 38, P3, N1 (chỉ 4 đường chạy chương trình) | `FL-G10-23`, `24`, `25`, `31` | Chưa thử phím thật (`Ctrl+Enter` trong WebView) |
| 31 (theme sáng/tối, 375 px) | `FL-G10-10`, `15` (chuỗi lớp, biến theme) | **Chưa bấm thử** (`FL-G10-M4`) |
| 32 (tên truy cập, `module` không `khối`) | `FL-G10-14`, `32` | Chưa thử bàn phím thật |

## Việc còn nợ để đóng G10

1. Chạy `ahw-app` thật trong hồ sơ riêng (`USERPROFILE` sang thư mục tạm), làm `FL-G10-M1` đến `FL-G10-M4` ở theme sáng, theme tối và 375 px, lưu ảnh vào `shots/`.
2. Quyết cách làm cho bấm đúp ở chế độ không chia đôi nếu `FL-G10-M2` cho thấy cây bị ẩn sau lần bấm đầu.
