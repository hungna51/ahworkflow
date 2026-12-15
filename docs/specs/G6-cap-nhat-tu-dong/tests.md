# Tests G6 (bước 7, đã khóa)

Trạng thái: **đã duyệt và khóa (QA, PO, 2026-12-15)**. Test code đã viết ở trạng thái đỏ (thân hàm là `todo!()` hoặc chưa viết); **không sửa bảng này và không sửa test để cho code qua**. Nếu một test cũ đỏ vì G6 thì dừng, lập danh sách test thật sự đỏ và báo PO (PO xác nhận trực tiếp trong chat của robot mới được sửa). Ngoại lệ đã được PO cho phép: hai test khóa của G5 ở mục "Đã chốt" (đã sửa, chỉ để thêm `Page::Update`).

Mọi test dùng máy chủ giả trên `127.0.0.1` (cổng ngẫu nhiên), thư mục tạm, khóa minisign sinh riêng cho test; không gọi mạng thật, không chạy trình cài thật (bộ chạy lệnh cài là một trait, test dùng bản giả đếm số lần gọi). Cột "Tiêu chí" là mã `A..` trong `spec.md`.

## Đã chốt trước khi khóa (PO, 2026-12-15)

Mục "Cập nhật" là **một trang mới ở cuối danh sách trang** của Cài đặt (phương án A). PO cho phép sửa đúng hai test khóa của G5, chỉ để thêm trang mới, không đổi ý nghĩa nào khác:

- `ahw-app/src/assistant_page.rs` quanh dòng 496 đến 501: trang cuối của `Page::ALL` là `Update`; trang liền trước `Assistant` vẫn là `Actions`; `Assistant` đứng ngay trước `Update`.
- `ahw-app/src/settings.rs` quanh dòng 815 (E-05 của G5a): thêm nhãn "Cập nhật" vào cuối danh sách nhãn.

Hai sửa này làm trong PR của T4 hoặc T1 (việc nào thêm `Page::Update` trước), ghi rõ trong thân PR. Mọi test cũ khác đỏ vì G6 thì dừng và báo PO như thường lệ.

## Bảng test

| Mã | Tiêu chí | Ở đâu | Cho thấy |
|---|---|---|---|
| U-01 | A1 | `ahw-app/src/settings.rs` (test) | Trang (hoặc mục) "Cập nhật" có dòng "Phiên bản" bằng đúng `env!("CARGO_PKG_VERSION")`; chuỗi đó đọc được là SemVer hợp lệ. Test **không** khóa số `0.1.0` (để bản sau không làm đỏ). |
| U-02 | A2 | `ahw-core/tests/u02_version.rs` | `is_newer`: `0.10.0` mới hơn `0.9.0` (không so theo chữ); `0.1.1` mới hơn `0.1.0`; bằng nhau không mới; thấp hơn không mới; tiền tố `v` được chấp nhận; `0.1.0-beta` thấp hơn `0.1.0`; chuỗi không phải SemVer trả lỗi, không panic. |
| U-03 | A3 | `ahw-core/tests/u03_manifest.rs` | `Manifest` đọc `latest.json` đủ trường ra đúng giá trị; thiếu từng trường bắt buộc (`version`, `url`, `sha256`, `signature`) thì lỗi nêu tên trường; JSON hỏng, rỗng, hoặc không phải đối tượng thì lỗi; trường lạ bị bỏ qua; `notes` thiếu hoặc rỗng vẫn hợp lệ; `sha256` không đủ 64 ký tự hex thì lỗi. |
| U-04 | A3 | `ahw-core/tests/u04_check.rs` | `check(current, url)` với máy chủ giả: trả bản mới hơn thì `Some`, trả cùng hoặc cũ hơn thì `None`; HTTP 404, 500, nội dung hỏng, cổng đóng (không có mạng), và máy chủ chậm quá thời gian chờ (đặt ngắn trong test) đều trả `Err` có kiểu; không lần nào panic; chuyển hướng 302 (như GitHub) được theo. |
| U-05 | A4 | `ahw-core/tests/u05_verify.rs` | `verify`: file đúng và chữ ký đúng thì `Ok`; đổi một byte của file thì `HashMismatch`; băm đúng nhưng chữ ký của khóa khác thì `BadSignature`; chữ ký đúng cho file khác thì `BadSignature`; `sha256` trong manifest sai thì `HashMismatch` dù chữ ký đúng; file không tồn tại thì lỗi. Kiểm băm chạy **trước** chữ ký. |
| U-06 | A4 | `ahw-core/tests/u06_download.rs` | `download`: tải đủ thì file nằm trong thư mục đích (tự tạo thư mục) với đúng nội dung; máy chủ ngắt giữa chừng thì `Err` và **không còn file dở**; 404 thì `Err` và không có file; không bao giờ trả đường dẫn của file chưa `verify`. |
| U-07 | A4, A5 | `ahw-core/tests/u07_install_cmd.rs` | `install_command(file, exe)` chỉ nhận kết quả đã `verify` (kiểu `Verified`, không dựng được từ đường dẫn trần); lệnh có cờ cài im lặng, đường dẫn có dấu cách và chữ tiếng Việt được trích đúng, và có bước mở lại `exe`. Chi tiết cờ theo kết quả spike S2, ghi vào `spikes.md` trước khi khóa. |
| U-08 | A3, A6 | `ahw-core/tests/u08_settings.rs` | `settings.json` cũ (không có trường mới) đọc ra `auto_check_updates` true, `last_notified_version` null, `last_run_version` null; ghi rồi đọc lại đúng; file hỏng giữ hành vi cũ của `Settings`. |
| U-09 | A6 | `ahw-app/src/update.rs` (test) | Mở app với `auto_check_updates` false: máy chủ giả nhận **0** yêu cầu; bấm "Kiểm tra ngay" lúc đó vẫn gửi đúng 1 yêu cầu. Với true: mở app gửi đúng 1 yêu cầu; "mở lần hai" (`instance.rs`) không gửi thêm. |
| U-10 | A3 | `ahw-app/src/update.rs` (test) | Báo một lần mỗi phiên bản: có bản `0.1.1`, `last_notified_version` null thì có một thông báo ở chuông và `last_notified_version` thành `0.1.1`; mở lại lần nữa thì không báo; có bản `0.1.2` thì báo lại; "Kiểm tra ngay" bằng tay hiện lại bản `0.1.1` dù đã báo. |
| U-11 | A3 | `ahw-app/src/update.rs` (test) | Tự kiểm lỗi (mạng, 500, JSON hỏng): không thông báo, không hộp, không đổi trạng thái giao diện, chỉ ghi nhật ký; "Kiểm tra ngay" lỗi thì hiện lý do bằng chuỗi tiếng Việt từ `strings.rs`; không lỗi và không có bản mới thì hiện "Đang là bản mới nhất". |
| U-12 | A5 | `ahw-app/src/update.rs` (test) | Có workflow đang chạy (`Shutdown::any_busy` đúng): bấm đồng ý cài thì đi vào hộp "Dừng và thoát" của khay, bộ chạy lệnh cài giả được gọi **0** lần cho đến khi người dùng xác nhận dừng; rảnh thì `Shutdown::begin` chạy trước, rồi bộ chạy lệnh cài được gọi đúng 1 lần. Test khóa của khay (TR-01 đến TR-03) và V38 giữ xanh. |
| U-13 | A4, A8 | `ahw-app/src/update.rs` (test) | Bấm "Hủy" ở hộp cài: file đã tải còn nguyên; lần kiểm sau cùng phiên bản và cùng băm thì dùng lại, không tải lại; khác băm thì tải lại; sau khi cài xong hoặc có bản mới hơn thì thư mục `%TEMP%\ahw-update\` được dọn. |
| U-14 | A3, A4 | `ahw-app/src/update.rs` (test) | Tải lỗi giữa chừng: hiện "Không tải được bản X: <lý do>", file dở bị xóa, **không tự thử lại** (máy chủ giả đếm đúng 1 yêu cầu tải), nút "Cập nhật" bấm lại được; bản tải sai băm hoặc sai chữ ký hiện "Bản tải về không hợp lệ", file bị xóa, bộ chạy lệnh cài giả gọi 0 lần. |
| U-15 | A5 | `ahw-app/src/update.rs` (test) | Đang tải: nút là "Đang tải…" và không bấm được; gọi lệnh tải lần hai lúc đó bị bỏ qua (máy chủ giả đếm đúng 1 yêu cầu tải). |
| U-16 | A8 | `ahw-app/src/update.rs` (test) | Lần mở sau cập nhật: `last_run_version` `0.1.0` và bản đang chạy `0.1.1` thì có đúng một thông báo "Đã cập nhật lên 0.1.1" và `last_run_version` thành `0.1.1`; mở tiếp thì không báo; `last_run_version` null (lần chạy đầu) thì không báo và được ghi; bản đang chạy thấp hơn `last_run_version` thì không báo. |
| U-17 | A9 | `ahw-app/src/settings.rs` (test) | `Page::ALL` có thêm `Page::Update` ở cuối (sau `Assistant`) với nhãn "Cập nhật"; trang có công tắc "Tự kiểm tra bản mới", nút "Kiểm tra ngay", dòng "Phiên bản", mỗi điều khiển có tên truy cập và thứ tự Tab đúng; nút "Cập nhật" **không có trong cây giao diện** khi chưa có bản mới (không nút giả) và có khi có; công tắc phản ánh và lưu `auto_check_updates`. Dựng ở hai theme (dark, light) và cửa sổ hẹp nhất. |
| U-18 | A9 | `ahw-app/src/strings.rs` (test) | Mọi chuỗi mới của G6 có trong bảng chuỗi, không rỗng, tiếng Việt; không chuỗi giao diện nào của G6 nằm ngoài `strings.rs`. |
| U-19 | A7 | `tools/release/check-tag.test.mjs` (Node, `node --test`) | `check-tag.mjs`: tag `v0.1.0` khớp `version = "0.1.0"` thì thoát 0; tag `v0.1.1` với `version = "0.1.0"` thì thoát khác 0 và nêu cả hai số; tag không có tiền tố `v` hoặc không phải SemVer thì thoát khác 0. |
| U-20 | A10 | `tools/release/check-tag.test.mjs` | Trong một repo git tạm: tag trên commit thuộc `main` thì thoát 0; tag trên commit chỉ có ở nhánh khác thì thoát khác 0 và nêu "không thuộc main". |
| U-21 | A7 | `tools/release/make-latest-json.test.mjs` | `make-latest-json.mjs` với file `setup.exe` mẫu, `.minisig` mẫu và danh sách PR mẫu: `latest.json` có đủ trường `version`, `pub_date` (RFC 3339), `notes` (mỗi tiêu đề PR một dòng, không có thân PR), `url` đúng mẫu `releases/download/v<ver>/…`, `sha256` bằng băm thật của file, `signature` bằng nội dung `.minisig`; không có bản trước thì `notes` là "Bản đầu tiên"; đầu ra đọc lại được bằng `Manifest` của `ahw-core` (test Rust U-03 dùng chính file mẫu này). |
| U-22 | A1 | `ahw-core/tests/u22_workspace.rs` | `[workspace.package].version` đọc từ `Cargo.toml` là SemVer hợp lệ và hai crate dùng chung (`version.workspace = true`); không có số phiên bản ghi tay ở chỗ thứ hai trong `crates/` (quét `Cargo.toml` của hai crate). |

## Test cũ đỏ vì G6, PO đã cho phép sửa (2026-12-15)

Sau khi thêm `Page::Update`, hai test khóa cũ khác đỏ vì cùng một lý do: chúng đếm cứng **6** nút trang cố định. PO cho phép đổi `6` thành `7` ở cả hai; đã sửa, không đổi gì khác.

| Test | Chỗ | Vì sao đỏ | Sửa nhỏ nhất đề xuất |
|---|---|---|---|
| `v34_05_page_bar_lists_two_pages_and_marks_the_current_one` | `ahw-app/src/settings.rs` | `nav.matches("data-role=\"settings-nav\"").count()` đòi `6`, giờ là 7 | đổi `6` thành `7` |
| `pl21_the_page_bar_lists_a_page_per_plugin_after_the_plugin_page` | `ahw-app/src/plugins_page.rs` | cùng phép đếm `6` | đổi `6` thành `7` |

## Test khóa của G6 đã sửa vì sai, PO cho phép (2026-12-15)

`u17_both_themes_and_the_narrow_layout` đòi HTML của khung cài đặt bắt đầu bằng `<div data-theme=...`, nhưng khung này không vẽ thuộc tính đó (theme nằm ở `Shell`). Đã sửa để vẽ trang Cập nhật trong `Shell` như test `s07`; ý nghĩa giữ nguyên (đúng ở hai theme, bố cục hẹp).

Sau khi `staging` đổi Cài đặt thành hộp thoại (`View::Settings` và `can_undo` không còn), hai hàm trợ giúp `UpdateInShell` và `UpdateFrame` (dùng cho U-01 và U-17) không biên dịch được. PO cho phép sửa (2026-12-16): `view: View::Settings` thành `settings_open: true` và bỏ `can_undo: false`, theo `InShell` của `staging`. Các câu kiểm (assert) không đổi.

## Chỗ test code nằm

- `ahw-core/tests/u02` đến `u08`, `u22` và `support/update_rig.rs` (máy chủ giả, khóa minisign thử); `ahw-core/src/update.rs` là khung với `todo!()` để test biên dịch được.
- `ahw-app/src/update.rs` (U-09 đến U-16, U-18) và `ahw-app/src/settings.rs` (U-01, U-17); bộ điều khiển `Updater` có khung `todo!()`. U-03 thêm một ca đọc `tools/release/fixtures/latest.json` (U-21 kiểm hai bên cùng khóa).
- `tools/release/*.test.mjs` (U-19, U-20, U-21): `node --test tools/release/`. Ca lỗi đòi thoát đúng mã 1, nên khung chưa viết (thoát 2) không làm chúng xanh nhầm.
- U-07 chốt cờ cài im lặng là `/S` (đoán của plan, chờ spike S2). Nếu S2 cho cờ khác thì phải xin PO duyệt sửa U-07.

## Không có test tự động (kiểm tay ở bước 9, ghi vào `converge.md`)

- **A8** cập nhật thật từ `0.1.0` lên `0.1.1` trên Windows 11, dữ liệu còn nguyên, app mở lại đúng số mới (T9). Cần hai bản phát hành thật và Approve của PO.
- **A9** nhìn thật ở hai theme và 375 px / cửa sổ hẹp nhất, bấm đủ điều khiển của mục "Cập nhật".
- **`release.yml`** (T7): chạy thật ở T9; gồm bước chờ duyệt, bản nháp không thành "latest", và tag lệch không đẩy gì lên.
- **Mạng công ty qua proxy** (spec "Bổ sung từ checklist"): thử ở máy thật của PO khi làm A8.
- **Trình cài** cài im lặng, tự cài WebView2, mở lại app: do spike S1, S2, S4 (T0).

## Phủ tiêu chí

| Tiêu chí | Test |
|---|---|
| A1 | U-01, U-22 |
| A2 | U-02 |
| A3 | U-03, U-04, U-08, U-10, U-11, U-14 |
| A4 | U-05, U-06, U-07, U-13, U-14 |
| A5 | U-07, U-12, U-15 |
| A6 | U-08, U-09 |
| A7 | U-19, U-21 |
| A8 | U-13, U-16 (một phần; phần còn lại kiểm tay) |
| A9 | U-17, U-18 (một phần; phần còn lại kiểm tay) |
| A10 | U-20 |
