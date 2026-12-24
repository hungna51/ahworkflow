# G20: đối chiếu mã với spec (bước 9)

Chạy app thật trên AI-OFT ngày 24/12/2026, hồ sơ thử riêng, không có plugin Teams và không có Claude Code.

## Đã thử trên app thật

| Điều | Kết quả |
|---|---|
| 1–3: bốn tab luôn có | Đạt. Chưa có plugin thì tab nói cần bật plugin nào và có nút Thử lại |
| 24, 25: chỉ báo chuông, bấm mới mở | Đạt. Máy chưa chọn Claude Code thì chuông nói phải chọn |
| 33b: lỡ lượt | Đạt. Mở app lúc 20:37 thì chuông có "Lỡ lượt 17:00", chỉ một lần dù mở lại app |
| 33a: nhiều điều kiện, mỗi cái một nút Tự mở | Đạt. Điều kiện 08:00 thêm lúc 20:41 không bị báo lỡ lượt |
| 35: cất workflow cũ | Đạt. Chuyển vào `workflows\cu`, còn lịch sử chạy |
| Xem chạy, nền sáng, nền tối, 375 px | Đạt sau khi sửa ba chỗ: cuộn tới bảng vừa mở, dòng lọc bị cắt chữ, lời đáp Chạy thử bị khuất |
| Vẽ sơ đồ từ skill bằng Claude Code thật | Đạt với ba skill: 25 bước, đoạn nguồn của bước nào cũng có trong skill, mỗi skill dưới 35 giây |

## Chỉ có test, chưa thử thật

- Đọc danh sách đơn từ Teams rồi so điều kiện; tin Teams đi qua điều kiện của quy trình.
- Bấm Chạy mở phiên Claude Code thật, và sơ đồ sáng theo phiên đó (điều 23, 33u).
- Kéo ô trong trang Mô tả bằng chuột.

## Chưa làm

- W8: trang "Kho dữ liệu gồm những gì", danh sách quy trình đang dùng một mục kho, sơ đồ lấy từ bảng Quan hệ. Chờ kho 4 cấp (G18j).
- `so-do.json` của ba skill có sẵn chưa đưa vào nơi giữ skill gốc. Chưa có thì trang SKILL ghi "Chưa có sơ đồ" và có nút vẽ.
- Lời nhắc cho AI viết quy tắc Auto vẫn liệt kê `chay_workflow`. Quy tắc nào dùng thì chuông nói cách này đã bỏ (điều 33).
