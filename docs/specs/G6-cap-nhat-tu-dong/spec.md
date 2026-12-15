# Spec G6: Số phiên bản và cập nhật tự động

Trạng thái: **bước 1, 2, 3 xong** (PO chốt 2026-12-15, tech lead đồng ý plan). Bước 4: PO đã chấp nhận các đề xuất của `checklist.md` (xem "Bổ sung từ checklist"); chờ QA duyệt. Chưa có code.

## Mục tiêu
Người dùng biết mình đang chạy phiên bản nào, và app tự báo khi có bản mới, tải về, cài, rồi mở lại bản mới mà không cần người dùng đi tìm file.

## Hiện trạng
- `Cargo.toml` có `version = "0.0.1"` (`[workspace.package]`), cả hai crate dùng chung. Số này chưa bao giờ được đổi.
- Không có git tag, không có workflow phát hành (chỉ có `.github/workflows/ci.yml`), không có file cài đặt.
- App không hiện số phiên bản ở đâu, và không có mã kiểm tra bản mới (`ahw-app` không phụ thuộc crate cập nhật nào).
- Repo `hungna51/ahworkflow` đã **công khai** (PO, 2026-12-15), nên máy người dùng đọc được GitHub Releases của chính repo này mà không cần token.
- Chạy thử hiện tại: `target\release\ahw-app.exe` (xem `AGENTS.md`).

## Câu chuyện người dùng
1. Là người dùng, tôi mở Cài đặt, mục "Cập nhật", và thấy dòng "Phiên bản 0.3.1".
2. Khi có bản mới, app báo một lần ở chuông thông báo: "Có bản 0.3.2", kèm ghi chú thay đổi bằng tiếng Việt.
3. Tôi bấm "Cập nhật": app tải, kiểm tra, rồi hỏi "Cài và khởi động lại?". Đồng ý thì app đóng, cài, mở lại bản mới.
4. Nếu đang có workflow chạy, app không tự khởi động lại; làm theo đúng cách "Thoát" ở khay (hỏi, rồi dừng gọn).
5. Tôi tắt được việc tự kiểm tra trong Cài đặt, và vẫn bấm "Kiểm tra ngay" bằng tay được.
6. Cập nhật hỏng thì app cũ vẫn chạy được, dữ liệu trong `%USERPROFILE%\AHWorkflow\` không mất.

## Phạm vi
**Có:**
- Quy ước số phiên bản (SemVer) và cách đổi số: một chỗ duy nhất là `[workspace.package].version`, tag `vX.Y.Z` khớp số đó.
- Hiện số phiên bản trong app.
- Workflow GitHub Actions: khi có tag `vX.Y.Z` thì build release Windows, đóng gói file cài, ký, đẩy lên nơi phát hành, sinh file mô tả bản mới (`latest.json`).
- Mã trong app: kiểm tra bản mới, so sánh phiên bản, tải, kiểm chữ ký và băm, cài, khởi động lại.
- Mục Cài đặt: bật/tắt tự kiểm tra, nút "Kiểm tra ngay", hiện số phiên bản.

**Không có (v1):**
- Cập nhật cho plugin hoặc skill (chỉ cập nhật chính app).
- Cập nhật một phần (delta); chỉ tải bản đầy đủ.
- Nhiều kênh (stable/beta) và hạ bản (rollback) do người dùng chọn.
- macOS, Linux (v1 chỉ Windows 11, theo `docs/decisions.md`).
- Tự cập nhật khi app đang ẩn dưới khay mà không hỏi.
- Thông báo của Windows (toast) khi có bản mới; chỉ dùng chuông trong app.
- Ô cấu hình proxy; dùng proxy theo biến môi trường mặc định của `ureq`.

## Hành vi

### Số phiên bản
- Định dạng `MAJOR.MINOR.PATCH`. Trước 1.0: tăng MINOR khi đổi hành vi lớn, tăng PATCH khi sửa lỗi.
- Số trong app lấy từ lúc biên dịch (`CARGO_PKG_VERSION`), không ghi tay ở chỗ thứ hai.
- CI từ chối tag không khớp `[workspace.package].version`.

### Phát hành
- Đẩy tag `vX.Y.Z` trên `main` thì workflow phát hành tự chạy; không phát hành từ nhánh khác.
- Build xong, workflow dừng ở bước "chờ duyệt" (GitHub Environment): PO bấm Approve mới đẩy bản lên GitHub Releases của chính repo này. Trước đó chỉ có bản nháp (draft) để PO thử.
- Sản phẩm: trình cài Windows `setup.exe` cài theo người dùng (không cần quyền quản trị, tự cài WebView2 nếu thiếu), một file chữ ký, và `latest.json` (phiên bản, ngày, ghi chú tiếng Việt, địa chỉ tải, chữ ký, băm SHA-256).
- Ghi chú phát hành ghép từ **tiêu đề** các PR đã gộp vào `main` từ bản trước (đã tiếng Việt); không lấy thân PR. Bản đầu tiên ghi "Bản đầu tiên".

### Kiểm tra bản mới
- Chỉ khi mở app (không kiểm định kỳ); chạy nền, không chặn giao diện. Mở app lần hai chỉ hiện lại cửa sổ đang ẩn, không tính là mở app.
- Không có mạng, hoặc máy chủ lỗi: im lặng, thử lại lần sau, không hiện lỗi (chỉ ghi nhật ký). Bấm "Kiểm tra ngay" thì hiện rõ kết quả: "Đang là bản mới nhất", hoặc lý do lỗi.
- Chỉ coi là "có bản mới" khi phiên bản trong `latest.json` **lớn hơn** bản đang chạy (không cài bản bằng hoặc thấp hơn).
- Báo một lần cho mỗi phiên bản, không có nút "Bỏ qua bản này"; muốn cập nhật sau thì vào Cài đặt bấm "Kiểm tra ngay".
- Mức tự động: báo, người dùng bấm "Cập nhật" mới tải và cài. Không tự tải ngầm, không tự cài khi thoát.

### Tải và cài
- Tải về thư mục tạm của app, kiểm SHA-256 và chữ ký trước khi cài. Sai bất kỳ cái nào: xóa file, báo "Bản tải về không hợp lệ", không cài.
- Khóa công khai để kiểm chữ ký nằm trong app lúc biên dịch. Khóa riêng nằm ở GitHub Actions secrets, không bao giờ vào repo; PO giữ thêm một bản sao lưu ngoài GitHub (trình quản lý mật khẩu hoặc USB) để thay khi mất secrets.
- Không cam kết bản cũ còn nguyên nếu cài hỏng giữa chừng. Cách khôi phục: chạy lại `setup.exe` tải tay; dữ liệu người dùng không mất.
- Cài và khởi động lại chỉ khi người dùng bấm đồng ý. Có workflow đang chạy: dùng đường "Dừng và thoát" của khay (hộp hỏi đã có), không tự ý dừng.
- Dữ liệu người dùng (`workflows\`, `plugins\`, `settings.json`) không bị cài đặt đụng tới.
- Sau khi khởi động lại, app hiện "Đã cập nhật lên 0.3.2" một lần ở chuông.

### Giao diện
- Số phiên bản và nút "Kiểm tra ngay" và công tắc "Tự kiểm tra bản mới" nằm ở trang Cài đặt (thêm một mục; thuộc phạm vi G6, không phải mục mới của G5).
- Thông báo bản mới đi qua chuông thông báo đã có. Mọi chữ nằm trong bảng chuỗi giao diện, tiếng Việt.
- Đúng ở hai theme (dark/light) và cửa sổ hẹp nhất cho phép; mọi điều khiển có tên truy cập.

## Tiêu chí nghiệm thu (nháp)
- A1. Trang Cài đặt hiện đúng số `CARGO_PKG_VERSION`.
- A2. So sánh phiên bản: bản lớn hơn mới được coi là mới; bằng hoặc nhỏ hơn thì không. Có test với `0.9.0` / `0.10.0` (không so theo chữ).
- A3. `latest.json` hỏng, thiếu trường, hoặc không có mạng: app không lỗi, không hiện hộp báo (trừ khi bấm tay).
- A4. File tải về sai SHA-256 hoặc sai chữ ký thì không bao giờ được chạy.
- A5. Có workflow đang chạy thì không tự khởi động lại.
- A6. Tắt "Tự kiểm tra" thì không có yêu cầu mạng nào ra khỏi app khi mở; vẫn bấm "Kiểm tra ngay" bằng tay được.
- A7. Tag không khớp số phiên bản trong `Cargo.toml` thì workflow phát hành thất bại, không đẩy gì lên.
- A8. Cập nhật thử từ bản N lên N+1 trên Windows 11: dữ liệu còn nguyên, app mở lại đúng số mới.
- A10. Tag không thuộc `main` thì `check-tag.mjs` thất bại, không đẩy gì lên (kiểm bằng `git merge-base --is-ancestor`).
- A9. Mọi chuỗi mới có trong bảng chuỗi; đúng ở hai theme và 375 px / cửa sổ hẹp nhất.

## Rủi ro
- Mất khóa riêng: không phát hành được bản kế tiếp mà người dùng cũ chấp nhận. Giảm bằng bản sao lưu của PO (Q4).
- Bản phát hành bị kẻ khác thay: là lý do chữ ký là bắt buộc, không chỉ HTTPS.
- Windows SmartScreen cảnh báo file cài chưa ký chứng chỉ nhà phát hành (khác với chữ ký cập nhật ở trên); PO chấp nhận ở v1 (Q5).

## Đã chốt (PO, 2026-12-15)

- **Q1.** Dùng một repo duy nhất `hungna51/ahworkflow` (đã công khai); bản phát hành đặt ở GitHub Releases của repo này.
- **Q2.** Trình cài `setup.exe` theo người dùng, không cần quyền quản trị.
- **Q3.** Báo, người dùng bấm "Cập nhật" mới tải và cài.
- **Q4.** Khóa riêng ở GitHub Actions secrets, kèm một bản sao lưu PO tự giữ.
- **Q5.** Chưa ký Authenticode ở v1; người dùng chấp nhận cảnh báo SmartScreen lần cài đầu.
- **Q6.** Cần PO duyệt thủ công (GitHub Environment) trước khi đẩy bản lên.
- **Q7.** Bản phát hành đầu là `0.1.0`; PR đầu của G6 đổi `[workspace.package].version` từ `0.0.1` lên `0.1.0`.
- **Q8.** Chỉ kiểm bản mới khi mở app.
- **Q9.** Không có nút "Bỏ qua bản này"; báo một lần cho mỗi phiên bản.

## Bổ sung từ checklist (PO chấp nhận, 2026-12-15)

- Bỏ lời hứa "bản cũ còn nguyên khi cài hỏng" (xem "Tải và cài"). Spike S4 thử; nếu cài hỏng giữa chừng vẫn để lại app chạy được thì nâng lại thành cam kết, ghi lại ở đây.
- Bấm "Hủy" ở hộp "Cài và khởi động lại?": giữ file đã tải trong `%TEMP%\ahw-update\` đến lần kiểm sau (băm khác thì tải lại); dọn khi cài xong hoặc khi có bản mới hơn.
- Tải dở (mất mạng, đầy đĩa): báo "Không tải được bản X: <lý do>", xóa file dở, không tự thử lại; bấm "Cập nhật" lần nữa mới thử.
- Đang tải: nút "Cập nhật" đổi thành "Đang tải…" và không bấm được. Không mở được hai app (`instance.rs`).
- Báo bản mới chỉ bằng chuông trong app.
- Không thêm ô proxy ở v1; kiểm ở máy thật của PO khi làm A8.

## Câu hỏi mở

(không còn)
