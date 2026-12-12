# Tests G4 (bước 7, bản nháp chờ QA khóa)

Trạng thái: **bản nháp, chờ QA duyệt và khóa** (PO ủy quyền AI duyệt ngày 2026-12-13 khi nào AI khóa thì ghi ở đây). Sau khi khóa: robot viết test code từ bảng này trước, rồi mới viết code; **không sửa bảng này và không sửa test để cho code qua**. Nếu một test cũ đỏ vì G4 thì dừng, lập danh sách test thật sự đỏ và xin PO.

Mọi test dùng **model giả** và **CLI giả** (`tests/support/fake_model.rs`, `ahw-test-plugin`); không gọi mạng thật. Số token do kịch bản quyết định. Cột "Tiêu chí" là số thứ tự trong `spec.md`.

| Mã | Tiêu chí | Ở đâu | Cho thấy |
|---|---|---|---|
| A-00 | 17 | `tests/a00_fake_model.rs` | Máy chủ giả chạy đúng kịch bản `openai` và `anthropic`: trả lời cố định, xin công cụ, 429 kèm `Retry-After`, 500, chậm. |
| A-01 | 1 | `tests/a01_ai_plain.rs` | Khối `ai` model giả trả lời ngay: cổng `out` đúng văn bản; nhật ký có đúng một `AiCall` với token nhập và xuất theo kịch bản, và một `AiFinal`. |
| A-02 | 2 | `tests/a02_ai_tool.rs` | Loại `anthropic`: model xin công cụ `read` rồi trả lời; nhật ký có `AiToolCall`, `AiToolResult`, `AiFinal` đúng thứ tự; kết quả công cụ có trong yêu cầu gọi tiếp. Lặp lại cho `openai`. |
| A-03 | 1, 6 | `tests/a03_ai_cli.rs` | Model loại `cli`: prompt qua stdin, trả lời ra `out`; có `usage` thì ghi token, không có thì 0; `tools` bị bỏ qua. Hủy khi CLI chạy: không còn tiến trình con. |
| A-04 | 3 | `tests/a04_ai_levels.rs` | Công cụ `irreversible` không bật `allow_irreversible`: không chạy (không có file nó định ghi), model nhận "không được phép". Bật đúng công cụ đó thì chạy; công cụ không khai báo mức xử lý như `irreversible`. |
| A-05 | 5 | `tests/a05_ai_prompt.rs` | `{{in.data}}` có khoảng trắng, dấu nháy, `;`, `&`, xuống dòng: nội dung prompt nhận nguyên vẹn; không chạy thêm lệnh nào; tên skill chứa `..` hoặc `/` bị từ chối. |
| A-06 | 4 | `tests/a06_ai_steps.rs` | Model giả luôn xin công cụ: dừng ở `max_steps` với lỗi "quá số bước", vào luồng retry của G1 (đúng số lần `retry`); `max_steps` nhỏ hơn số bước cần thì lỗi, đủ thì xong. |
| A-07 | 7 | `tests/a07_ai_retry.rs` | 429 có `Retry-After: 1`: khối đợi từ 1 đến 2 giây rồi xong, không tính thêm một lần retry. 500 và chậm quá `timeout_s` vào luồng retry và hết lượt thì "Lỗi, tạm dừng". |
| A-08 | 8 | `tests/a08_ai_parallel.rs` | `max_parallel` 2, 5 job, mỗi cuộc gọi giả 300 ms: số cuộc gọi đồng thời đo ở máy chủ giả không bao giờ quá 2, cả 5 job xong. |
| A-09 | 9 | `tests/a09_ai_secret.rs` | Đặt biến môi trường khóa có giá trị riêng; sau một lần chạy (cả khi lỗi 401 giả echo khóa) không file nào trong thư mục dữ liệu chứa giá trị đó; thiếu biến thì lỗi nêu tên biến, không nêu giá trị. |
| A-10 | 15 | `tests/a10_models_cmd.rs` | Lớp lệnh `add/update/remove/list_model` đúng, ghi `models.json`, đối tượng thay đổi hoàn tác trả lại trạng thái cũ. |
| A-11 | 14 | `tests/a11_model_remove.rs` | Xóa model đang dùng trả danh sách khối bị ảnh hưởng; sau xóa khối `ai` đó báo "chưa chọn model" khi chạy (lỗi nêu tên khối), khối khác không ảnh hưởng. |
| A-12 | 4 | `tests/a12_ai_register.rs` | Khối `ai` có trong `kinds`, cổng `in` và `out`, cấu hình mặc định đúng; `FieldKind::Model` và `List` mô tả đủ để dựng form; khối cũ không đổi. |
| A-13 | 6 | `tests/a13_ai_cancel.rs` | Hủy job đang chờ model chậm: job dừng trong 2 giây, `Cancelled`, không vào "Lỗi, tạm dừng"; hủy khi công cụ đang chạy: không còn tiến trình con. |
| A-14 | 2, 4 | `tests/a14_ai_window.rs` | Số token nhập báo ở lần gọi trước vượt 95% `context_tokens`: lỗi "vượt cửa sổ ngữ cảnh", không gọi tiếp. |
| A-15 | 11 | `tests/a15_cost_report.rs` | Chi phí thật bằng tổng token đã ghi x đơn giá (kiểm với số dựng sẵn, làm tròn 4 chữ số); khoảng "hôm nay / 7 ngày / tất cả" loại đúng sự kiện; đổi đơn giá model sau đó thì chi phí các lần chạy cũ không đổi. |
| A-16 | 12 | `tests/a16_cost_estimate.rs` | Lịch sử 3 job (100, 200, 300 token nhập) cho trung bình 200; không có lịch sử thì dùng số nhập tay; lấy tối đa 50 job gần nhất; job lỗi (không có `AiFinal`) không vào trung bình. |
| A-17 | 13 | `tests/a17_assign.rs` | `assign_all` đổi `model` của mọi khối `ai` trong workflow, một lần hoàn tác trả lại hết; `assign_model` một khối; khối loại khác không bị đổi. |
| A-18 | 15 | `tests/a18_cli_bin.rs` | `ahw model list/add/remove`, `ahw cost`, `ahw assign` cho cùng kết quả với lớp lệnh (cùng số liệu). |
| A-19 | 17 | `tests/t15_examples.rs` (thêm mẫu) | `examples/7-ai` chạy với model giả ra đúng `expected/`; các mẫu cũ không đổi kết quả. |
| A-20 | 1, 10 | `crates/ahw-app/src/settings.rs` (test) | Trang Model và API dựng được danh sách, form thêm/sửa theo `FieldKind`, nút Thử kết nối báo ba kết quả: thành công, lỗi xác thực, thiếu biến môi trường. |
| A-21 | 14 | `crates/ahw-app/src/settings.rs` (test) | Xóa model đang dùng hỏi xác nhận, nêu tên các khối bị ảnh hưởng; huỷ thì không đổi gì. |
| A-22 | 14 | `crates/ahw-app/src/tabs.rs` (test) | Màn workflow có hai tab "Sơ đồ luồng" và "Model & Chi phí"; không có tab "Quản lý" và nút `•••`; tab đang chọn nhớ theo tab workflow. |
| A-23 | 15-18 | `crates/ahw-app/src/model_cost.rs` (test) | Thẻ model hiện số khối đúng; bấm khối chuyển model; "Gán tất cả khối AI" hoạt động và hoàn tác được; bảng chi phí thật và ước tính hiện đúng số, có nhãn "ước tính"; ô nhập tay chỉ ở khối chưa có lịch sử. |
| A-24 | 4, 13 | `crates/ahw-app/src/inspector.rs` (test) | Form khối AI sinh từ mô tả cấu hình; vùng "Hoạt động" hiện `AiCall`, `AiToolCall`, `AiToolResult`, `AiFinal`; model `cli` thì hai ô skill và công cụ bị vô hiệu kèm ghi chú. |
| A-25 | 4 | `crates/ahw-app/src/canvas/draw.rs`, `palette.rs` (test) | Khối AI vẽ màu `#7aaaff`, phụ đề là tên model hoặc "Chưa chọn model"; ngăn Thêm khối có nhóm Phòng AI; nhóm rỗng không vẽ. |
| A-26 | 16 | `crates/ahw-app/src/a11y.rs` (test) | Mọi điều khiển mới (hàng tab, thẻ model, nút gán, ô số job/tháng, trang Model và API) có tên truy cập và đúng thứ tự Tab; không điều khiển nào chỉ dùng được bằng chuột. |

## Test khóa của G1, G2, G3 phải vẫn xanh
Toàn bộ test hiện có. Dễ bị ảnh hưởng: `v11_catalog`, `registry_*`, test form ở `inspector.rs`, test nhóm của `palette.rs` (P-06), `a11y.rs` (V39). Nếu cần sửa thì dừng và xin PO.

## Kiểm tay (bước 9, không phải test tự động)
Một lần chạy với khóa thật qua biến môi trường (PO cung cấp), một model loại `openai` hoặc `anthropic`; app ở hai theme, 1000 x 640 và 375 x 700.
