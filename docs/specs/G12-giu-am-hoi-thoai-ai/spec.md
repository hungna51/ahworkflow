# G12: Giữ ấm bộ nhớ đệm lời nhắc của AI trong 8 giờ (bước 1)

Trạng thái: **bước 1 (Specify), nháp của AI viết lại ngày 16/12/2026 theo ý PO, chờ PO duyệt lại.**

Nguồn:

- Tài liệu của plugin Teams (repo plugin Teams, `docs/decisions.md` quyết định 43, `specs/plugin-teams.md` mục Ngoài phạm vi): "Giữ ấm hội thoại AI 8 giờ" là tính năng của ahworkflow, spec riêng. Con số 8 giờ đến từ đây: người làm đơn nghỉ giữa các lượt sửa trong một ngày làm việc.
- PO nói rõ trong chat ngày 16/12/2026: "giữ ấm" là **giữ ấm bộ nhớ đệm lời nhắc của nhà cung cấp**, giống một tiện ích giữ ấm cho CLI lập trình mà PO đang dùng. Tóm ý PO:
  - Vấn đề: bộ nhớ đệm lời nhắc hết hạn sau 5 phút hoặc 1 giờ tùy kiểu thanh toán. Nghỉ lâu rồi gửi tiếp thì nhà cung cấp ghi lại toàn bộ ngữ cảnh, tốn tiền. Ví dụ của PO: một phiên 330 nghìn token tốn vài đô la chỉ cho một tin ngắn.
  - Tiện ích làm ba việc: (1) cảnh báo trước khi gửi lúc đệm đã nguội, kèm ước tính chi phí ghi lại; (2) giữ ấm trong một khoảng thời gian: gửi ping định kỳ để đệm không hết hạn, có thời hạn, tắt được; (3) tự bật giữ ấm sau khi người dùng vừa trả một lần ghi đệm nguội.
  - Lưu ý của PO: mỗi ping tốn token nên chỉ giữ ấm khi chắc sẽ quay lại; với khóa API thì đệm mặc định chỉ 5 phút, muốn 1 giờ phải đặt; chương trình phải đang chạy thì ping mới hoạt động.
- PO cũng chốt: tính năng áp cho **cả model gọi qua API lẫn model kiểu `cli`** (nối tiếp phiên của CLI).

**Bản nháp trước hiểu sai và đã bị thay.** Nó hiểu "giữ ấm" là giữ hội thoại: job sau nối tiếp trí nhớ của job trước. Nội dung đó không còn trong spec này, xem mục Ngoài phạm vi.

Từ dùng trong tài liệu:

- "Module" là thứ đặt trên canvas (trong code là `block`), theo G6a.
- "Đệm" là bộ nhớ đệm lời nhắc phía nhà cung cấp. Nó lưu phần đầu của lời nhắc. Lần gọi sau có cùng phần đầu thì rẻ và nhanh hơn. Model không nhớ thêm gì.
- "Đệm ấm" là đệm còn hạn. "Đệm nguội" là đệm đã hết hạn: lần gọi kế phải trả tiền ghi lại.
- "Lần gọi thật" là lần gọi model do job hoặc do người dùng gây ra. "Ping" là lần gọi do ứng dụng tự gửi, chỉ để đệm không hết hạn.
- "Đích" là thứ được giữ ấm: một chat của trợ lý nổi, hoặc một module `ai` của một workflow (câu hỏi mở 1).

## Mục tiêu

Người dùng nghỉ giữa chừng rồi quay lại mà không phải trả tiền ghi lại cả ngữ cảnh, và luôn biết mình đang trả bao nhiêu:

- lần gọi model **dùng đệm** ở nơi nhà cung cấp hỗ trợ, và chi phí hiển thị tính **đúng phần đọc đệm, ghi đệm**;
- người dùng **bật giữ ấm** cho một đích trong một khoảng có hạn, mặc định 8 giờ; ứng dụng gửi ping định kỳ; thấy được đang bật, còn bao lâu, đã tốn bao nhiêu; tắt được;
- trước khi gửi tin lúc đệm đã nguội, người dùng được **cảnh báo kèm ước tính chi phí**;
- giữ ấm **không bao giờ tiêu tiền vô hạn**: có hạn, có trần, tự tắt, ứng dụng thoát thì dừng.

Lõi không biết gì về Teams hay đơn hàng.

## Hiện trạng (đọc từ code, nhánh `feat/g8-buoc-9-converge`, 41635b1)

- **Ứng dụng gọi model ở ba nơi**, đều qua `Provider::complete` (`ahw-core/src/ai/provider.rs`):
  - module `ai` trên canvas: `converse` (`ahw-core/src/ai/mod.rs`);
  - trợ lý nổi: vòng lặp của một lượt (`ahw-core/src/assistant/agent.rs`) và lần tóm tắt khi chat dài (`ahw-core/src/assistant/compact.rs`);
  - nút "Thử kết nối": dịch vụ `ai.ping` gửi một tin `ping`, không công cụ (`ai/mod.rs`, `provide_ping`). Nó không liên quan tới giữ ấm.
- **Mỗi lần gọi gửi lại cả hội thoại:** `Request` gồm lời nhắc hệ thống, mọi tin, danh sách công cụ (`ai/provider.rs`, `Request`).
- **Module `ai`: mỗi job một hội thoại mới.** Tin đầu là lời nhắc của module đã thay `{{in.*}}`. Giữa hai job, phần giống nhau chỉ là danh sách công cụ và lời nhắc hệ thống (các skill ghép lại) (`ai/mod.rs`, `converse`, `system`).
- **Trợ lý nổi: hội thoại nhiều lượt, lưu trên đĩa** (`assistant/session.rs`). Ngữ cảnh màn hình của mỗi lượt được chèn ngay trước tin của lượt đó và không vào lịch sử (`assistant/agent.rs`, dòng 262 đến 295). Suy ra: giữa hai lượt, phần đầu lời nhắc lệch nhau từ chỗ chèn này. Chưa đo ảnh hưởng tới đệm.
- **Kiểu `anthropic`:** thân yêu cầu gồm `model`, `max_tokens`, `messages`, `system`, `tools`. **Không có trường đệm nào.** Tìm `cache_control` trong mọi tệp `.rs` của `crates/` không thấy (`ai/provider.rs`, `Anthropic::body`).
- **Kiểu `openai`** (dùng cho cả các endpoint tương thích): thân yêu cầu gồm `model`, `messages`, `tools`. **Không có trường đệm nào** (`ai/provider.rs`, `OpenAi::body`).
- **Số token đọc từ câu trả lời:**
  - `anthropic`: `tokens_in` là **tổng** của `input_tokens`, `cache_creation_input_tokens`, `cache_read_input_tokens`. Ba số không được giữ riêng (`ai/provider.rs`, `parse_anthropic`).
  - `openai`: chỉ đọc `usage.prompt_tokens` và `usage.completion_tokens`. Không đọc số token đệm (`ai/provider.rs`, `parse`).
  - `cli`: cũng cộng ba số như `anthropic` (`ai/provider.rs`, `parse_cli`).
- **Chi phí tính một giá cho mọi token nhập:** `tokens_in × price_in + tokens_out × price_out`. Ở module: sự kiện `AiCall` ghi `tokens_in`, `tokens_out`, `price_in`, `price_out`; báo cáo đọc lại từ `runs/*/events.jsonl` (`ahw-core/src/events.rs`, `ai/cost.rs`, `cost_report`). Ở trợ lý: `cost` trong `agent.rs` và `compact.rs`, ghi vào sự kiện `Assistant` và `Summary` của chat (`assistant/session.rs`). Hệ quả: khi đệm hoạt động, token đọc đệm bị tính đắt hơn thật, token ghi đệm bị tính rẻ hơn thật.
- **Khai báo model không có giá đệm:** `ModelDef` chỉ có `price_in`, `price_out`, `context_tokens`, `max_parallel` (`ai/models.rs`).
- **Kiểu `cli`:** mỗi lần gọi chạy một tiến trình mới trong thư mục làm việc. Lời nhắc hệ thống và mọi tin nối thành một đoạn chữ, đưa qua stdin. Công cụ của module bị bỏ qua. Chỉ đọc `result` và `usage` của JSON. **Không đọc mã phiên, không có cách nối tiếp phiên** (`ai/provider.rs`, `Cli`, `parse_cli`).
- **Không có việc định kỳ theo phút hay giờ.** Chỉ có các vòng thăm dò ngắn (50 ms đến 1 giây) để theo dõi engine và trợ lý (`ahw-app/src/run.rs`, `ahw-core/src/engine.rs`, `ahw-core/src/engine/listening.rs`).
- **Đóng cửa sổ chỉ ẩn xuống khay**, ứng dụng vẫn chạy. Thoát qua menu khay; đang có workflow chạy thì có hộp hỏi (`ahw-app/src/tray.rs`).
- **Giới hạn gọi song song** tính theo model (`ai/limits.rs`).
- **Che bí mật:** mọi lỗi của nhà cung cấp đi qua `redact`, khóa API thành `***` (`ai/provider.rs`). Trợ lý có `Redactor` che khóa trước khi ghi chat (`assistant/redact.rs`).
- **Chưa kiểm:**
  - trợ lý nổi có cho chọn model kiểu `cli` không (mã gọi `provider_for` cho mọi kiểu, giao diện chọn model chưa đọc);
  - bảng thuộc tính của module `ai` và tab Chi phí trong `ahw-app` (chỉ đọc tên hàm của `model_cost.rs`);
  - lịch kiểm bản cập nhật (`ahw-app/src/update.rs`) có phải việc định kỳ không;
  - lệnh `ahw` chạy workflow không mở ứng dụng thì gọi model qua đường nào;
  - `ai/limits.rs`, `assistant/pool.rs`, `assistant/hub.rs` chưa đọc thân hàm.

### Tài liệu chính thức đã đọc ngày 16/12/2026

Chỉ để định hướng. Bước Plan đọc lại và chốt chi tiết API.

- Kiểu `anthropic` (https://platform.claude.com/docs/en/build-with-claude/prompt-caching):
  - Phải tự xin đệm bằng `cache_control`, ở mức cả yêu cầu hoặc trên từng khối, tối đa 4 điểm.
  - Đệm phủ phần đầu theo thứ tự `tools`, `system`, `messages`.
  - Thời hạn mặc định 5 phút. Có lựa chọn 1 giờ. Mỗi lần đọc đệm thì thời hạn tính lại, không thêm phí ngoài giá đọc.
  - Giá so với giá nhập thường: ghi đệm 5 phút 1,25 lần; ghi đệm 1 giờ 2 lần; đọc đệm 0,1 lần (có ngoại lệ theo model).
  - `input_tokens` chỉ là phần sau điểm đệm cuối. Tổng nhập là tổng ba số. Lời nhắc ngắn hơn mức tối thiểu thì không được đệm và không báo lỗi.
  - Có ví dụ "làm ấm trước" bằng yêu cầu `max_tokens: 0`, không tính token xuất.
- Kiểu `openai` (https://developers.openai.com/api/docs/guides/prompt-caching):
  - Phần đầu phải đủ dài (1.024 token với các model mới nhất).
  - Model mới: ghi đệm 1,25 lần cho thời hạn mặc định 30 phút; đọc đệm 0,1 lần; mỗi lần đọc kéo hạn ít nhất 30 phút.
  - Model cũ hơn: không tính phí ghi; thời hạn theo `prompt_cache_retention`, kiểu mặc định giữ khoảng 5 đến 10 phút không dùng, tối đa 1 giờ.
  - Số token đệm báo trong `usage` (trang này dùng tên trường của API Responses).
- CLI (https://code.claude.com/docs/en/headless):
  - `claude -p` nối tiếp phiên bằng `--continue` hoặc `--resume <mã phiên>`.
  - `--output-format json` trả mã phiên, `usage` và `total_cost_usd`. Số tiền là ước tính phía máy khách, và là tổng cả phiên khi nối tiếp.

### Điều chưa biết, phải kiểm ở bước Plan bằng tài liệu chính thức

- CLI dùng đệm 5 phút hay 1 giờ, và có khác nhau theo kiểu thanh toán không (ý PO nêu, trang đã đọc không nói).
- Một lần chạy CLI nối tiếp phiên với lời nhắc ngắn có làm mới đệm của phiên không, và có thêm lượt vào phiên không.
- Tên trường token đệm trong câu trả lời `chat/completions` (đường ứng dụng đang gọi). Trang đã đọc chỉ nêu tên của API Responses.
- Các endpoint tương thích `openai` khác (ví dụ model chạy trên máy) có đệm không, báo số thế nào.
- Mức tối thiểu để được đệm của từng model kiểu `anthropic`. Ngoại lệ giá đọc đệm theo model.
- Yêu cầu `max_tokens: 0` có dùng được với phiên bản API ứng dụng đang gửi không (`anthropic-version` trong `ai/provider.rs`).
- Đệm có dùng chung giữa các hội thoại khác nhau có cùng phần đầu không (cần cho module `ai`: công cụ và skill giống nhau giữa các job).
- Đổi từ đệm 5 phút sang 1 giờ giữa chừng có phải trả một lần ghi mới không.

## Phạm vi

Các điều dưới viết theo đề xuất của AI cho câu hỏi mở 1: đích là một chat của trợ lý hoặc một module `ai`. PO chọn khác thì sửa nhóm B và F.

### A. Dùng đệm và tính chi phí đúng

1. Model kiểu `anthropic`: mọi lần gọi của module `ai` và của trợ lý xin nhà cung cấp đệm phần đầu lời nhắc. Kiểm được: hai lần gọi liền nhau, cùng phần đầu, đủ dài, cách nhau dưới thời hạn đệm thì lần thứ hai báo số token đọc đệm lớn hơn 0.
2. Lời nhắc quá ngắn để được đệm, hoặc nhà cung cấp không đệm: lần gọi chạy bình thường, không lỗi, không cảnh báo.
3. Model kiểu `openai`: ứng dụng đọc số token đọc đệm và ghi đệm khi câu trả lời có báo. Không báo thì coi là 0.
4. Mỗi lần gọi model được ghi riêng bốn số: token nhập thường, token ghi đệm, token đọc đệm, token xuất.
5. Mỗi model có thêm hai giá, tính bằng USD mỗi triệu token: giá ghi đệm và giá đọc đệm. Để trống thì bằng giá nhập (câu hỏi mở 5).
6. Chi phí của một lần gọi bằng tổng của bốn số token, mỗi số nhân giá của nó. Áp cho tab Chi phí của workflow và chi phí của từng chat trợ lý.
7. Tab Chi phí và chi phí của chat hiện thêm số token đọc đệm và ghi đệm.
8. Lần gọi đã ghi trước tính năng này (không có số đệm) vẫn đọc được và cho ra đúng số tiền như hôm nay.

### B. Bật và tắt giữ ấm

9. Giữ ấm bật cho từng đích. Mặc định tắt ở mọi nơi. Chỉ người dùng bật, bằng một thao tác rõ ràng: nút trong cửa sổ chat của trợ lý; nút trên module `ai` của workflow đang mở.
10. Lúc bật, người dùng chọn thời hạn từ 30 phút đến 8 giờ. Mặc định 8 giờ (nguồn: tài liệu plugin Teams). Giới hạn 30 phút và 8 giờ: AI đề xuất, chưa có nguồn.
11. Trước khi bật, ứng dụng hiện ước tính: số ping tối đa, chi phí mỗi ping, tổng chi phí tối đa của cả thời hạn, và chi phí của một lần ghi lại đệm nguội để so sánh. Người dùng xác nhận thì mới bật.
12. Chỉ bật được khi đủ hai điều: model của đích có báo số token đệm; lần gọi thật gần nhất của đích có token đọc đệm hoặc ghi đệm lớn hơn 0. Thiếu thì nút mờ và nói lý do.
13. Đang bật thì người dùng thấy ngay tại đích: đang giữ ấm, còn bao lâu, đã gửi mấy ping, đã tốn bao nhiêu tiền.
14. Có một chỗ liệt kê mọi đích đang giữ ấm của cả ứng dụng, mỗi dòng có nút tắt.
15. Người dùng tắt được bất kỳ lúc nào. Sau khi tắt không còn ping nào được gửi.
16. Hết thời hạn thì giữ ấm tự tắt. Không tự gia hạn. Muốn tiếp phải bật lại bằng tay.

### C. Ping

17. Ping gửi lại đúng phần đầu lời nhắc của lần gọi thật gần nhất của đích, và xin câu trả lời ngắn nhất mà nhà cung cấp cho phép.
18. Ping không đổi gì ở đích: không thêm tin vào chat, không tạo job, không ghi ra cổng nào, không chạy công cụ nào. Câu trả lời của ping bị bỏ.
19. Khoảng cách giữa lần gọi gần nhất (thật hoặc ping) và ping kế luôn ngắn hơn thời hạn đệm của model. Con số chốt ở Plan. Gợi ý: 4 phút cho đệm 5 phút, 50 phút cho đệm 1 giờ (AI đề xuất, chưa có nguồn).
20. Mỗi lần gọi thật của đích làm đồng hồ ping tính lại từ đầu. Đang có lần gọi thật của đích thì không gửi ping.
21. Ping tuân giới hạn gọi song song của model như mọi lần gọi khác.
22. Sau một lần gọi thật mới (tin mới, chat vừa được tóm tắt, skill hoặc công cụ đổi), ping kế dùng phần đầu của lần gọi thật mới nhất. Đích đổi sang model khác thì giữ ấm tắt.
23. Cửa sổ ẩn xuống khay: ping vẫn chạy. Ứng dụng thoát: không ping nào được gửi. Mở lại ứng dụng: mọi giữ ấm đều ở trạng thái tắt, không tự bật lại.
24. Thoát ứng dụng lúc có đích đang giữ ấm: hộp hỏi khi thoát nói rõ giữ ấm sẽ dừng.
25. Tới giờ ping mà đã quá thời hạn đệm kể từ lần gọi gần nhất (máy ngủ, mất mạng lâu): không gửi ping, giữ ấm tắt, lý do "đệm đã nguội".

### D. An toàn chi phí

26. Mỗi lần bật có một trần chi phí. Mặc định 2 USD (AI đề xuất, chưa có nguồn), sửa được lúc bật. Ping kế sẽ làm tổng vượt trần thì không gửi, giữ ấm tắt.
27. Mỗi lần bật có một trần số ping, bằng số ping tối đa đã hiện ở điều 11. Không bao giờ gửi quá số đó.
28. Ping báo token đọc đệm bằng 0 (trượt đệm, tức vừa trả một lần ghi): giữ ấm tắt ngay, không gửi ping nào nữa.
29. Ping lỗi (mạng, bị giới hạn, hết giờ): không gửi lại ngay. Hai ping liền nhau lỗi thì giữ ấm tắt (AI đề xuất, chưa có nguồn).
30. Cả ứng dụng giữ ấm tối đa 3 đích cùng lúc (AI đề xuất, chưa có nguồn). Bật đích thứ tư bị từ chối kèm lý do.
31. Mọi ping được tính vào chi phí, ở cùng nơi với lần gọi thật của đích (chi phí của chat; tab Chi phí của workflow), trên một dòng riêng "giữ ấm" để không lẫn với lần gọi thật.
32. Mỗi lần giữ ấm tự tắt (hết hạn, chạm trần, trượt đệm, lỗi, đệm nguội, đổi model) để lại một thông báo người dùng thấy được: lý do, số ping đã gửi, tổng tiền đã tốn.

### E. Cảnh báo đệm nguội

33. Trợ lý: người dùng gửi tin lúc đệm của chat đã nguội, và ước tính chi phí ghi lại từ 0,10 USD trở lên (AI đề xuất, chưa có nguồn): ứng dụng hỏi trước khi gửi, kèm số tiền ước tính. Người dùng chọn gửi hoặc hủy. Hủy thì tin còn nguyên trong ô soạn.
34. Ước tính bằng tổng token nhập của lần gọi thật gần nhất nhân giá ghi đệm của model. Giao diện ghi rõ đây là ước tính.
35. Không cảnh báo khi: chat chưa có lần gọi nào, model không báo số đệm, hoặc ước tính dưới ngưỡng.
36. Module `ai`: không bao giờ chặn hay hỏi trước một job. Nhật ký của job ghi lần gọi đầu đọc đệm hay ghi đệm, và bao nhiêu token.

### F. Model kiểu `cli`

37. Với model `cli`, ứng dụng không tự xin đệm: CLI tự lo. Số token đọc đệm, ghi đệm và chi phí lấy từ số CLI báo, ghi riêng như điều 4 khi CLI có báo.
38. Giữ ấm cho model `cli` chỉ bật được khi đủ ba điều: CLI trả mã phiên; khai báo model có cách nối tiếp phiên; CLI báo số token đệm. Thiếu thì nút mờ và nói lý do.
39. Giữ ấm cho model `cli` chỉ áp cho chat của trợ lý. Module `ai` chạy model `cli` không bật được, vì mỗi job là một phiên CLI mới (câu hỏi mở 7).
40. Ping của model `cli` là một lần chạy CLI nối tiếp đúng phiên của chat, không chạy trong thư mục làm việc của job nào. Mọi điều ở nhóm C, D và G áp như với model gọi qua API. Nếu ping để lại dấu vết trong phiên của CLI thì hộp xác nhận ở điều 11 phải nói rõ.

### G. Nhật ký và bí mật

41. Mỗi ping có một dòng nhật ký: giờ, đích, model, bốn số token, số tiền, kết quả (trúng đệm, trượt đệm, lỗi). Mỗi lần bật và tắt cũng có một dòng, kèm lý do tắt.
42. Khóa API không xuất hiện trong nhật ký, thông báo hay lỗi của ping. Lỗi của ping được che như lỗi của nhà cung cấp hôm nay. Nhật ký ping không chứa nội dung lời nhắc.

## Không được phá

- **N1.** Đích không bật giữ ấm thì ứng dụng không gửi thêm lần gọi nào so với hôm nay.
- **N2.** Mỗi job của module `ai` vẫn là một hội thoại mới (G4 `spec.md` Q13). Giữ ấm không cho model nhớ thêm gì.
- **N3.** Kiểm cửa sổ ngữ cảnh (95% ở module, nén ở 80% của trợ lý) vẫn dùng tổng token nhập như hôm nay.
- **N4.** Báo cáo chi phí của các run và chat đã có không đổi số tiền.
- **N5.** Nút "Thử kết nối" (`ai.ping`) chạy như hôm nay và không bị tính là ping giữ ấm.
- **N6.** Hủy job, `timeout_s`, `retry`, `max_steps`, `max_parallel` chạy như hôm nay. Ping không làm job lỗi và không làm job bị tính là quá giờ.
- **N7.** Câu trả lời của model cho cùng một lời nhắc không đổi vì có đệm: ứng dụng không sửa nội dung lời nhắc, chỉ thêm dấu xin đệm.
- **N8.** Mọi chỗ đang che bí mật vẫn che. Khóa API vẫn không nằm trong sự kiện, `run.log`, chat.
- **N9.** Lõi và giao diện không có chữ nào riêng của Teams hay đơn hàng.

## Ngoài phạm vi

- **Nối tiếp trí nhớ giữa các job** (job sau nhận lại hội thoại của job trước, khóa hội thoại, hạn giữ hội thoại): nội dung của bản nháp trước. Spec riêng nếu PO cần.
- Tự bật giữ ấm mà không có người bấm, kể cả sau một lần ghi đệm nguội (câu hỏi mở 4).
- Giữ ấm khi ứng dụng đã thoát: dịch vụ nền, tác vụ hẹn giờ của hệ điều hành.
- Ping khi workflow chạy bằng lệnh `ahw` mà không mở ứng dụng (câu hỏi mở 9).
- Sắp lại lời nhắc để tăng tỉ lệ trúng đệm (ví dụ chỗ chèn ngữ cảnh màn hình của trợ lý). Plan chỉ làm phần cần để ping trúng đệm.
- Đổi cách tính ước tính chi phí theo tháng của tab Chi phí.
- Xóa đệm theo yêu cầu, gọi theo lô, và các nền tảng đám mây khác của cùng nhà cung cấp.
- Đệm cho lần tóm tắt chat của trợ lý (`assistant/compact.rs`): chỉ cần tính chi phí đúng theo nhóm A.

## Câu hỏi mở (bước 2), kèm đề xuất của AI

1. **Giữ ấm áp cho cái gì?** Ba ứng viên: (a) một chat của trợ lý nổi; (b) phần đầu cố định (công cụ và skill) của một module `ai`, dùng lại giữa các job; (c) một phiên CLI. *Đề xuất: (a) và (b), bật riêng từng đích; (c) chỉ đi kèm chat của trợ lý.* Lý do: (a) giống hệt tình huống PO mô tả, hội thoại dài và người dùng hay nghỉ. (b) là nơi con số 8 giờ sinh ra (vòng sửa đơn của plugin Teams), nhưng chỉ có lợi khi công cụ và skill của module đủ dài để được đệm, và còn phụ thuộc một điều chưa biết (đệm có dùng chung giữa các hội thoại không). Nếu PO chỉ cần một, AI nghiêng về (b) vì nguồn 8 giờ.
2. **Đệm 5 phút hay 1 giờ cho model kiểu `anthropic`?** Đệm 1 giờ ghi đắt hơn nhưng cần ít ping hơn khoảng 12 lần. *Đề xuất: đích đang giữ ấm dùng 1 giờ, còn lại dùng 5 phút. Chốt sau khi Plan tính bằng giá thật.*
3. **Mặc định 8 giờ, trần 2 USD, tối đa 3 đích có hợp không?** *Đề xuất: giữ 8 giờ theo tài liệu plugin Teams; hai số còn lại PO cho con số.*
4. **Có tự bật giữ ấm sau một lần ghi đệm nguội không** (việc thứ ba PO mô tả)? *Đề xuất: không tự bật. Sau lần ghi nguội, hiện một gợi ý có nút "Giữ ấm"; người dùng bấm thì đi qua hộp xác nhận ở điều 11.* Lý do: tự bật là tự tiêu tiền.
5. **Giá đọc đệm và ghi đệm lấy từ đâu?** *Đề xuất: người dùng nhập như giá nhập, giá xuất; ứng dụng điền sẵn theo hệ số trong tài liệu của nhà cung cấp, sửa được.*
6. **Module `ai`: bật bằng tay mỗi lần, hay cấu hình để tự bật khi job đầu tiên trong ngày chạy?** *Đề xuất: bằng tay ở bản đầu.* Lý do: giữ ấm tự bật theo job khó có trần rõ ràng.
7. **Model `cli`: chấp nhận giới hạn chỉ giữ ấm chat của trợ lý không?** Muốn giữ ấm module `ai` chạy `cli` thì job sau phải nối tiếp phiên của job trước, tức là nội dung của bản nháp cũ. Cũng cần PO cho biết: ping được phép thêm lượt vào phiên CLI không. *Đề xuất: chấp nhận giới hạn ở bản đầu; ping được thêm lượt nếu CLI không có cách khác, và phải báo người dùng.*
8. **Cảnh báo đệm nguội: ngưỡng 0,10 USD có hợp không, có cần lựa chọn "đừng hỏi lại" không?** *Đề xuất: giữ ngưỡng, có lựa chọn tắt cảnh báo trong cài đặt của trợ lý.*
9. **Workflow chạy bằng lệnh `ahw`, không mở ứng dụng, có ping không?** *Đề xuất: không. Chỉ ứng dụng desktop gửi ping.*
