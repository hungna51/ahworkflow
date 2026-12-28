# G28 đợt 1: so mã với spec

Ngày: 28/12/2026. Nhánh `feat/g28-lich` của `hungna51/ahworkflow`.

| Điều trong spec | Chỗ làm | Chứng minh |
|---|---|---|
| 1, 2, 3 | `calendar.rs`, tab `View::Calendar` | `g28_3_…`, `g28_1_the_calendar_page_…` |
| 4, 5 | `Status`, dòng `AI` | `g28_5_…` |
| 6, 7 | `Hours`, `Holiday`, nút Giờ làm | `g28_7_…` |
| 8, 9 | `booked`, `days_of`, `plan` | `g28_8_…`, `g28_9_…` |
| 10, 11 | `totals` | `g28_11_…`, `g28_13_…` |
| 12, 13 | `CalendarPage`, `Side` | `g28_14_…` |
| 14 tới 19 | `views::Board`, `Act::Assign` | `g28_14_…`, `g28_17_…` |
| 20, 21 | `views::Meetings` | `g28_22_…` |
| 22 | `views::Month` | `g28_22_…` |
| 23 tới 28 | `views::Staff`, `LeaveForm`, `RemovePerson` | `g28_25_…` tới `g28_28_…` |
| 29 | `alerts` | `g28_29_…` |
| 30 | `Desk::undo` | `g28_30_…` |
| 40 tới 44 | `lich.css`, `lich.js` | Thử trên app, mục dưới |
| 45, 46, bảng mục 7 | `assistant/app/calendar.rs`, `viec.rs` | `g28_7_the_assistant_…`, `g28_45_…` |
| 47, 48 | `load`, `change`, `write_atomic` | `g28_3_…`, `g28_48_…` |
| 49 | Test dùng tên giả | |
| Mục 5, 5b | Đợt 2, đợt 3 | Chưa làm |

## Thử trên app thật (bản release, dữ liệu giả, sự kiện chuột thật qua cổng điều khiển của WebView2)

| Nghiệm thu | Kết quả |
|---|---|
| 1, không cần plugin | Đạt. Tạo việc, giao việc, đặt lịch hẹn, tắt mở lại còn đủ |
| 2, 3, 4, 7 | Đạt, bằng test |
| 5, kéo vào ngày nghỉ | Đạt. Bị chặn, báo tên người và ngày |
| 6, báo nghỉ 3 ngày | Đạt. App báo 2 việc chuyển ngày |
| 8, trợ lý | Đạt ở mức công cụ (test). Chưa nhắn thử với model thật |
| 9, giết giữa lúc ghi 20 lần | Đạt, bằng test: lịch luôn mở được, không mất gì đã báo là ghi xong |
| 10 tới 10c | Đợt 2, 3 |
| 11, hai nền và cửa sổ hẹp | Đạt. App hẹp nhất thử được là 420 px kể cả thanh trái, phần lịch còn 355 px |
| 12, 30 người và 500 việc | Đạt sau khi sửa: đổi tuần 50 tới 120 ms, thả việc không đứng |

## Lỗi gặp lúc thử và đã sửa

- `Ctrl+Z` không chạy sau khi đóng hộp nhập, vì tiêu điểm đã rời trang.
- 30 người, 500 việc: đổi tuần mất 170 tới 280 ms vì mỗi ô chép lại cả lịch. Cho dùng chung một bản, còn 50 tới 90 ms.
- Thả việc bị đứng 1,3 tới 1,8 giây vì đo và gắn chuyển động xen kẽ cho từng thẻ. Đo hết trước rồi mới gắn, khung hình dài nhất còn 64 ms.

## Test cũ phải đổi

Bốn test của `shell.rs` đếm cứng số mục ở thanh trái. Spec thêm mục Lịch nên con số tăng một, và thêm kiểm mục Lịch đứng giữa plugin và Cài đặt.
