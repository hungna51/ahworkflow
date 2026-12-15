# Checklist G6 (bước 4)

Soát `spec.md` và `plan.md` đủ và rõ chưa. Mục chưa tick quay lại bước 2. Soát bởi AI ngày 2026-12-15. PO chấp nhận mọi đề xuất (2026-12-15); đã ghi vào `spec.md` mục "Bổ sung từ checklist" và sửa `plan.md`. Chờ QA duyệt.

## Đã đủ

- [x] Làm gì nói rõ được: hiện số phiên bản, báo bản mới, tải, kiểm, cài, mở lại; quy trình phát hành có người duyệt.
- [x] Q1 đến Q9 đã có quyết định của PO; ba câu của plan (Q-plan-1 đến 3) tech lead đã đồng ý.
- [x] Không có phần giả: nút "Cập nhật" chỉ hiện khi có bản mới thật; không có nút "Bỏ qua bản này" (Q9).
- [x] Tiêu chí A1 đến A9 đo được: A2 có ca `0.9.0` / `0.10.0`; A4 là sai băm hoặc sai chữ ký thì không chạy; A7 là tag lệch thì workflow thất bại.
- [x] Khóa không lộ: khóa riêng chỉ ở GitHub Environment `release-sign`, không vào repo, nhật ký, thông báo.
- [x] Giữ hành vi cũ: test khóa G1 đến G5 giữ xanh; đường thoát dùng lại `Shutdown` và hộp hỏi của khay.
- [x] Không test nào gọi mạng thật: `check` và `download` nhận địa chỉ, test dùng máy chủ giả trên `127.0.0.1`.
- [x] Dữ liệu người dùng nằm ngoài thư mục cài; ghi trong spec ("Tải và cài") và plan mục 3.
- [x] Hai theme và cửa sổ hẹp nhất nằm trong A9.

## Thiếu hoặc lệch, cần PO/tech lead

- [x] **Lệch spec và plan: "lỗi giữa chừng thì bản cũ còn nguyên".** Spec ("Tải và cài") hứa điều này, nhưng plan chỉ viết "NSIS ghi đè theo thứ tự của nó" (mục 6) và không có cơ chế bảo đảm. Đề xuất: sửa spec thành "cài lại bằng `setup.exe` tải tay là cách khôi phục; dữ liệu người dùng không mất", và để spike S4 thử xem cài hỏng giữa chừng có để lại app chạy được không. Nếu S4 cho thấy được thì nâng lại thành cam kết.
- [x] **Plan thiếu cách sinh ghi chú phát hành.** Spec ghi chú lấy từ thân các PR đã gộp từ bản trước, nhưng `make-latest-json.mjs` trong plan chưa nói lấy bằng cách nào. Đề xuất: dùng `gh pr list --state merged --base main --search "merged:>=<ngày bản trước>"`, ghép tiêu đề PR (đã tiếng Việt); không có bản trước thì ghi "Bản đầu tiên". Cần PO xác nhận chỉ lấy tiêu đề, không lấy cả thân PR (thân dài, có khối `<!-- sb:... -->`).
- [x] **Plan tự lệch: `last_run_version`.** Luồng mục 3 bước 6 dùng `last_run_version` nhưng mục "Dữ liệu" chưa liệt kê. Sửa plan: thêm vào `settings.json`. (Lỗi của tài liệu, không cần hỏi PO.)
- [x] **Báo bản mới khi cửa sổ đang ẩn dưới khay.** Chuông chỉ thấy khi mở cửa sổ. Vì chỉ kiểm lúc mở app (Q8) và lúc đó cửa sổ thường hiện, ít xảy ra; nhưng app khởi động cùng Windows rồi ẩn thì người dùng không thấy. Đề xuất: v1 chỉ chuông, không toast của Windows; ghi vào "không có". Cần PO xác nhận.
- [x] **Người dùng bấm "Hủy" ở hộp "Cài và khởi động lại?".** Spec chưa nói file đã tải ra sao. Đề xuất: giữ file trong `%TEMP%\ahw-update\` đến lần kiểm sau (tải lại nếu băm khác), dọn khi cài xong hoặc khi có bản mới hơn.
- [x] **Tải dở (mất mạng giữa chừng, đầy đĩa).** Đề xuất: báo "Không tải được bản X: <lý do>", xóa file dở, không tự thử lại; bấm lại "Cập nhật" mới thử.
- [x] **Mạng công ty qua proxy.** `ureq` đọc proxy từ biến môi trường theo mặc định của nó. Đề xuất: v1 không thêm ô cấu hình proxy; ghi vào "không có", kiểm ở máy thật của PO khi làm A8.
- [x] **Hai bản cài cùng lúc.** Người dùng bấm "Cập nhật" hai lần hoặc mở hai cửa sổ. Đề xuất: nút đổi sang "Đang tải…" và không bấm được; `instance.rs` đã chặn mở hai app. Chỉ cần ghi vào tiêu chí.
- [x] **Câu chuyện 1 của spec nhắc "Giới thiệu".** Spec ghi "và ở khung Giới thiệu nếu có", nhưng app không có trang đó (không nút giả). Đề xuất: xóa mấy chữ này, chỉ để mục "Cập nhật" ở Cài đặt.
- [x] **A7 chưa nói tag không nằm trên `main`.** Spec ghi "không phát hành từ nhánh khác" nhưng tiêu chí chỉ kiểm tag lệch số. Đề xuất: thêm A10: tag không thuộc `main` thì `check-tag.mjs` thất bại (kiểm bằng `git merge-base --is-ancestor`).

Tất cả mục đã xử lý trong `spec.md` và `plan.md`; không còn mục chặn bước 5.
