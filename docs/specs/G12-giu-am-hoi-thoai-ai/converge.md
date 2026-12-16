# G12: converge (bước 9)

Ngày 16/12/2026. So mã của năm PR (#494, #497, #498, #500 và PR này) với `spec.md`. Cột "Chứng minh" là test; "Còn thiếu" ghi thật.

## Chưa bấm thử trên ứng dụng (bước 9 phần tay)

Phiên làm việc này không có công cụ chụp màn hình và bấm vào ứng dụng desktop (WebView2), nên **chưa bấm thử** và không có ảnh:
- hai theme (sáng, tối) và cửa sổ 375 px cho bảng thuộc tính `ai`, hộp xác nhận xóa, tab Chi phí, trang Models, ô cài đặt (KH-M1, KH-M2, KH-M4, KH-M6 tay);
- `ahw conversations` trên dữ liệu thử `D:\dev\ahw-test` (KH-M5); lệnh đã được test bằng tiến trình thật ở KH-80.
- KH-M3 và KH-M7 PO đã bỏ.

Thay vào đó có test dựng HTML (SSR) kiểm chữ, thứ tự điều khiển, tên truy cập, `min`/`max`/`disabled` (KH-78, 81, 83 đến 85, 87, 88). Test dựng HTML không thấy được bố cục, cuộn ngang hay vòng focus: những điều đó **chưa kiểm**.

## Bảng

| Điều | Chứng minh | Còn thiếu |
|---|---|---|
| 1 đến 5 (bật, khóa, giờ, phạm vi) | KH-01 đến KH-05 | Không |
| 6 đến 11 (vòng đời, thử lại) | KH-06 đến KH-11 | Không |
| 12 (xóa hết hạn) | KH-10, KH-12, KH-65 | Không |
| 13, 56 (đổi model, công cụ) | KH-13 | Không |
| 14 (không chạy cùng lúc) | KH-14, KH-15 | Không |
| 15 đến 17 (tóm tắt, dung lượng) | KH-16 đến KH-18, KH-38 | Lời nhắc tóm tắt chưa thử với model thật |
| 18, 19, 20 | KH-19 đến KH-21 | Không |
| 21 đến 23 (đĩa, bí mật, ghi nguyên tử) | KH-05, KH-22, KH-23 | KH-22 quét thư mục dữ liệu trừ dữ liệu đầu vào của job (ghi ở đầu `kh22_keep_secret.rs`) |
| 24 đến 29 (đệm, chi phí) | KH-26 đến KH-39 | Chưa thử với API thật (N11) |
| 30 đến 39 (giữ ấm) | KH-40 đến KH-61, KH-66 | KH-66: chưa kiểm hộp lỗi hiện ra khi nhập sai (chỉ kiểm hàm đọc số) |
| 40 đến 43 (`cli`) | KH-67 đến KH-73 | "CLI không còn phiên" nhận bằng: thoát lỗi, không in gì; CLI thật có thể báo khác |
| 44 (ping `cli`) | KH-75, KH-86 | `--fork-session` có làm mới đệm không: chưa đo (PO bỏ); lưới an toàn là dừng sau một ping trượt |
| 45 (ô trên giao diện) | KH-81 | Sáu ô dùng form chung, ô khóa nằm cuối; chưa bấm thử |
| 46, 47 (danh sách, hộp xóa, gợi ý) | KH-79, KH-82, KH-83, KH-85 | Hộp xác nhận chỉ kiểm bằng máy trạng thái `Asking` và HTML, chưa bấm |
| 48 (lệnh chung) | KH-79, KH-80 | `Command::ListConversations` và `DeleteConversation` làm thành hàm `command::list_conversations` và `delete_conversation` (như `add_model`), không thêm vào `enum Command` của `Editor` |
| 49 (truy cập, theme, 375 px) | KH-87, KH-88 | Theme và 375 px chưa nhìn bằng mắt |
| 50, 51 (hòa vốn, trần 0) | KH-47, KH-48, KH-62 | Giá đệm chưa khai thì trần hòa vốn bằng 0, không ping (ghi ở PR B3) |
| 52 đến 54 (module Kết thúc hội thoại) | KH-76 đến KH-78 | `register_end_conversation` đứng riêng, gọi ở mọi chỗ gọi `register_ai`, không nằm trong `register_ai` |
| 55 | KH-24, KH-71 | Điều 55 hở khi J1 chạy lại sau khi J2 đã lưu (bản soát PR 494) |
| 57 (ping không thinking) | KH-63 | Anthropic gửi `thinking` khi `reasoning_enabled`: thêm mới, cần PO xác nhận |

| N | Chứng minh | Còn thiếu |
|---|---|---|
| N1 | `cargo test -j 4 --workspace` trên commit cuối của B5: 1357 qua, 0 hỏng (`ln05_log` hỏng một lần khi máy bận, qua ở lần chạy sau; không chạm mã G12) | Không |
| N2 | KH-01, KH-02, KH-28, KH-74 | Không |
| N3, N5 | KH-40 | Không |
| N4 | KH-35 | Không |
| N6, N9 | KH-45, KH-64 | KH-64: dấu chờ giữ từng byte; chưa dựng job thật chờ `wait75` và dòng `resume` |
| N7 | KH-26 | Không |
| N8 | KH-22, KH-61 | Không |
| N10 | KH-39 | Không |
| N11 | Mọi test dùng model giả; KH-89 quét địa chỉ | Không |
| N12 | KH-89 | Không |

## Việc còn lại
- Bấm thử trên ứng dụng thật theo bảng "Tay" của `tests.md`.
- Soát: `sweep` đọc trọn tệp; `.json.tmp` sót; điều 55 khi J1 chạy lại.
