# G1: Checklist (bước 4)

Trạng thái: duyệt 2026-12-04, mọi đề xuất A1 đến A8 được đồng ý.

Soát `spec.md` và `plan.md` xem đủ rõ để viết test chưa. Mục **thiếu** cần chốt trước khi sang bước 5 (theo quy trình: quay lại bước 2). Mỗi mục có đề xuất sẵn; duyệt checklist này là chốt các đề xuất.

## A. Còn thiếu (đã chốt theo đề xuất)

| # | Thiếu gì | Đề xuất |
|---|----------|---------|
| A1 | Story 2 gộp "chạy engine" và "tạo job". Engine phải chạy liên tục mới xử lý được | Tách: `ahw run <wf>` chạy engine liên tục; `ahw trigger <wf> <khối> [--text] [--file]` tạo job, engine đang chạy thì xử lý ngay, chưa chạy thì job chờ tới lần `run` sau |
| A2 | Theo dõi thư mục: file có sẵn lúc bật có tính không, file đang chép dở thì sao | File có sẵn lúc bật **không** tính (chỉ file mới). Chờ file đứng yên 2 giây (kích thước không đổi) mới tạo job. File được chép vào job, file gốc giữ nguyên |
| A3 | Biểu thức CEL dùng tên biến nào | `data` (json của job), `files` (danh sách tên file). Ghi ví dụ trong spec |
| A4 | Thử lại nghỉ bao lâu | Nghỉ 1s, 2s, 4s... tối đa 60s. `retry` mặc định 0 |
| A5 | Khối tiến trình treo mãi | `timeout` mặc định 10 phút, cấu hình được; quá giờ là lỗi |
| A6 | Split khi danh sách rỗng | Không tạo job con; Merge gom nhận gói rỗng và đi tiếp ngay |
| A7 | Split không có Merge gom phía sau | Hợp lệ: job con đi tới cuối độc lập. `validate` chỉ cảnh báo |
| A8 | Một workflow có hai engine cùng chạy | Engine giữ file khóa `state/engine.lock`; engine thứ hai báo lỗi và thoát |

## B. Đã rõ

- [x] Mỗi story có lệnh hoặc kết quả kiểm tra được bằng test
- [x] Kiểu cổng và quy tắc nối (Q38, Q39)
- [x] Hành vi lỗi, tạm dừng, bật lại, nhánh độc lập (Q22 đến Q27)
- [x] Di chuyển và chép đầu ra, giữ đầu ra không dây (Q37, câu mở 2)
- [x] Khôi phục sau khi kill (Q28, plan mục 3)
- [x] Ngoài phạm vi ghi rõ
- [x] Plugin có sẵn và plugin tiến trình dùng chung bộ đăng ký (Q36)

## C. Plan đổi gì so với quyết định cũ

- Thêm `concurrency` cho mỗi khối (mặc định 1) để job con chạy song song. Không phải "giao lần lượt cho nhiều khối giống nhau" (đã để ngoài phạm vi).
- Bin `ahw` nằm trong `ahw-core`, giữ hai crate như Q10.
