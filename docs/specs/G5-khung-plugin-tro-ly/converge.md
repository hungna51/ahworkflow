# G5: Converge (bước 9)

Mỗi giai đoạn con (G5a đến G5d) thêm một mục vào file này khi làm xong việc hoàn thiện của nó.

## G5a: Nền (Cài đặt, khóa bí mật, nhật ký thao tác, dọn dữ liệu)

Trạng thái: **bản nháp của robot, còn hai việc chờ PO** (chạy tay với khóa thật trong Credential Manager; ảnh chụp app thật, xem "Chưa làm"). Đối chiếu code với `spec.md` mục G5a làm ngày 2026-12-14 trên nhánh `issue-283-g5a-t9-hoan-thien`, dựng từ `staging` f10dcf5 (T1 đến T8 đã vào).

### Cách làm

- Test: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` đều qua: **836 test xanh, 0 đỏ, 1 bỏ qua** (E-30, `#[ignore]`, cần Credential Manager thật). Không test khóa nào bị sửa; T9 chỉ thêm E-26 (`a11y.rs`, `e26_01` đến `e26_04`) và E-23 (`ahw-core/tests/e23_cli.rs`).
- `node tools/app-css/build.mjs` chạy lại: `app.css` không đổi (các trang G5a đã dùng đủ lớp CSS ở T2 đến T8). Chuỗi giao diện: không còn chữ tiếng Việt viết thẳng trong `storage_page.rs`, `actions_page.rs`, `models_page.rs`, `settings.rs`; tất cả qua `strings.rs`.
- Dòng lệnh: E-23 chạy `ahw` thật với `AHW_SECRETS=memory` và `AHW_DATA_DIR` là thư mục tạm; `ahw purge 30 --yes` chuyển job thử sang Thùng rác Windows (thư mục tạm của test, nhỏ).

### Yêu cầu của spec (mục 1 đến 5)

| Mục spec | Chứng minh | Còn thiếu |
|---|---|---|
| 1 Trang Ngôn ngữ và định dạng; Lưu trữ và lưu giữ; thanh trang đúng thứ tự | `settings.rs` E-05, E-24; `a11y.rs` `e26_01`, `e26_02` | Ô đơn vị đo cố ý không có (E-05 khóa "không có ô đơn vị đo", spec mục 1 còn ghi mm/inch); trang Trợ lý AI thuộc G5d |
| 2 Khóa bí mật trong Credential Manager, che, Hiện tạm, Xóa | `e07_secrets`, `e09_key_use`, `e10_key_hygiene`, `e11_key_cmd`, `models_page.rs` E-27, `e23_cli` (`ahw key status`), `a11y.rs` `e26_04` | `e30_wincred` (`#[ignore]`) chưa chạy: cần PO |
| 3 Nhật ký thao tác: một dòng mỗi lệnh, trang xem, lọc, hoàn tác | `e13_actions`, `e14_actions_cmd` (E-14 đến E-16), `actions_page.rs` E-17, E-18, `e23_cli` (`ahw actions`), `a11y.rs` `e26_03` | Không |
| 4 Lưu giữ và dọn: 7, 30, 90, vĩnh viễn; Dọn ngay hỏi trước; không xóa job còn sống | `e19_retention` (E-19, E-20), `e21_purge` (E-21, E-22), `settings.rs` E-24, E-25, `e23_cli` (`ahw purge`), `a11y.rs` `e26_02` | Chưa thử với Thùng rác Windows qua giao diện (chỉ qua dòng lệnh) |
| 5 Hiệu lực ngay, hoàn tác, mục nguy hiểm hỏi xác nhận | E-06, E-18, E-24, E-25, E-27 | Khóa và dọn không hoàn tác (plan mục 7, đã nói) |

### Tiêu chí nghiệm thu (G5a và tiêu chí 17)

| # | Tiêu chí | Chứng minh | Trạng thái |
|---|---|---|---|
| 1 | Khóa lưu trong kho, khối `ai` dùng được, không file nào chứa khóa | `e09_key_use`, `e10_key_hygiene`; `e23_cli` quét thư mục dữ liệu | Xong bằng test với `MemStore`; **với Credential Manager thật chưa chạy** (E-30 và kiểm tay, PO) |
| 2 | Mỗi lệnh một dòng `actions.jsonl`, `by` đúng, 5 loại lệnh | `e14_actions_cmd` | Xong |
| 3 | Giữ 30 ngày, Dọn ngay sau xác nhận, không xóa job còn sống, số khớp | `e19_retention`, `e21_purge`, `e23_cli`, `settings.rs` E-24, E-25 | Xong |
| 4 | Đổi múi giờ hoặc định dạng ngày: chuông, nhật ký, chi phí đổi theo | `e01_format`, `settings.rs` E-05, `status.rs`/`bell.rs`/`approval.rs` E-06, `model_cost.rs` E-29 | Xong bằng test; **chưa đổi tay trong app thật** |
| 17 | Điều khiển mới dùng được bằng bàn phím, có tên truy cập, không nút giả; chạy thử app thật hai theme, 1000 x 640 và 375 x 700 | `a11y.rs` `e26_01` đến `e26_04`: tên truy cập, thứ tự Tab theo thứ tự đọc, mọi điều khiển là phần tử gốc (`button`, `input`, `select`), không `tabindex` dương hay âm, ô nhập khóa là `type="password"`, hộp thoại có tên; test cũ G1 đến G4 xanh; không test nào gọi mạng thật | Bàn phím xong bằng test; **chạy thử app thật chưa làm** (xem dưới) |

### Chưa làm hoặc chưa bấm tay

- **Chạy tay với khóa thật (PO):** lưu một khóa thật qua trang Model và API, chạy khối `ai` hoặc "Thử kết nối", rồi `cargo test -- --ignored` cho E-30; dọn dữ liệu cũ với vài job giả có tuổi khác nhau và kiểm Thùng rác Windows; đổi múi giờ và xem chuông, nhật ký sự kiện, chi phí đổi theo. Đây là mục "Kiểm tay" của `g5a-tests.md`.
- **Ảnh chụp app thật ở hai theme, 1000 x 640 và 375 x 700:** robot không làm được trên máy này. Dựng `ahw-app.exe` và chạy với thư mục dữ liệu riêng (`USERPROFILE` đặt sang thư mục thử, `AHW_SECRETS=memory`) thì app lên; nhưng WebView2 không mở cổng gỡ lỗi (`--remote-debugging-port` không nghe), còn script chụp cửa sổ bị phần mềm diệt virus chặn, nên không điều khiển và chụp được app. Cửa sổ thật cũng không hẹp hơn 1000 px (`window.rs`, `MIN_WIDTH`), nên 375 x 700 chỉ là bố cục hẹp của trang. Ảnh đã có từ các việc trước: `shots/t2-lang-*` (Ngôn ngữ và định dạng) và `shots/t8-*` (Lưu trữ, hộp xác nhận), tối và sáng, 1000 và 375. **Chưa có ảnh** cho trang Nhật ký thao tác và thẻ model có ô khóa.
- Bàn phím chưa bấm Tab tay trong app thật; chỉ có test `e26`.

## G5d2: Nhiều cuộc chat, bản nháp và gộp, nén ngữ cảnh

Trạng thái: **bản nháp của robot, còn kiểm tay chờ PO** (thử với model thật, ảnh chụp app thật). Đối chiếu làm ngày 2026-12-15 trên nhánh `issue-338-g5d2-m9-hoan-thien`, dựng từ `staging` 50bff0a (M1 đến M8 đã vào).

### Cách làm

- Test: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` đều qua: **943 test xanh, 0 đỏ, 1 bỏ qua** (E-30, cần Credential Manager thật). Không test khóa nào bị sửa; M9 thêm AD-38, AD-39 (`ahw-core/tests/ad38_cli.rs`) và AD-40 (`assistant.rs`).
- `node tools/app-css/build.mjs --check` qua: `app.css` không đổi.
- Chuỗi: các câu mô tả việc sửa luồng cho nút Hoàn tác (`edit_words`) và lỗi "không có workflow" chuyển vào `strings.rs`; AD-40 quét phần code (không tính test) của `assistant.rs`, không còn chữ tiếng Việt viết thẳng.
- Dòng lệnh: AD-38, AD-39 chạy `ahw` thật với `AHW_SECRETS=memory` và thư mục dữ liệu tạm.

### Yêu cầu của spec (mục 17, 18)

| Mục spec | Chứng minh | Còn thiếu |
|---|---|---|
| 17 Hộp chat nhiều cuộc: danh sách, Chat mới, đổi tên, dừng từng cuộc, thẻ nháp có Gộp, Bỏ nháp, tóm tắt | `assistant.rs` AD-35, AD-36, AD-37, M8; AD-40: mọi `button` có `onclick`, mọi điều khiển có tên truy cập, không lớp rộng cố định, bề rộng hộp theo `100vw` | Chưa bấm tay trong app thật |
| 18 `ahw assistant chats`, `ahw assistant draft <id> --merge/--discard` | AD-38: mới nhất trước, mã, tên, trạng thái (`nghỉ`, `có nháp`, `dở lượt`), số thay đổi, thời gian, che khóa, 50 cuộc hoặc `--all`, không có cuộc thì một dòng; AD-39: gộp tăng `revision` 1, dòng `merge`, `draft.json` mất; bỏ nháp không đổi luồng; mã sai hoặc không nháp báo lỗi; gộp bị chặn nêu khối, nháp còn; thiếu hoặc thừa cờ: lỗi cách dùng (mã 2) | Không |

### Chưa làm hoặc chưa bấm tay

- **Kiểm tay với model thật (PO):** chín mục "Kiểm tay" của `g5d2-tests.md`, nhất là mục 7 (tóm tắt với model thật). Robot không có khóa thật.
- **Ảnh chụp app thật ở hai theme, 1000 x 640 và 375 x 700:** như G5a, robot không điều khiển và chụp được cửa sổ WebView2 trên máy này. M9 không đổi giao diện (chữ trên nút giữ nguyên, chỉ đổi chỗ lấy chuỗi), nên chưa có ảnh mới.
