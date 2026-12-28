# G28 đợt 1: kế hoạch, checklist, việc

Ngày: 28/12/2026. Spec: [spec.md](spec.md), PO duyệt 28/12/2026. Mã: `hungna51/ahworkflow`, nhánh `feat/g28-lich`, từ `0995005`.

## 1. Cách làm

| Phần | Chỗ | Ghi chú |
|---|---|---|
| Dữ liệu, cách tính, luật, lưu tệp | `ahw-core/src/calendar.rs` | Một lệnh `Act` cho mỗi việc. Nút bấm và trợ lý cùng gọi `calendar::change` |
| Tệp | `<dữ liệu AHW>/calendar.json` | Ghi bằng `store::write_atomic`: chỉ có bản cũ hoặc bản mới, không có bản dở |
| Công cụ trợ lý | `ahw-core/src/assistant/app/calendar.rs` | `calendar_get`, `calendar_task`, `calendar_meeting`, `calendar_day_off`, `calendar_people`, `calendar_hours`. Hoàn tác bằng `undo_change` đang có |
| Màn hình | `ahw-app/src/calendar/`, `assets/lich.css`, `assets/lich.js` | JS chỉ lo kéo thả và chuyển động, không giữ dữ liệu |
| Thanh trái | `shell.rs`, `state.rs` | `View::Calendar`, mục Lịch luôn hiện |

Giờ tính bằng phút, số nguyên, nên cộng từng người luôn khớp tổng.

Hoàn tác: màn hình giữ từng bước (trước, sau). Bước do trợ lý làm cũng vào danh sách này. Lịch đã bị đổi tiếp ở nơi khác thì báo, không ghi đè.

Kéo thả dùng sự kiện con trỏ, không dùng kéo thả của trình duyệt, để thẻ bay mượt và chạy được trên màn hình cảm ứng.

## 2. Checklist: soát spec

| Chỗ spec chưa nói | Chốt |
|---|---|
| Cài đặt giờ làm đặt ở đâu | Nút "Giờ làm" ở tab Nhân viên. Nằm trong lịch nên đi cùng tệp lịch |
| Ngày lễ ghi thế nào | Mỗi dòng một ngày: `1/1 Tết Dương lịch` là hằng năm, `6/2/2027 Tết` là một năm |
| Lịch hẹn ngoài 8:00 tới 18:00 | Cho phép. Khung giờ tự nới ra |
| Bỏ một người giữa tuần | Từ hôm bỏ người đó không tính vào tổng. Việc đã xong và lịch hẹn cũ giữ nguyên |
| Hai người trùng tên | Không cho, vì trợ lý gọi người theo tên |
| Sửa tên một việc có ngày bắt đầu đã thành ngày nghỉ | Cho phép. Chỉ chặn khi đổi người hoặc đổi ngày |
| Báo nghỉ nhiều ngày có chủ nhật | Bỏ qua chủ nhật. Muốn đổi riêng một chủ nhật thì bấm đúng ngày đó |
| Điều 13 "Việc chưa phân" ở kiểu xem Nhân viên | Vẫn hiện, như mẫu |

Không có câu nào phải hỏi lại PO.

## 3. Việc

1. Test lõi, test công cụ trợ lý (khóa lại).
2. `calendar.rs`: dữ liệu, tính, luật, lưu.
3. Công cụ trợ lý, bảng `viec.rs`, chặn ghi thẳng vào `calendar.json`.
4. Khung tab, bốn kiểu xem, hai ô bên phải.
5. Hộp tạo và sửa, ô chọn ngày, hoàn tác.
6. Kéo thả và chuyển động.
7. Mở app, so với mẫu: hai nền, cửa sổ hẹp, kéo bằng chuột thật.

## 4. Soát khớp spec

| Điều | Việc | Test |
|---|---|---|
| 1 tới 3, 47, 48 | 2, 4 | Lưu, mở lại, tệp hỏng |
| 4 tới 11 | 2 | Tính giờ, chia ngày, tổng, trợ lý AI |
| 12 tới 22 | 4, 6 | Vẽ màn hình, thử tay |
| 23 tới 28 | 2, 5 | Báo nghỉ, bỏ người, bảng tổng |
| 29 | 2 | Đủ năm loại |
| 30 | 5 | Hoàn tác, bị đổi tiếp |
| 40 tới 44 | 6, 7 | Thử tay |
| 45, 46 và bảng mục 7 | 3 | Từng công cụ, hoàn tác, đang sửa dở |
| 49 | 1 | Test dùng tên giả |
| Mục 5, 5b | Đợt 2, 3 | Chưa làm |
