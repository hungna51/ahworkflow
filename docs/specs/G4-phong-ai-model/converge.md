# G4: Converge (bước 9)

Trạng thái: **chỉ còn T18** (chạy với khóa API thật, cần PO). F1 (nút "Thử kết nối" không báo thành công) đã sửa ở PR #268 và chạy tay lại đạt cả ba kết quả (xem "Chạy lại F1"). Còn 3 lệch nhỏ (F2, F3, F4) chưa có thẻ. Đối chiếu code với `spec.md` và chạy tay trên app thật làm ngày 2026-12-13, lần đầu trên bản dựng debug từ `staging` d5f9a79, lần chạy lại F1 trên `staging` b823b88.

## Cách làm

- Test: `cargo test --workspace` trên d5f9a79: **625 test xanh, 0 đỏ, 0 bỏ qua**. Không test khóa nào bị sửa. Hai test chập chờn đã biết (`t13_02`, `v9_reload_qa`) không đỏ lần này.
- Chạy tay: app thật (`ahw-app.exe` debug) với thư mục dữ liệu riêng (`USERPROFILE` đặt sang thư mục thử, không đụng dữ liệu thật). Không có khóa API thật, nên dùng một máy chủ model giả chạy cục bộ nói giao thức `openai` (lần gọi đầu xin công cụ `read`, lần sau trả lời, chậm 1,2 giây, báo số token 90/12 rồi 160/24). Workflow thử gồm khối Đầu vào nối vào hai khối `ai`: `tomtat` (model `m1` loại openai, skill `tom-tat`, công cụ `read`) và `dich` (model `m2` loại anthropic, biến khóa cố ý không đặt).
- Ảnh chụp app thật nằm ở `shots/b9-*.png`: theme tối và sáng ở 1000 x 640, theme sáng ở 375 x 700. Ảnh chụp của builder (`ai-*`, `g4-cost-*`) có từ trước, không thay thế.

## Yêu cầu của spec

| Mục spec | Chứng minh | Còn thiếu |
|---|---|---|
| 1 Trang Cài đặt > Model và API: thêm, sửa, xóa | `a20_01`, `a20_03`; chạy tay: danh sách, form Thêm model sinh từ `FieldKind`, báo "Bắt buộc nhập" | Không |
| 2 Thử kết nối: thành công, lỗi, thiếu biến | `a20_02`, `a20_ping_real` (không tiêm ping); chạy tay lần hai: thành công, lỗi xác thực 401 (khóa hiện `***`), thiếu biến, đều đúng | Không |
| 3 Lưu có hoàn tác; xóa model đang dùng thì hỏi | `a10`, `a21_01`, `a21_02`; chạy tay: hộp xác nhận nêu "ai / tomtat", có nút Hủy | Không |
| 4 Khối `ai`, nhóm Phòng AI, màu `#7aaaff`, cấu hình | `a12`, `a25`, `a24_01`; chạy tay: nhóm "Phòng AI" ở ngăn Thêm khối, khối xanh, phụ đề tên model, form đủ model, lời nhắc, skill, công cụ, số bước, thời gian | **`retry` không có ô trong Inspector** (F2) |
| 5 Vòng tác nhân | `a01`, `a02`, `a06`; chạy tay: `tomtat` gọi model, gọi công cụ `read`, gọi model lần hai, trả lời, 2 lượt | Không |
| 6 Skill | `a05` (tên có `..` hoặc `/` bị từ chối) | Chạy tay chỉ nạp được skill `tom-tat`, không thử skill thiếu |
| 7, 8, 9 Công cụ plugin, quyền chạy không người, không sửa workflow | `a04`; `plugin.toml` có `[[tool]]` nạp được ở app thật (công cụ `read` chạy, nhật ký có kết quả) | Chạy tay chưa gọi công cụ `irreversible` |
| 10, 11 Hủy, hết giờ, lỗi, 429; song song | `a07`, `a08`, `a13` | Chỉ test, chưa chạy tay |
| 12 Nguồn CLI | `a03_ai_cli` | Chỉ test, chưa chạy tay |
| 13 Nhật ký, Inspector theo thời gian thực, che khóa | `a09`, `a24`; chạy tay: vùng "Nhật ký sự kiện" hiện "gọi công cụ read", "công cụ trả về", "gọi model m1: 160 / 24 token", "AI trả lời xong sau 2 lượt"; thư mục dữ liệu không chứa giá trị khóa thử sau khi chạy | Không |
| 14 Hàng tab Sơ đồ luồng / Model & Chi phí, không dựng tab Quản lý và `•••` | `a22_01` đến `a22_05`; chạy tay: đúng hai tab, không nút giả | Không |
| 15 Thẻ model, bấm khối chuyển model, Gán tất cả, hoàn tác | `a23_01` đến `a23_04`; chạy tay: bấm "dịch" chuyển sang OpenAI, "Gán tất cả khối AI" đổi cả hai khối, **một lần Hoàn tác trả lại đúng** (`m1`/`m2`) | Không |
| 16 Chi phí thật theo model, theo khối, bốn khoảng | `a15`, `a23_05`; chạy tay: 250 token nhập, 36 xuất, $0.0008 (đúng: 250 x 2 + 36 x 8 = 788 micro-đô-la) | Không |
| 17 Chi phí ước tính, có nhãn | `a16`, `a23_06`; chạy tay: nhãn "ước tính", 100 job/tháng cho $0.0788 (đúng 100 x 0,000788), khối `dich` chưa có lịch sử có ô nhập tay | Không |
| 18 Đồng bộ với canvas và Inspector | chạy tay: sau khi gán, phụ đề trên khối đổi theo | Không |
| 19 Lệnh dùng chung | `a10`, `a17`, `a18` | Không |
| 20 Mẫu `7-ai` | `t15_examples` (A-19) | Không |

## Tiêu chí nghiệm thu

| # | Tiêu chí | Chứng minh | Trạng thái |
|---|---|---|---|
| 1 | Trả lời ngay: một `AiCall`, một `AiFinal` | `a01` | Xong |
| 2 | Xin công cụ `read`: đúng thứ tự `AiToolCall`, `AiToolResult`, `AiFinal` | `a02`; chạy tay (nhật ký thật có đủ ba loại, đúng thứ tự) | Xong |
| 3 | `irreversible` không chạy khi chưa bật | `a04` | Xong |
| 4 | Quá số bước, vào retry | `a06`, `a06_ai_timeout_qa` | Xong |
| 5 | Ký tự đặc biệt giữ nguyên | `a05` | Xong |
| 6 | Hủy trong 2 giây, không tiến trình mồ côi | `a13`, `a03` | Xong (chỉ test) |
| 7 | 429 `Retry-After`; 5xx, hết giờ | `a07` | Xong (chỉ test) |
| 8 | Song song 2 với 5 job | `a08` | Xong (chỉ test) |
| 9 | Khóa không xuất hiện trong file nào | `a09`; chạy tay: quét thư mục dữ liệu không thấy giá trị khóa; thiếu biến thì lỗi nêu tên biến (`AHW_FAKE_KEY2`), không nêu giá trị | Xong |
| 10 | Thử kết nối báo ba kết quả | `a20_02`, `a20_ping_real`; chạy tay lần hai trên b823b88: "Kết nối thành công", "Lỗi: model báo lỗi 401: Incorrect API key provided: ***", "Thiếu biến môi trường AHW_FAKE_KEY2" | Xong |
| 11 | Chi phí thật khớp, giá cũ không đổi | `a15`; chạy tay: số khớp; giá nằm trong sự kiện (`price_in`, `price_out` ở mỗi `ai_call`) | Xong |
| 12 | Ước tính trung bình 200, nhập tay | `a16`; chạy tay: nguồn "1 job gần nhất" và "nhập tay" | Xong |
| 13 | Gán tất cả, một lần hoàn tác | `a17`; chạy tay | Xong |
| 14 | Xóa model đang dùng: hỏi, nêu tên khối, khối báo chưa chọn model | `a11`, `a21`; chạy tay: hộp xác nhận | Xong (phần "sau khi xóa" chỉ test) |
| 15 | Giao diện và dòng lệnh cùng kết quả | `a10`, `a17`, `a18` | Xong |
| 16 | Hai theme, 1000 x 640 và 375 x 700, bàn phím | Chạy tay: tối và sáng ở 1000 x 640, sáng ở 375 x 700, không tràn ngang cả trang (bảng chi phí cuộn ngang trong thẻ); bàn phím có `a11y::a26_01` đến `a26_03` | Xong, **bàn phím chưa bấm tay** |
| 17 | Mẫu `7-ai` có `expected/`, mẫu cũ không đổi, CI xanh, không gọi mạng thật | `t15_examples`; 625 test xanh | Xong |

## Lệch tìm được khi chạy tay

**F1, đã sửa ở PR #268 (lệch spec mục 2, tiêu chí 10).** Nút "Thử kết nối" chưa bao giờ báo "kết nối thành công" trong app thật. Với biến môi trường đã đặt, nó luôn báo "Lỗi: chưa có nguồn cho loại model này" (ảnh `b9-dark-1000-13-thu-ket-noi.png`, model OpenAI ở thẻ trên). Nguyên nhân: dịch vụ `ai.ping` chỉ được đăng ký trong test (`crates/ahw-app/src/settings.rs`, dòng 901); không provider nào ở `ahw-core` đăng ký nó (`rg '"ai.ping"'` chỉ thấy chỗ đọc, và chỗ tiêm của test). Chỗ chú thích ở `models.rs` nói "các provider T3, T4, T5 đăng ký" nhưng cả ba thẻ đã xong mà không ai làm. Test khóa A-20 xanh vì nó tiêm một ping giả, nên không bắt được. Hướng sửa: để provider đăng ký `ai.ping` bằng chính code gửi yêu cầu đã có (một yêu cầu ngắn tới model, loại `openai`, `anthropic`, và `cli` chạy lệnh với prompt ngắn), cộng một test mới không tiêm ping, chạy với model giả. Không cần sửa test khóa. Việc này phải xong trước khi chạy T18, vì T18 cần "Thử kết nối" làm bước đầu.

**F2, nhỏ.** `retry` không có ô trong Inspector của khối `ai` (spec mục 4 liệt kê `retry` trong cấu hình). Engine vẫn đọc `retry` từ `workflow.json` nên hành vi đúng, chỉ là người dùng không đặt được bằng giao diện. Khối Chạy Tool của G3 cũng không có ô này (`rg retry` ở `ahw-app` và `registry.rs` không thấy ô nào). Gợi ý: làm một lần cho cả hai khối.

**F3, nhỏ, không thuộc G4.** Cuộn chuột trong ngăn "Thêm khối" vừa cuộn ngăn vừa thu nhỏ canvas (60% xuống 37%, ảnh `b9-light-1000-02b-them-khoi-phong-ai.png`). Ngăn này là của G2c; ghi lại để lên thẻ riêng.

## Chưa làm hoặc chưa bấm tay

- **T18:** chưa chạy với khóa API thật (cần PO đặt khóa vào biến môi trường, một model loại `openai` hoặc `anthropic`). Chạy tay ở đây dùng model giả cục bộ, nên chưa chứng minh được: định dạng yêu cầu khớp API thật, lỗi xác thực thật, token thật.
- Chưa chạy tay: model loại `anthropic` hoặc `cli` (chỉ test), công cụ `irreversible`, hủy job đang chờ model, giới hạn song song, quá số bước, 429. Ảnh Inspector của model `cli` (skill và công cụ bị vô hiệu) chỉ có từ builder (`ai-inspector-cli-*`).
- Bàn phím: chưa bấm Tab tay trong app thật; chỉ có test `a26`.
- Không có ảnh mẫu cho tab Model & Chi phí trong `docs/prototype/screens/` (chỉ có `workflow-toan-man-hinh.png` và `thanh-ben.png`), nên so với mô tả "Mẫu có gì" trong `spec.md` thay vì so ảnh: thẻ model đủ tên, loại, model id, đơn giá, số khối, danh sách khối bấm được; có "Gán tất cả khối AI"; không có tab Quản lý, `•••`, hệ số M1 đến M5 và ô nhập khóa. Nút "+ Thêm Model / API" của mẫu nằm ở Cài đặt (đúng spec mục A1).
- Thẻ #225 (T15, PR #262) vào `staging` khi lượt Review chưa chạy; chỉ có QA v3 đạt và CI xanh. Phần giao diện của nó được chạy tay ở đây nên coi như đã bù.

## Chạy lại F1 (2026-12-13, bản dựng từ `staging` b823b88)

Dựng lại app từ `staging` sau PR #268, thêm một model thứ ba cố ý dùng khóa sai, máy chủ model giả cục bộ trả 401 và echo lại khóa. Bấm "Thử kết nối" ở cả ba model, theme tối và sáng ở 1000 x 640, tối ở 375 x 700 (ảnh `shots/b9-f1-*.png`):

| Model | Kết quả trên màn hình | Đúng spec |
|---|---|---|
| Model giả OpenAI (khóa đặt) | "Kết nối thành công" | Có |
| Model giả Anthropic (biến khóa không đặt) | "Thiếu biến môi trường AHW_FAKE_KEY2" (nêu tên biến, không nêu giá trị) | Có |
| Model giả khóa sai | "Lỗi: model báo lỗi 401: Incorrect API key provided: ***" (máy chủ đã echo khóa, app che thành `***`) | Có, khóa không lộ |

Quét thư mục dữ liệu sau lần chạy: không file nào chứa giá trị của hai khóa thử. Phần nối `provide_ping` ở `main.rs` mà reviewer ghi là chưa có test phủ nay đã được chạy tay trong app thật (cả app và `ahw` đều dựng qua `ai::provide_ping`).

**F4, nhỏ (mới).** Ô "Địa chỉ (endpoint)" là địa chỉ gốc: app tự nối `/chat/completions` (loại `openai`) hoặc `/v1/messages` (loại `anthropic`). Gợi ý của ô không nói vậy. Khi nhập cả đường dẫn đầy đủ (ví dụ `http://127.0.0.1:18080/v1/chat/completions`) máy chủ nhận `/v1/chat/completions/chat/completions`, và với nhà cung cấp thật việc này cho lỗi 404. Sửa gợi ý của ô, hoặc bỏ phần đuôi đã có.

## Việc còn lại để đóng G4

1. PO đặt khóa API vào biến môi trường để chạy T18 (một model loại `openai` hoặc `anthropic`, bắt đầu bằng "Thử kết nối"), ghi kết quả vào mục này.
2. Chạy tay model loại `anthropic` và `cli`, công cụ `irreversible`, bàn phím Tab trong app thật (chưa làm).
3. Quyết định có làm F2, F3, F4 trong G4 hay đưa sang thẻ riêng.
