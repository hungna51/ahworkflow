# G4: Phòng AI, Model và Chi phí

Trạng thái: **bước 1 đến 7 xong, đã duyệt và khóa test (2026-12-13)**; bước 8 do robot làm theo thẻ trên board (các quyết định Q1 đến Q14 do AI chốt theo ủy quyền của PO ngày 2026-12-12 "bạn tự quyết các phương án"; PO muốn đổi câu nào thì sửa ở mục Quyết định). Tiếp theo: bước 3 (`plan.md`), 4 (`checklist.md`), 5 và 6 (`tasks.md`), 7 (`tests.md`), mỗi bước một PR riêng.
Nguồn: `docs/decisions.md` (mục Vai trò của AI, Cài đặt, Trợ lý nổi), `docs/spec/AHWorkflow_Spec.md` mục 2.2 và 3, `docs/prototype/ohta_teams_rust_preview.html` (`ROOM_TYPES.ai`, `aiModels`, tab Model & Chi phí), `docs/specs/G1-engine/` đến `G3-tool-duyet-tay/`. Tài liệu này nói G4 **làm gì**, không nói làm thế nào.

## Mục tiêu

Sau G4, một workflow có thể có **Phòng AI**: một khối gọi một model (qua API hoặc qua một CLI agent), được cấp prompt, skill và công cụ riêng, tự suy luận và gọi công cụ cho tới khi ra kết quả, rồi đi tiếp như mọi khối khác. Người dùng khai báo danh sách model một lần, gán khối AI vào model ở tab **Model & Chi phí**, và thấy chi phí thật của các lần chạy cùng chi phí ước tính cho tháng.

## Hiện trạng (đọc từ code, 2026-12-13)

- **Chưa có** loại khối `ai`, chưa có gọi model, chưa có đếm token hay chi phí. Bảng khối có 4 nhóm cộng nhóm Duyệt tay (G3).
- **Đã có dùng được:** giao thức plugin tiến trình (stdin/stdout JSON) và khối Chạy Tool với `{{in.*}}`, hủy job, giết cả cây tiến trình, nhật ký `run.log` (G3); bộ đăng ký khối với mô tả cấu hình sinh form Inspector (`FieldKind` gồm Text, Number, Bool, Choice, Path, Expr, Map); sự kiện job trong `events.jsonl`; hàng đợi, retry, tạm dừng khối lỗi (G1); cửa sổ Cài đặt với thanh trang (hiện 2 trang: Giao diện, Lưu trữ); lớp lệnh chung và hoàn tác (G2).
- **`decisions.md` đã chốt:** mỗi phòng một tác nhân; skill là thư mục có `SKILL.md`; công cụ là plugin, `plugin.toml` khai báo mức rủi ro (đọc, sửa được hoàn tác, không hoàn tác; công cụ không khai báo coi là hỏi trước); chưa hỗ trợ MCP, xét lại ở G4; tác nhân trong phòng AI có được sửa workflow hay không chưa chốt, mặc định không; nơi lưu khóa bí mật chốt ở G5.

## Mẫu có gì

- **Phòng AI** (`ROOM_TYPES.ai`, nhãn `PHÒNG AI`, màu `#7aaaff`): "Chọn Model + Prompt + gắn Tool/Skill để AI tự suy luận và gọi công cụ"; mỗi khối có `model`, `tools`, `qaLevel`, cổng vào "Dữ liệu đầu vào", cổng ra.
- **Tab Model & Chi phí**: ô "Số đơn / tháng" và "Chi tiết / đơn" (đều gắn nhãn MẪU), "Tổng chi tiết ước tính / tháng", "Chi phí API ước tính", "Mức kiểm tra đang chọn"; danh sách thẻ model (tên, nhà cung cấp, model id, `$x/1M`, số khối đang phụ trách, danh sách khối bấm để gán); nút **+ Thêm Model / API** (Tên chế độ, Nhà cung cấp, Model ID, Endpoint, khóa, đơn giá); nút **Gán tất cả khối AI**.
- **Mẫu là mô phỏng:** công thức chi phí là `tổng chi tiết x 0,0098 x hệ số M1..M5`; mức kiểm tra M1..M5 là của bài toán kiểm DXF; khóa API chỉ là ô nhập; không có gọi model thật.
- Nhà cung cấp trong mẫu: Google Gemini, DeepSeek, OpenAI, Anthropic, Local/Ollama, Custom API, và hai CLI agent (`claude -p`, `agy run`).

## Phạm vi

### A. Danh sách model (toàn app)
1. Trang **Cài đặt > Model và API**: thêm, sửa, xóa model. Mỗi model: tên hiển thị, loại nguồn (Q1), model id, địa chỉ (endpoint) nếu cần, **tên biến môi trường chứa khóa** (Q2), đơn giá nhập và đơn giá xuất mỗi 1 triệu token (USD), cửa sổ ngữ cảnh (số token), số cuộc gọi song song tối đa (mặc định 4).
2. Có nút **Thử kết nối** gửi một yêu cầu ngắn và báo thành công, lỗi (kèm lý do) hoặc thiếu biến môi trường. Khóa không bao giờ hiện trong giao diện, nhật ký, sự kiện hay thông báo lỗi.
3. Danh sách lưu trong cài đặt của app, có hoàn tác như các trang Cài đặt khác. Xóa model đang có khối dùng thì hỏi xác nhận và các khối đó báo "chưa chọn model" (không tự đổi sang model khác).

### B. Khối Phòng AI
4. Loại khối mới `ai` (nhóm "Phòng AI", màu `#7aaaff`), đăng ký chung bộ đăng ký. Một cổng vào `in`, một cổng ra `out`. Cấu hình: `model`, `prompt` (có `{{in.*}}` như khối Chạy Tool), `skills` (danh sách), `tools` (danh sách), `max_steps` (mặc định 20), `timeout_s`, `retry`.
5. **Tác nhân.** Mỗi job tới khối: dựng yêu cầu gồm prompt hệ thống (từ skill) và prompt của khối đã thay `{{in.*}}`, gọi model; nếu model xin gọi công cụ thì chạy công cụ, trả kết quả cho model, lặp lại; dừng khi model trả lời cuối không gọi công cụ, hoặc chạm `max_steps` (lỗi "quá số bước"). Dữ liệu ra cổng `out`: văn bản trả lời cuối, hoặc JSON nếu cả trả lời là một JSON hợp lệ (Q4). File mà công cụ ghi vào thư mục workspace của job đi theo như khối khác.
6. **Skill.** Mỗi skill là thư mục `skills/<tên>/SKILL.md` trong thư mục dữ liệu của app (Q5). Nội dung file ghép vào prompt hệ thống. Soạn bằng tay, đọc lại mỗi lần chạy, không cần biên dịch. Skill thiếu hoặc không đọc được là lỗi của khối kèm tên skill.
7. **Công cụ.** Công cụ là plugin của ahw: `plugin.toml` thêm mục `[[tool]]` khai báo tên, mô tả, schema đầu vào, **mức rủi ro** (`read`, `undoable`, `irreversible`) và cách chạy (cùng giao thức tiến trình của G3). Khối chỉ dùng được công cụ có trong `tools` của nó (Q6).
8. **Quyền chạy không người.** Phòng AI chạy khi không ai ngồi xem, nên: `read` và `undoable` chạy thẳng; `irreversible` hoặc không khai báo mức chỉ chạy khi khối bật rõ "cho chạy không hỏi" cho đúng công cụ đó (Q6); ngược lại công cụ bị chặn và model nhận lỗi "không được phép" để tự xử lý.
9. **Không sửa workflow.** Tác nhân trong Phòng AI không có công cụ sửa luồng (Q7).
10. **Hủy, hết giờ, lỗi.** Hủy job hủy cả cuộc gọi đang bay và giết cây tiến trình công cụ (dùng lại G3). Hết `timeout_s`, lỗi mạng, lỗi 5xx, hết hạn mức (429) tính là lỗi của khối, vào luồng retry của G1 (429 đợi theo `Retry-After` nếu có).
11. **Đồng thời.** Số cuộc gọi song song tới cùng một model không vượt giới hạn của model đó; cuộc gọi dư xếp hàng, không bị lỗi.
12. **Nguồn CLI agent.** Model loại CLI chạy một dòng lệnh khai báo sẵn, gửi prompt qua stdin, đọc kết quả từ stdout (ví dụ `claude -p --output-format json`). CLI tự lo công cụ của nó nên khối bỏ qua `tools` và chi phí tính 0 trừ khi CLI trả số token (Q1, Q9).
13. **Nhật ký.** Mỗi bước ghi vào `events.jsonl`: `AiCall { model, tokens_in, tokens_out, cost }`, `AiToolCall { tool, args }`, `AiToolResult { tool, ok, summary }`, `AiFinal`. Inspector hiện theo thời gian thực (lời model, lệnh gọi công cụ, kết quả). Giá trị lấy từ biến môi trường khóa bị thay bằng `***` ở mọi nơi.

### C. Tab Model & Chi phí (trong màn Workflow)
14. Màn workflow có hàng tab: **Sơ đồ luồng** và **Model & Chi phí** (Q10). Không dựng tab "Quản lý" và nút `•••` của mẫu (chưa có tính năng, không vẽ nút giả).
15. Tab hiện: mỗi model đang dùng trong workflow là một thẻ (tên, nhà cung cấp, model id, đơn giá, **số khối** và danh sách khối); bấm một khối để chuyển sang model đó; **Gán tất cả khối AI** cho một model; mọi thay đổi sửa trực tiếp cấu hình `model` của khối và có hoàn tác.
16. **Chi phí thật:** tổng token và tổng chi phí của workflow theo từng model và theo từng khối, trong khoảng "hôm nay / 7 ngày / 30 ngày / tất cả", tính từ `events.jsonl` (không có cơ sở dữ liệu riêng; Q8). Chi phí = token nhập x đơn giá nhập + token xuất x đơn giá xuất; tiền tệ USD.
17. **Chi phí ước tính:** nhập "Số job / tháng"; app lấy trung bình token mỗi job của từng khối AI từ các lần chạy gần nhất (tối đa 50) và nhân với đơn giá; khối chưa có lịch sử cho nhập tay "token nhập / xuất mỗi job". Hiện tổng và từng khối. Nhãn rõ là ước tính. Không có hệ số M1..M5 (Q11).
18. Số liệu đồng bộ tức thì với thẻ khối trên canvas (nhãn model trên khối AI) và Inspector.

### D. Mẫu và dòng lệnh
19. Lệnh trong lớp lệnh chung: liệt kê, thêm, sửa, xóa model; gán model cho khối; xem chi phí (`ahw cost <workflow> [--days N]`). Giao diện và dòng lệnh gọi cùng lớp đó.
20. Mẫu mới `examples/7-ai` dùng một model giả (xem Kiểm thử) và một công cụ; có `expected/`.

## Ngoài phạm vi G4

Trợ lý nổi, nén ngữ cảnh, trí nhớ dài hạn, nhiều cuộc chat song song, bản nháp và gộp tự động (G5). Nơi lưu khóa bí mật trong app (G5; G4 chỉ đọc biến môi trường). Tác nhân sửa workflow. MCP. Chia sẻ tác nhân hay hội thoại giữa các khối AI. Streaming từng chữ ra canvas (Inspector hiện theo từng sự kiện, chưa theo từng chữ). Mức kiểm tra M1..M5 và hệ số chi phí của bài kiểm DXF (là việc của plugin kiểm DXF, không thuộc lõi). Giới hạn ngân sách tự dừng khi quá tiền. Quản lý tab "Quản lý" và Prompt điều phối. Cron (G5). Tiền tệ khác USD.

## Tiêu chí nghiệm thu (đo được)

1. Khối `ai` với model giả trả lời ngay (không gọi công cụ): job ra cổng `out` đúng văn bản; nhật ký có đúng một `AiCall` với token nhập và xuất.
2. Model giả xin gọi công cụ `read`, rồi trả lời: nhật ký có `AiToolCall`, `AiToolResult`, `AiFinal` đúng thứ tự; kết quả công cụ có trong yêu cầu gọi tiếp theo.
3. Công cụ `irreversible` không bật "cho chạy không hỏi": không chạy (kiểm tra bằng việc công cụ không để lại file), model nhận "không được phép". Bật đúng công cụ đó thì chạy.
4. Model giả luôn xin công cụ: dừng ở `max_steps` với lỗi "quá số bước" và vào luồng retry của G1.
5. Lệnh trong `{{in.data}}` có khoảng trắng, dấu nháy, `;`, `&` truyền nguyên vẹn thành nội dung prompt; không chạy thêm lệnh nào.
6. Hủy job đang chờ model: cuộc gọi dừng trong 2 giây, job không vào "Lỗi, tạm dừng". Hủy khi công cụ đang chạy: không còn tiến trình con mồ côi.
7. 429 có `Retry-After`: khối đợi đúng thời gian rồi thử lại, không tính là lần retry thứ hai khi lần sau thành công. 5xx và hết giờ vào luồng retry.
8. Giới hạn song song 2 với 5 job: không bao giờ quá 2 cuộc gọi cùng lúc tới model đó, cả 5 job đều xong.
9. Khóa không xuất hiện ở bất kỳ file nào trong thư mục dữ liệu sau một lần chạy (quét `events.jsonl`, `run.log`, cài đặt); thiếu biến môi trường thì lỗi nêu tên biến, không nêu giá trị.
10. Thử kết nối báo đúng ba kết quả: thành công, lỗi xác thực, thiếu biến môi trường.
11. Chi phí thật của một workflow bằng tổng token đã ghi x đơn giá, kiểm với số liệu dựng sẵn (làm tròn 4 chữ số thập phân); đổi đơn giá model thì chi phí các lần chạy **cũ** không đổi (giá được ghi vào sự kiện lúc gọi).
12. Ước tính: lịch sử 3 job (100, 200, 300 token nhập) cho trung bình 200; không có lịch sử thì dùng số nhập tay; nhãn "ước tính" hiện rõ.
13. Gán tất cả khối AI cho một model: mọi khối `ai` của workflow đổi `model`, một lần hoàn tác trả lại hết.
14. Xóa model đang dùng: hỏi xác nhận; sau xóa các khối hiện "chưa chọn model" và workflow không chạy được tới khi chọn lại (lỗi nêu tên khối).
15. Giao diện và dòng lệnh cho cùng kết quả cho thêm, sửa, xóa, gán model và xem chi phí (test ở `ahw-core` cho lớp lệnh).
16. Chạy thử giao diện ở cả hai theme, cửa sổ 1000 x 640 và 375 x 700 (`CLAUDE.md` bước 9); mọi điều khiển mới dùng được bằng bàn phím.
17. Mẫu `7-ai` chạy được và có `expected/`; các mẫu cũ không đổi kết quả. CI xanh, không có test nào gọi mạng thật.

## Kiểm thử (ràng buộc cho bước 7)

Không test nào gọi API thật. Dùng một **model giả** chạy trong tiến trình test (máy chủ HTTP cục bộ nói đúng giao thức loại nguồn, và một CLI giả) với kịch bản định sẵn: trả lời cố định, xin gọi công cụ, trả 429 có `Retry-After`, trả 500, trả chậm quá hạn. Số token do kịch bản quyết định.

## Quyết định của AI (bước 2, 2026-12-12, theo ủy quyền của PO)

Mỗi câu ghi quyết định và lý do ngắn; PO sửa trực tiếp ở đây nếu không đồng ý.

- **Q1. Loại nguồn model.** Ba loại: `openai` (giao thức chat completions, dùng được cho OpenAI, DeepSeek, Gemini qua địa chỉ tương thích, Ollama/local và API tùy biến), `anthropic` (giao thức Messages), `cli` (một dòng lệnh, prompt qua stdin). Lý do: ba loại phủ hết danh sách của mẫu với ba cách tích hợp; thêm nhà cung cấp riêng khi cần.
- **Q2. Khóa API.** G4 **chỉ đọc khóa từ biến môi trường** có tên khai báo trong model; không nhập khóa trong app. Lý do: `decisions.md` hẹn chốt nơi lưu khóa ở G5; cách này không lưu bí mật lên đĩa và không chặn G5 đổi sau (thêm ô nhập khóa sẽ không phá cấu hình cũ).
- **Q3. Gọi công cụ kiểu nào.** Dùng cơ chế gọi hàm (tool/function calling) có sẵn của giao thức `openai` và `anthropic`; loại `cli` không dùng. Không tự đặt định dạng văn bản riêng. Lý do: đúng chuẩn, ít lỗi phân tích.
- **Q4. Kết quả ra cổng `out`.** Một giá trị: nếu trả lời cuối là JSON hợp lệ thì ra dưới dạng JSON, không thì ra dưới dạng văn bản. Không có chế độ "ép schema đầu ra" trong G4. Lý do: đủ cho khối sau dùng `{{in.*}}`; ép schema thêm sau không phá cũ.
- **Q5. Vị trí skill.** `skills/<tên>/SKILL.md` trong thư mục dữ liệu của app, tách khỏi `assistant/skills/` của Trợ lý nổi (G5). Cả skill chỉ là chữ ghép vào prompt hệ thống, không có phần mở rộng (file kèm, script); giới hạn 20 KB mỗi skill. Lý do: đơn giản, cùng định dạng nên G5 dùng lại được.
- **Q6. Công cụ và quyền.** Khối khai danh sách công cụ được dùng; quyền chạy không người theo ba mức rủi ro của `decisions.md`, công cụ không khai báo coi như `irreversible`; không có hỏi người giữa chừng trong G4 (muốn có người thì đặt khối Duyệt tay trước hoặc sau khối AI). Lý do: khối chạy nền không có chỗ hỏi; Duyệt tay (G3) đã có.
- **Q7. Sửa workflow.** Không. Giữ mặc định của `decisions.md`; chốt lại ở G5 khi làm Trợ lý nổi.
- **Q8. Chi phí lưu ở đâu.** Chỉ trong `events.jsonl` của từng job; giá đơn vị ghi vào sự kiện lúc gọi để đổi giá sau không làm sai lịch sử. Tab Model & Chi phí đọc và cộng lại; số job lớn thì đọc có giới hạn (30 ngày mặc định). Lý do: không thêm kho dữ liệu; engine đã có nhật ký chỉ ghi thêm.
- **Q9. CLI agent.** Chi phí 0 mặc định; nếu CLI trả JSON có trường số token thì dùng. `tools` và `skills` của khối bị bỏ qua với model loại `cli`, Inspector ghi chú rõ điều đó. Lý do: CLI tự có công cụ riêng.
- **Q10. Tab.** Chỉ thêm tab **Model & Chi phí** cạnh **Sơ đồ luồng**. Tab **Quản lý** làm sau khi có tính năng; không vẽ nút giả (cùng nguyên tắc G2c).
- **Q11. Mức kiểm tra M1..M5.** Không đưa vào lõi. Đó là tham số của bài toán kiểm DXF; plugin DXF tự khai báo nếu cần. Chi phí ước tính dựa trên token đo được.
- **Q12. Cửa sổ ngữ cảnh.** Mỗi model khai báo số token. Nếu lịch sử một lần chạy vượt 95% cửa sổ thì lỗi rõ ràng ("vượt cửa sổ ngữ cảnh"); nén tự động làm ở G5 cùng Trợ lý nổi. Lý do: một lần chạy của khối thường ngắn; tránh làm hai lần cơ chế nén.
- **Q13. Mỗi job một cuộc hội thoại mới.** Không giữ trí nhớ giữa các job.
- **Q14. Đặt tên.** Khối "Phòng AI" (nhãn `PHÒNG AI`), mã `ai`, nhóm màu `#7aaaff`; "Model" là một nguồn gọi AI đã khai báo; "Công cụ" là mục `[[tool]]` của plugin; "Skill" là thư mục có `SKILL.md`. Ghi thêm vào `GLOSSARY.md` khi có.

## Chỗ chưa chắc (của người viết spec)

- Chưa đọc hết `engine.rs` và `ahw-app`; "Hiện trạng" đọc từ `registry.rs`, `plugin.rs`, `settings.rs`, `events.rs` và spec G1 đến G3. Bước plan cần đối chiếu: engine có chỗ gọi mạng bất đồng bộ không chặn hàng đợi (G1 chạy tiến trình), và crate HTTP nào dùng được (kiểm `Cargo.toml`, tránh thêm phụ thuộc nặng).
- Tên trường token và cách báo 429 của từng nhà cung cấp (đặc biệt Gemini qua địa chỉ tương thích) chưa kiểm với tài liệu chính thức; bước plan phải đọc tài liệu chính thức trước khi viết.
- Giới hạn 20 KB mỗi skill, 20 bước, 4 cuộc gọi song song, 95% cửa sổ là con số do người viết đặt, chưa có nguồn.
- Công thức chi phí ước tính (trung bình 50 lần gần nhất) là đề xuất; nếu workflow có nhánh rẽ thì khối ít chạy sẽ bị ước tính sai.
- Chưa có phiên bản chạy thật với một nhà cung cấp; kiểm thử chỉ dùng model giả. Cần một lần chạy tay có khóa thật ở bước 9 (PO cung cấp khóa qua biến môi trường).

## Bổ sung từ checklist (bước 4, 2026-12-13)

Bốn mục QA hỏi, áp dụng đề xuất:

- **Hết giờ giữa lúc công cụ đã chạy một phần:** giữ file đã ghi (G1 không tự xóa); job vào luồng retry như mọi lỗi.
- **Retry:** chạy lại cả vòng tác nhân từ đầu; chi phí mọi lần thử đều tính vào tổng.
- **Song song:** giới hạn `max_parallel` tính chung toàn app theo model, không riêng từng workflow.
- **Chi phí khi lỗi giữa chừng:** tính vào chi phí thật (đã phát sinh); chi phí ước tính chỉ lấy job có `AiFinal`.
