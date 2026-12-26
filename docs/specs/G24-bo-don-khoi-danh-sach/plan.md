# G24: kế hoạch và danh sách test

Spec: [spec.md](spec.md). Bản mẫu: [mau.html](mau.html).

## Cách làm

Không thêm kho dữ liệu mới. Trạng thái `Stopped` ở `donai/board.json` đã giấu đơn khỏi danh sách và còn nguyên sau khi tắt mở AHW. Việc mới đưa đơn qua `Queued`, nên đơn tự hiện lại.

| Chỗ | Việc |
|---|---|
| `ahw-core/order_sync.rs` | `is_done(status)`: có Đã hoàn thành, Đã nhập giá hoặc STOP và không còn trạng thái đang làm. `completed(status)`: bỏ trạng thái đang làm, thêm Đã hoàn thành, giữ phần còn lại |
| `ahw-core/donai/teams.rs` | `Teams::statuses()` đọc trạng thái. `Teams::complete(shown)` đọc lại ngay trước khi ghi, khác trạng thái đã hiện cho PO thì không ghi; ghi bằng `sua-don` với tài khoản cửa sổ đơn đang dùng |
| `ahw-app/order_ai/hub.rs` | `clear_order(key)`: hủy việc của đơn còn ở hộp thư đến rồi `stop_order`. `drop_order(key)`: thêm việc từ chối tin đang chờ duyệt hoặc chưa rõ đã gửi. `/dung` từ Teams giữ nguyên |
| `ahw-app/order_ai/now.rs`, `service.rs` | Nhận trạng thái trên Lists của từng đơn. Đơn đã xong mà phiên đã nghỉ thì đặt `Stopped` và không liệt kê |
| `ahw-app/quy_trinh/don.rs`, `bo.rs` (mới) | Cụm nút, menu ⋯, hộp hỏi, dòng báo kết quả |
| `ahw-app/bell.rs` | `drop_fire(id)`: chuông mất nút Chạy của lượt khớp đó |
| `ahw-core/assistant/app` | `process_orders_drop` bỏ dòng "Khớp điều kiện". `order_ai stop` hủy cả việc đang xếp hàng, không từ chối tin chờ duyệt |

## Hệ quả đã chấp nhận

- Đơn đã hoàn thành trên Lists mà PO mở lại phiên, tới lúc phiên dừng ở bước chờ thì lại tự ra khỏi danh sách (spec điều 16).
- Đơn đã tự bỏ thì thôi giữ ấm phiên và thôi dò tin trả lời của lượt check cũ. Tin có tag AI vẫn mở việc như thường.
- Ghi Lists bị quá giờ thì chưa rõ đã ghi chưa: báo lý do, đơn ở lại danh sách. Bấm lại sẽ đọc trạng thái mới trước.

## Test

| Mã | Kiểm | Ở |
|---|---|---|
| G24-01 | `is_done`, `completed` với từng tổ hợp trạng thái | `order_sync.rs` |
| G24-02 | Ghi đủ trạng thái mới, đúng tài khoản; trạng thái vừa đổi thì không ghi; đã xong thì không ghi; lỗi của plugin ra tới người dùng | `donai/teams.rs` |
| G24-03 | Bỏ đơn: câu hỏi cũ, việc xếp hàng, việc chờ hạn mức, tin chờ duyệt, tin chưa rõ; mở lại AHW vẫn không hiện; việc mới thì hiện lại; đơn khác không đổi | `order_ai/drop_tests.rs` |
| G24-04 | Tự bỏ khi đã xong; không tự bỏ khi đang chạy, còn thẻ, còn xếp hàng, còn tin; không đọc được Lists thì giữ nguyên | `order_ai/now.rs`, `drop_tests.rs` |
| G24-05 | Bỏ một lượt khớp chỉ bỏ đúng lượt đó ở chuông | `bell.rs` |
| G24-06 | Dòng nào có Mở, Chạy, ⋯, mục nào trong menu, hỏi gì trước khi bỏ | `quy_trinh/bo.rs` |
| G24-07 | Công cụ `process_orders_drop`: mức, tham số, có trong bảng việc | `tests/g22_workflow.rs` |

Đụng `ahw-core` ở phần dùng chung của trợ lý và Teams, nên chạy `cargo test --workspace`, `cargo fmt --all --check`, `cargo clippy` cho hai gói.
