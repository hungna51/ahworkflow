# G22: kế hoạch, checklist, chia việc

## 1. Cách làm

- Công cụ mới nằm ở `crates/ahw-core/src/assistant/app/`, mỗi nhóm một tệp: `diagrams.rs`, `processes.rs`, `undo.rs` (đợt 1), `orders.rs`, `views.rs` (đợt 2), `config.rs`, `shell.rs`, `viec.rs` (đợt 3). Mỗi tệp tự khai tên, mô tả, đối số của công cụ (`rows()`). `Tools::with_app(AppEnv)` gắn nhóm này; không gắn thì `Tools` như cũ, nên phiên đơn, Điều phối và test cũ không đổi.
- Mức quyền tính theo đối số của từng lần gọi (`Tools::level(name, args)` đã nhận đối số). Mức người dùng đặt trong Cài đặt đổi được mức thường, không nới được mức Hỏi trước.
- Việc chỉ giao diện làm được (mở trang, xuất PNG, mở phiên) đi qua `Host::ui(UiAsk)`. App nhận ở luồng giao diện, trả lời qua một kênh riêng. Hết 20 giây không trả lời thì báo lỗi.
- `UiAsk::Editing(item)` hỏi người dùng có đang sửa dở mục đó không. `UiAsk::Changed(item)` báo màn hình đọc lại.
- Hoàn tác: `app/undo.rs` giữ 50 lần sửa gần nhất trong `assistant/undo.json`. Mỗi lần gồm các tệp với nội dung trước và mã băm sau, hoặc một thao tác ngược gửi cho plugin. Trả lại chỉ khi nội dung hiện tại đúng là bản trợ lý đã ghi.
- `claude::guard::protected` thêm `mo-ta/**`, `quy-trinh/**`, `settings.json`, `assistant/undo.json`, `plugins/**/settings.json`.
- Công cụ workflow cũ: `with_app` cũng bỏ chúng khỏi danh sách và từ chối khi gọi. Mã cũ gỡ ở đợt 2 của G20.
- Bảng việc: `app/viec.rs` liệt kê việc người dùng làm và công cụ tương ứng, hoặc lý do chỉ người làm.

## 2. Công cụ

| Đợt | Công cụ | Mức |
|---|---|---|
| 1 | `diagram_list`, `diagram_get` | Đọc |
| 1 | `diagram_save`, `diagram_restore`, `diagram_export` | Hoàn tác được |
| 1 | `diagram_delete` | Hỏi |
| 1 | `process_list`, `process_get`, `process_try` | Đọc |
| 1 | `process_add`, `process_diagram_save` | Hoàn tác được |
| 1 | `process_rules` | Hoàn tác được; Hỏi khi đụng tới điều kiện đang tự mở hoặc bật tự mở |
| 1 | `process_remove`, `process_run`, `skill_create`, `skill_edit`, `skill_restore` | Hỏi |
| 1 | `undo_change` | Hoàn tác được |
| 2 | `orders_table`, `order_get`, `order_open`, `order_file_open` | Đọc |
| 2 | `order_edit`, `order_file_delete`, `order_message`, `order_react`, `order_send` | Hỏi |
| 2 | `order_views` (gồm màu theo điều kiện), `order_tags` | Theo thao tác |
| 2 | `auto_rules` | Theo thao tác |
| 2 | `order_ai` | Theo thao tác |
| 3 | `open_page`, `settings_get`, `settings_set`, `model_save`, `model_remove`, `model_test`, `files_dock`, `bell`, `app_update`, `chats` | Theo thao tác |

Cài đặt của plugin đi qua `settings_get`, `settings_set` với tên `plugin/<id>/<mục>`; ô bí mật đi qua `set_key`.

Công cụ có `op`: thao tác lạ hoặc thiếu thì tính là Hỏi. Sau khi người dùng đồng ý, thẻ được dựng lại một lần nữa; dữ liệu đã đổi so với thẻ thì không làm.

Khoảng hở đã biết:

- `order_send` chạy đúng mục ở menu bảng Tệp. Plugin Teams hiện trả lời mục đó bằng câu nhắc xác nhận ở tab Đơn, nên bước gửi cuối vẫn do người dùng bấm ở tab Đơn.
- Luật Auto được đọc rồi mới ghi. Người dùng bật luật đúng vào khoảng rất ngắn giữa hai bước thì lần sửa đó không có thẻ hỏi.

## 3. Checklist soát spec

| Câu | Kết quả |
|---|---|
| Mỗi điều kiểm được bằng test hoặc thao tác trên app? | Được |
| Có điều nào trái G19, G20? | Điều 21 thay G19 điều 18, đã ghi trong spec |
| Phiên đơn và Điều phối có thêm quyền không? | Không, chúng dùng bộ công cụ riêng |
| Nội dung ngoài có ra lệnh được cho trợ lý không? | Không có đường mới; việc gửi, xóa, tốn tiền đều có thẻ hỏi |
| Việc xóa có lấy lại được không? | Sơ đồ, quy trình, chế độ xem, luật: được. Tệp đính kèm, tin Teams: không, thẻ ghi rõ |

## 4. Chia việc

1. T1 khung: `AppEnv`, bảng công cụ, mức quyền, ẩn bộ cũ, hoàn tác, `Host::ui/editing/changed`.
2. T2 Mô tả. T3 SKILL. T4 nối giao diện (kênh, làm mới, mở trang, PNG, chạy quy trình).
3. T5 guard. T6 bảng việc và test. T7 bản đợt 1.
4. T8 đợt 2: chạy lệnh tab của plugin; đọc, sửa, chế độ xem, nhãn, màu, Auto, phiên AI. T9 bản đợt 2.
5. T10 đợt 3: cài đặt, model, plugin, tệp, chuông, cập nhật, chat. T11 bản đợt 3.
6. T12 đối chiếu mã với spec.

## 5. Test theo phần sửa

`ahw-core`: `cargo test -p ahw-core --lib assistant::`, `--lib claude::`, `--test all g22`, `--test all as0`, `--test all as2`, `--test all g19_claude`. `ahw-app`: cả gói, vì sửa `main.rs` và trang trợ lý. `cargo fmt --all --check`, `cargo clippy` cho hai gói.
