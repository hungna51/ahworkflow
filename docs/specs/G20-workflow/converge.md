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

## Đợt 5: sơ đồ ngang, đơn đang chạy và chờ (26/12/2026)

Chạy app thật (bản debug) trên AI-OFT với hồ sơ riêng: plugin Teams giả, Claude giả, 8 đơn giả, skill Làm đơn thật. Không gửi gì ra ngoài.

| Mục spec | Kết quả |
|---|---|
| 11, 12i: 9 bước vừa khung ở 1600×900 và 1920×1000 | Đạt, không cuộn |
| 11j–11l: số bước, dòng "Khi:", nút Xem chạy cạnh chú giải | Đạt. Lúc chạy, sơ đồ giữ nguyên cỡ |
| 24a–24d: danh sách ba nhóm, đơn khớp điều kiện lấy từ chuông | Đạt. 5 đơn chạy, đơn thứ 6 xếp hàng |
| 24e–24h, 12j: bấm đơn thấy tiến độ, giờ, "Không báo" | Đạt, từ trang quy trình và từ Toàn cảnh |
| Nút Mở, Chạy | Mở đúng cửa sổ đơn; Chạy thì đơn vào hàng |
| 12k: mở lại app vẫn còn đơn khớp điều kiện | Đạt, danh sách đọc từ tệp chuông lúc khởi động |
| Nền tối, nền sáng, 1000×640, 375px | Đã xem. Màn hẹp: danh sách nằm trên sơ đồ, sơ đồ cuộn trong khung của nó |

Lỗi chỉ thấy khi chạy app thật, đã sửa: trang trắng vì gọi hook trong hook.

Chưa thử: phiên Claude thật báo bước trên đơn thật; trợ lý thật gọi `process_orders` (mới có test).

Lượt soát độc lập trước khi gộp tìm ra chín lỗi, đã sửa cả chín. Các lỗi chính:

- Đơn đã có phiên mà không còn trong danh sách (chờ trả lời, đã dừng, đang tải tệp) lại hiện nút Chạy: wf_114.
- Nút Chạy mở cả những đơn mà dòng đó không hiện: wf_109.
- Hết hạn mức hoặc mở lại app thì mất tiến độ các bước: wf_112.
- Đơn chờ hết hạn mức chiếm chỗ trong thứ tự hàng: wf_113.
- Sơ đồ sửa chưa lưu làm lệch số bước của đơn đang chạy: wf_111.
- Bảng phiên ghi lại tệp mỗi 2 giây dù không có gì đổi: looking_at_the_board_does_not_write_it.
