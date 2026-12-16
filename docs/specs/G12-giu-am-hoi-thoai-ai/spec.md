# G12: Giữ hội thoại AI của một đơn và giữ ấm bộ nhớ đệm trong lúc chờ check

Trạng thái: **bước 1 đến 4 PO duyệt ngày 16/12/2026; bước 5 đến 7 xong, bộ test khóa ngày 16/12/2026.** Các điều 50 đến 57 thêm ở bước 4, điều 34 và 44 sửa ở bước 4; xem `checklist.md`.

Nguồn:

- Lời PO trong chat ngày 16/12/2026: "chỉ cần giữ ấm 1 job, tức là đơn đó làm xong chờ check thì sẽ được giữ ấm để không phải đọc lại toàn bộ dữ liệu khi có kết quả check".
- Tài liệu của plugin Teams (repo plugin Teams): `docs/decisions.md` quyết định 43 (giữ ấm hội thoại AI 8 giờ là tính năng của ahworkflow, spec riêng) và 44 (vòng sửa làm bằng workflow gọi lại chính nó); `specs/plugin-teams.md` các mục CP1 đến CP8 và DV10.
- Hai bản nháp trước của G12, mỗi bản chỉ đúng một nửa nhu cầu:
  - bản "giữ hội thoại theo khóa" đúng phần AI nối tiếp hội thoại, nhưng bỏ phần bộ nhớ đệm và bỏ model kiểu `cli`;
  - bản "giữ ấm bộ nhớ đệm lời nhắc" đúng phần ping và chi phí, nhưng bỏ phần nối tiếp hội thoại và làm thêm cho trợ lý nổi.
  Bản này gộp hai nửa và thay cả hai.

Từ dùng trong tài liệu:

- "Module" là thứ đặt trên canvas (trong code là `block`), theo G6a.
- "Đơn" là một việc mà nhiều job cùng làm. Lõi không biết đơn là gì: nó chỉ thấy một chuỗi gọi là khóa hội thoại.
- "Lượt" là một lần module `ai` chạy xong cho một job: lời nhắc của job, các lần gọi công cụ, câu trả lời cuối.
- "Hội thoại được giữ" là các lượt đã lưu của một khóa, để job sau nối tiếp.
- "Đệm" là bộ nhớ đệm lời nhắc phía nhà cung cấp. Nó lưu phần đầu của lời nhắc; lần gọi sau có cùng phần đầu thì rẻ hơn. "Đệm ấm" là đệm còn hạn. "Đệm nguội" là đệm đã hết hạn: lần gọi kế phải trả tiền ghi lại.
- "Ping" là lần gọi model do ứng dụng tự gửi, chỉ để đệm không hết hạn.
- "Lần giữ ấm" là chuỗi ping của một hội thoại giữa hai lượt.

## Mục tiêu

AI làm xong một đơn, đơn chờ người check, có thể tới 8 giờ. Khi có kết quả check và cần sửa:

- AI **nối tiếp đúng hội thoại của đơn đó**: nó nhớ bản vẽ, tệp đã đọc, công cụ đã chạy. Việc này đúng cả khi lượt sửa chạy ở một job mới của cùng đơn;
- lượt sửa **không phải trả tiền ghi lại cả ngữ cảnh**, vì trong lúc chờ ứng dụng đã gửi ping để đệm không nguội;
- ping **không bao giờ tiêu tiền vô hạn**: có hạn, có trần, tắt được, ứng dụng thoát thì dừng;
- chi phí hiển thị **tính đúng** phần đọc đệm, ghi đệm và mọi ping;
- module không bật tính năng này chạy **y như hôm nay**.

Spec này **đảo quyết định Q13 của G4** (`G4-phong-ai-model/spec.md`: "Mỗi job một cuộc hội thoại mới. Không giữ trí nhớ giữa các job."). Lý do: vòng sửa gọi lại cùng một đơn nhiều lần; bắt AI đọc lại từ đầu mỗi lần thì tốn tiền và chậm. Hành vi của Q13 vẫn là mặc định khi chưa bật.

Lõi và giao diện không có chữ nào riêng của Teams hay đơn hàng.

## Hiện trạng (đọc từ code, nhánh `feat/g8-buoc-9-converge`, ngày 16/12/2026)

- **Một job một hội thoại, chỉ nằm trong bộ nhớ.** `converse` bắt đầu bằng lời nhắc của module đã thay `{{in.*}}`, rồi lặp: gọi model, chạy công cụ, gọi lại. Thử lại bắt đầu từ tin đầu tiên (`ahw-core/src/ai/mod.rs`, chú thích đầu tệp và `converse`).
- **Cấu hình của module `ai`:** `model`, `prompt`, `skills`, `tools`, `allow_irreversible`, `max_steps`, thời hạn (`ai/mod.rs`, `Config`). Không có ô nào về hội thoại hay đệm.
- **Mỗi lần gọi gửi lại cả hội thoại:** lời nhắc hệ thống, mọi tin, danh sách công cụ. Tin có ba loại: người dùng, model, kết quả công cụ (`ai/provider.rs`, `body` của hai kiểu).
- **Cửa sổ ngữ cảnh:** module lỗi khi số token nhập vượt 95% cửa sổ của model (`ai/mod.rs`, `WINDOW_PERCENT`, `check_window`). Module `ai` không tóm tắt hội thoại.
- **Kiểu `anthropic`:** thân yêu cầu gồm `model`, `max_tokens`, `messages`, `system`, `tools`. Không có trường đệm nào. Tìm `cache_control` trong mọi tệp `.rs` của `crates/` không thấy (`ai/provider.rs`, `Anthropic::body`).
- **Kiểu `openai`:** thân yêu cầu gồm `model`, `messages`, `tools`. Không có trường đệm nào (`ai/provider.rs`, `OpenAi::body`).
- **Số token đọc từ câu trả lời** (`ai/provider.rs`): `anthropic` cộng `input_tokens`, `cache_creation_input_tokens`, `cache_read_input_tokens` thành một số (`parse_anthropic`); `cli` cũng cộng ba số (`parse_cli`); `openai` chỉ đọc `usage.prompt_tokens` và `usage.completion_tokens` (`parse`).
- **Chi phí tính một giá cho mọi token nhập.** Sự kiện `AiCall` ghi `tokens_in`, `tokens_out`, `price_in`, `price_out` (`events.rs`). Báo cáo tính `tokens_in × price_in + tokens_out × price_out` (`ai/cost.rs`). Khai báo model chỉ có `price_in`, `price_out` (`ai/models.rs`, `ModelDef`). Hệ quả: khi đệm hoạt động, token đọc đệm bị tính đắt hơn thật, token ghi đệm bị tính rẻ hơn thật.
- **Nhật ký không đủ để dựng lại hội thoại:** `AiToolCall` và `AiToolResult` bị cắt còn 4 KB (`events.rs`).
- **Kiểu `cli`:** mỗi lần gọi chạy một tiến trình mới trong thư mục làm việc của job. Lời nhắc hệ thống và mọi tin nối thành một đoạn chữ, đưa qua stdin. Công cụ của module bị bỏ qua. Tìm `session_id` và `--resume` trong `crates/` không thấy: không có mã phiên, không có cách nối tiếp phiên (`ai/provider.rs`, `Cli`, `parse_cli`).
- **Thư mục làm việc** là `workspaces/<module>/<job>/`. Job sau có thư mục riêng (`engine.rs`, `workspace`).
- **Job đứng chờ plugin, tức "lúc chờ check"** (`engine/parking.rs`):
  - Job chờ theo hai cách: tới một module chờ của plugin, nó không chạy gì và chờ dưới mã job của chính nó; hoặc một module thường của plugin thoát với mã 75 và đưa một khóa, nhiều job có thể chung khóa.
  - Dấu chờ là tệp `state/parked/<module>/<job>.json`, ghi khóa, lý do, giờ bắt đầu. Job vẫn tính là đang chạy dở. Sự kiện là `AwaitingPlugin`.
  - Tiến trình nghe của plugin gửi dòng `resume` kèm khóa thì job chạy tiếp (`Resumed`). Tệp này không có hạn chờ nào.
  - Module `ai` không tham gia việc chờ. Job chờ đã rời module `ai` từ trước. Không có gì trong mã nối một job đang chờ với một hội thoại AI.
- **Lượt sửa là một job mới.** Theo tài liệu plugin Teams (CP8, DV10, quyết định 44): sau khi có phản hồi, workflow gọi lại chính nó với cùng đơn; job gọi không chờ job được gọi. Suy ra: job làm lượt đầu và job làm lượt sửa là hai job khác nhau, tới cùng một module `ai` của cùng một workflow.
- **Lệnh `ahw run`** dựng engine từ cùng lõi, có cùng dịch vụ AI (`ahw-core/src/bin/ahw.rs`).
- **Mỗi workflow một engine:** `EngineLock` không cho hai tiến trình cùng chạy một workflow (`store.rs`).
- **Đóng cửa sổ chỉ ẩn xuống khay**, ứng dụng vẫn chạy. Thoát qua menu khay; đang có workflow chạy thì có hộp hỏi (`ahw-app/src/tray.rs`).
- **Giới hạn gọi song song** tính theo model (`ai/limits.rs`, `max_parallel`).
- **Che bí mật:** lỗi của nhà cung cấp đi qua `redact`, khóa API thành `***` (`ai/provider.rs`).
- **Dọn dữ liệu chạy:** job đã xong cũ hơn 7, 30 hoặc 90 ngày bị dọn (`retention.rs`). Nhập workflow không chép `state/`, `workspaces/`, `runs/` (`catalog.rs`).
- **Chưa kiểm:**
  - bảng thuộc tính của module `ai` và tab Chi phí trong `ahw-app` (chưa đọc mã giao diện);
  - giá trị trong `{{in.*}}` và trong kết quả công cụ có được che bí mật trước khi ghi sự kiện không;
  - ứng dụng có việc định kỳ nào theo phút hay giờ không (bản nháp trước ghi "không có", bản này chưa đọc lại; `ahw-app/src/update.rs` chưa đọc);
  - "module gọi workflow khác" (G11, đang ở bước 1) đã có trong mã chưa. Tìm vài tên có thể có thì không thấy;
  - phần tóm tắt hội thoại của trợ lý nổi (`assistant/compact.rs`) dùng lại được cho module `ai` tới đâu.

### Tài liệu chính thức đã đọc ngày 16/12/2026

Lấy nguyên từ bản nháp "giữ ấm bộ nhớ đệm lời nhắc". Bản này không đọc lại các trang. Chỉ để định hướng; bước Plan đọc lại và chốt chi tiết API.

- Kiểu `anthropic` (https://platform.claude.com/docs/en/build-with-claude/prompt-caching):
  - Phải tự xin đệm bằng `cache_control`, cho cả yêu cầu hoặc trên từng phần của lời nhắc, tối đa 4 điểm.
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

## Phạm vi

### A. Bật và khóa hội thoại

1. Module `ai` có lựa chọn **Giữ hội thoại**, mặc định tắt. Tắt thì module chạy y như hôm nay: không đọc, không lưu hội thoại nào.
2. Module `ai` có ô **khóa hội thoại**: một chuỗi, dùng được `{{in.*}}` như `prompt`. Người dựng workflow đặt vào đó thứ nối các job của cùng một đơn (ví dụ mã đơn). Khóa để trống thì module chạy như chưa bật.
3. Với mỗi job, khóa được tính bằng cách thay `{{in.*}}` bằng dữ liệu của job. Kết quả rỗng, hoặc dài quá 200 ký tự (AI đề xuất, chưa có nguồn): job chạy như chưa bật, và nhật ký của job ghi lý do. Job không lỗi vì việc này.
4. Module `ai` có ô **thời gian giữ**, tính bằng giờ, mặc định 8, nhận số nguyên từ 1 đến 72 (trần 72: AI đề xuất, chưa có nguồn).
5. Một hội thoại được giữ thuộc về đúng một bộ ba: workflow, module `ai`, khóa. Hai module `ai` khác nhau, hoặc hai workflow khác nhau, không dùng chung hội thoại dù trùng khóa (câu hỏi mở 3).

### B. Vòng đời của một hội thoại được giữ

6. Hội thoại bắt đầu được giữ khi lượt đầu xong tại module. Thứ được lưu là trọn lượt: lời nhắc, mọi lần xin công cụ, mọi kết quả công cụ với nội dung đầy đủ, câu trả lời cuối.
7. Job tới module có khóa, và khóa đó có hội thoại còn hạn: yêu cầu gửi model gồm mọi tin của các lượt cũ theo đúng thứ tự, rồi tới lời nhắc của job này như một tin người dùng mới. Job đó là job nào không quan trọng: job mới của cùng đơn nối tiếp được như job cũ.
8. Không có hội thoại được giữ, hoặc nó đã hết hạn: job bắt đầu từ đầu như hôm nay.
9. Lời nhắc hệ thống (skill) và danh sách công cụ luôn lấy theo cấu hình hiện tại của module, không lấy từ lượt cũ.
10. Mỗi lượt xong: hội thoại được lưu lại gồm cả lượt mới, và hạn giữ tính lại từ lúc đó. Hạn tính theo giờ đồng hồ, kể cả lúc ứng dụng đóng. Đổi thời gian giữ có hiệu lực với cả hội thoại đang giữ.
11. Lượt không xong (lỗi, hết giờ, quá số bước, bị hủy, engine dừng giữa chừng): hội thoại được giữ không đổi, hạn không tính lại. Thử lại (`retry`) bắt đầu từ hội thoại được giữ cộng lời nhắc của job, không từ lượt dở.
12. Hội thoại hết hạn không bao giờ được gửi cho model. Nó bị xóa khỏi đĩa trong vòng 1 giờ nếu ứng dụng đang mở hoặc `ahw run` đang chạy workflow đó; nếu không thì bị xóa ở lần kế tiếp ứng dụng mở hoặc workflow được chạy.
13. Model của module lúc job tới khác model của lượt lưu gần nhất, hoặc danh sách công cụ khác lúc lưu: job bắt đầu mới, và hội thoại cũ bị thay khi job xong. Đổi `prompt`, `skills`, `max_steps`, `timeout_s`, `retry` không làm mất hội thoại.
14. Hai job cùng khóa tới cùng một module không bao giờ chạy cùng lúc. Job tới sau chờ job trước xong tại module, rồi nối tiếp hội thoại đã gồm lượt của job trước. Thời gian chờ không tính vào `timeout_s`. Hủy job đang chờ thì nó dừng trong 2 giây. Job khác khóa không chờ nhau.
15. Hội thoại dài quá cửa sổ ngữ cảnh (đề xuất của AI, lấy từ bản nháp trước): trước khi gọi model, nếu các lượt cũ cộng lời nhắc mới ước tính vượt 80% cửa sổ của model thì phần cũ được tóm tắt bởi chính model đó, phần gần nhất giữ nguyên, và không tách một lần xin công cụ khỏi kết quả của nó. Lần gọi tóm tắt được ghi thành một `AiCall` và tính chi phí. Con số 80% lấy theo trợ lý nổi.
16. Tóm tắt lỗi, hoặc sau khi tóm tắt vẫn vượt: job bắt đầu mới với riêng lời nhắc của nó, nhật ký ghi lý do, job không lỗi. Trong một lượt, luật 95% cửa sổ của G4 vẫn áp như hôm nay.
17. Một hội thoại được giữ không quá 10 MB trên đĩa (AI đề xuất, chưa có nguồn). Lượt mới làm nó vượt mức thì phần cũ được tóm tắt như điều 15 trước khi lưu. Vẫn vượt thì không lưu, hội thoại cũ bị xóa, job vẫn xong, nhật ký ghi lý do.
18. Tệp hội thoại hỏng hoặc không đọc được: job bắt đầu mới, tệp đó bị xóa, job không lỗi.
19. Xóa module `ai` khỏi workflow thì hội thoại của nó bị xóa như điều 12. Hội thoại không đi theo khi nhập hoặc sao chép workflow. Dọn dữ liệu chạy (7, 30, 90 ngày) không làm mất hội thoại còn hạn.
20. Nhật ký của job có một dòng cho biết lượt này **nối tiếp** (kèm khóa và số lượt cũ) hay **bắt đầu mới** (kèm lý do: chưa có, hết hạn, đổi model, đổi công cụ, không đọc được, khóa không hợp lệ, quá dài).

### C. Lưu trên đĩa và bí mật

21. Hội thoại được giữ nằm trong thư mục của workflow, không nằm ở nơi nào khác trên máy, và không gửi đi đâu ngoài nhà cung cấp của model đang dùng. Đường dẫn cụ thể chốt ở Plan.
22. Trước khi ghi ra đĩa, mọi giá trị bí mật ứng dụng biết (khóa API của các model, cài đặt kiểu bí mật của các plugin) bị thay bằng `***` ở mọi chỗ trong hội thoại. Kiểm được: quét mọi tệp của thư mục dữ liệu sau một lần chạy có giữ hội thoại, không thấy bí mật nào. Hệ quả chấp nhận: hội thoại có chỗ bị che thì lượt nối tiếp có thể không trúng đệm.
23. Engine hoặc cả tiến trình bị dừng ở bất kỳ điểm nào: hội thoại trên đĩa hoặc là bản trước lượt đang chạy, hoặc là bản đã gồm trọn lượt đó. Không bao giờ là bản dở.

### D. Đệm và chi phí

24. Model kiểu `anthropic`, module đang bật Giữ hội thoại: mọi lần gọi của module xin nhà cung cấp đệm phần đầu lời nhắc. Thời hạn đệm là 1 giờ khi module bật Giữ ấm, 5 phút khi không bật (con số chốt lại ở Plan bằng giá thật). Kiểm được: hai lần gọi liền nhau, cùng phần đầu, đủ dài, cách nhau dưới thời hạn đệm thì lần thứ hai báo số token đọc đệm lớn hơn 0.
25. Lời nhắc quá ngắn để được đệm, hoặc nhà cung cấp không đệm: lần gọi chạy bình thường, không lỗi, không cảnh báo.
26. Mỗi lần gọi model của module `ai` được ghi riêng bốn số: token nhập thường, token ghi đệm, token đọc đệm, token xuất. Model kiểu `openai`: đọc số token đệm khi câu trả lời có báo; không báo thì coi là 0.
27. Mỗi model có thêm ba giá, tính bằng USD mỗi triệu token: giá đọc đệm, giá ghi đệm, giá ghi đệm 1 giờ. Ứng dụng điền sẵn theo hệ số trong tài liệu nhà cung cấp; người dùng sửa được như giá nhập, giá xuất. Để trống thì bằng giá nhập.
28. Chi phí của một lần gọi bằng tổng các số token, mỗi số nhân giá của nó. Tab Chi phí của workflow hiện thêm số token đọc đệm và ghi đệm. Lần gọi đã ghi trước G12 (không có số đệm) vẫn đọc được và cho ra đúng số tiền như hôm nay.
29. Lượt nối tiếp tới lúc đệm đã nguội (hết hạn đệm, hết trần ping, ứng dụng đã tắt): job vẫn chạy và vẫn nối tiếp nếu hội thoại còn trong hạn giữ. Phần ghi lại đệm được tính vào chi phí của job. Nhật ký của job ghi lần gọi đầu của lượt đọc đệm hay ghi đệm, và bao nhiêu token. Không có hộp cảnh báo, không dừng chờ duyệt.

### E. Ping giữ ấm

30. Module `ai` có lựa chọn **Giữ ấm**, mặc định tắt. Chỉ người dùng bật, bằng tay; ứng dụng không bao giờ tự bật. Lựa chọn này chỉ có tác dụng khi Giữ hội thoại đang bật.
31. Một lần giữ ấm bắt đầu khi một lượt vừa được lưu, nếu đủ ba điều: module đang bật Giữ ấm; lần gọi cuối của lượt đó báo token đọc đệm hoặc ghi đệm lớn hơn 0; chưa đủ số hội thoại được ping cùng lúc (điều 35). Thiếu thì hội thoại vẫn được giữ, không có ping, và giao diện nói lý do.
32. Ping gửi lại đúng phần đầu mà lượt nối tiếp sẽ gửi (công cụ, lời nhắc hệ thống, các lượt đã giữ), và xin câu trả lời ngắn nhất mà nhà cung cấp cho phép. Ping không đổi gì: không thêm tin vào hội thoại, không tạo job, không chạy công cụ, không tính lại hạn giữ. Câu trả lời của ping bị bỏ.
33. Khoảng cách giữa lần gọi gần nhất (thật hoặc ping) và ping kế luôn ngắn hơn thời hạn đệm. Gợi ý 50 phút cho đệm 1 giờ (AI đề xuất, chưa có nguồn); chốt ở Plan. Ping tuân `max_parallel` của model như mọi lần gọi khác.
34. Một lần giữ ấm dừng, và không ping nào được gửi sau đó, khi một trong các việc sau xảy ra:
    - hội thoại hết hạn giữ (mặc định 8 giờ từ lượt gần nhất);
    - ping kế sẽ làm tổng chi phí của lần giữ ấm vượt trần hòa vốn (điều 50) hoặc trần tuyệt đối. Trần tuyệt đối mặc định 0,5 USD, chỉnh được ở module (sửa ở bước 4 theo Q1 của plan);
    - ứng dụng thoát;
    - người dùng tắt Giữ ấm, tắt Giữ hội thoại, hoặc xóa hội thoại;
    - một job cùng khóa bắt đầu lượt mới tại module (lượt sửa đã chạy). Lượt đó xong thì một lần giữ ấm mới bắt đầu theo điều 31, với trần tính lại từ 0;
    - model hoặc danh sách công cụ của module đổi;
    - một ping báo token đọc đệm bằng 0 (trượt đệm, tức vừa trả một lần ghi);
    - hai ping liền nhau lỗi (AI đề xuất, chưa có nguồn). Ping lỗi không được gửi lại ngay;
    - tới giờ ping mà đã quá thời hạn đệm kể từ lần gọi gần nhất (máy ngủ, mất mạng lâu): lý do "đệm đã nguội".
35. Cả ứng dụng ping tối đa 3 hội thoại cùng lúc. Con số chỉnh được trong cài đặt của ứng dụng. Hội thoại thứ tư vẫn được giữ, không được ping, giao diện nói lý do. Không có hàng chờ: nó chỉ được xét lại ở lượt kế của nó.
36. Cửa sổ ẩn xuống khay: ping vẫn chạy. Ứng dụng thoát: không ping. Mở lại ứng dụng: ping chỉ chạy tiếp cho hội thoại còn hạn giữ, module còn bật Giữ ấm, và chưa quá thời hạn đệm kể từ lần gọi gần nhất. Hội thoại khác không được ping cho tới lượt kế.
37. Workflow chạy bằng lệnh `ahw` mà không mở ứng dụng: không ping. Nối tiếp hội thoại vẫn chạy như trong ứng dụng.
38. Mọi ping được tính vào chi phí: tab Chi phí của workflow có một dòng riêng "giữ ấm", không lẫn với lần gọi của job. Mỗi ping có một dòng nhật ký: giờ, module, khóa, model, bốn số token, số tiền, kết quả (trúng đệm, trượt đệm, lỗi). Mỗi lần giữ ấm bắt đầu và dừng cũng có một dòng, kèm lý do dừng.
39. Khóa API không xuất hiện trong nhật ký, thông báo hay lỗi của ping. Lỗi của ping được che như lỗi của nhà cung cấp hôm nay. Nhật ký ping không chứa nội dung lời nhắc.

### F. Model kiểu `cli`

40. Khai báo model kiểu `cli` có thêm phần tùy chọn: cách nối tiếp một phiên theo mã phiên. Ứng dụng đọc mã phiên từ câu trả lời của CLI và nhớ nó theo khóa hội thoại, trong hạn giữ. Lượt nối tiếp chạy CLI nối đúng phiên đó, chỉ đưa lời nhắc mới của job.
41. Không nối tiếp được (CLI không trả mã phiên, model không khai cách nối tiếp, CLI báo không có phiên đó): job chạy như một phiên mới, nhật ký ghi lý do, job không lỗi vì việc này.
42. Với model `cli`, ứng dụng chỉ giữ mã phiên và hạn giữ; nội dung hội thoại nằm trong nơi lưu riêng của CLI. Vì vậy điều 15 đến 17 (tóm tắt, dung lượng) và điều 22 (che bí mật) không áp cho `cli`. Xóa hội thoại chỉ làm ứng dụng quên mã phiên, không xóa tệp của CLI. Giao diện nói rõ các điều này. Các điều 10 đến 14 vẫn áp.
43. Số token và chi phí của model `cli` lấy từ số CLI báo, ghi riêng bốn số như điều 26 khi CLI có báo.
44. Ping cho phiên CLI được làm theo cách plan chọn (K14), không chờ đo trước (PO bỏ đo ngày 16/12/2026). Nếu ping không làm mới được đệm thì ping đầu tiên báo token đọc đệm bằng 0 và lần giữ ấm dừng theo điều 34, nhật ký ghi lý do. CLI không báo số token đệm: không ping, cạnh lựa chọn Giữ ấm giao diện ghi rõ model kiểu `cli` này chỉ nối tiếp phiên, không giữ ấm. (Sửa ở bước 4.)

### G. Giao diện

45. Bảng thuộc tính của module `ai` có: lựa chọn Giữ hội thoại; ô Khóa hội thoại kèm một dòng giải thích (job cùng khóa nối tiếp hội thoại, để trống thì mỗi job bắt đầu từ đầu); ô Giữ trong (giờ); lựa chọn Giữ ấm; ô Trần chi phí ping (USD).
46. Bảng thuộc tính của module `ai` liệt kê các hội thoại module đang giữ. Mỗi dòng có: khóa, còn bao lâu, số lượt, đang giữ ấm hay không (không thì kèm lý do), số ping đã gửi, tiền ping đã tốn, nút xóa. Có nút xóa tất cả. Xóa thì hỏi xác nhận. Job đang chạy không bị ảnh hưởng: lượt của nó vẫn được lưu khi xong.
47. Sau một lượt nối tiếp phải ghi lại đệm nguội, ở module chưa bật Giữ ấm: bảng thuộc tính hiện một dòng gợi ý kèm số tiền đã tốn cho lần ghi đó. Chỉ gợi ý; không tự bật, không mở hộp thoại.
48. Xem và xóa hội thoại đang giữ làm được qua lớp lệnh chung, nên dòng lệnh `ahw` làm được như giao diện.
49. Điều khiển mới dùng được bằng bàn phím và có tên truy cập. Hiển thị đúng ở theme sáng, theme tối và cửa sổ rộng 375 px. Chữ mới trên giao diện dùng "module".


### H. Bổ sung từ bước soát (bước 4)

50. **Trần hòa vốn** (Q1 của plan, PO duyệt): một lần giữ ấm có trần tự tính bằng giá một lần ghi lại đệm nguội trừ phần trả thêm khi ghi đệm 1 giờ thay cho 5 phút, trừ tiếp giá một lần đọc đệm ở lượt nối tiếp (PO chốt ở bước 7), tính theo số token đệm của lượt vừa xong và giá đệm của model (điều 27). Tổng tiền ping của lần giữ ấm sắp vượt mức này thì lần giữ ấm dừng với lý do "giữ ấm không còn rẻ hơn ghi lại". Trần tuyệt đối (điều 34) vẫn áp. Bảng thuộc tính có lựa chọn tắt trần hòa vốn (mặc định bật); tắt thì chỉ còn trần tuyệt đối.
51. Trần tuyệt đối bằng 0: không ping, như chưa bật Giữ ấm, giao diện nói lý do.
52. **Module dựng sẵn "Kết thúc hội thoại"** ("Chốt thêm" 1, Q2, Q3 của plan): cấu hình gồm module `ai` đích (chọn trong các module `ai` của cùng workflow) và khóa (`{{in.*}}` như điều 2). Có một cổng vào và một cổng ra, dữ liệu đi qua không đổi.
53. Job đi qua module này: hội thoại của (module đích, khóa) bị xóa và lần giữ ấm của nó dừng, như người dùng bấm xóa (điều 46). Không có hội thoại nào khớp, hoặc khóa rỗng sau khi thay: không làm gì, job đi tiếp, nhật ký của job ghi lý do. Job không lỗi vì việc này.
54. Module đích không còn trong workflow, hoặc không phải module `ai`: bảng thuộc tính báo lỗi cấu hình; chạy thì job đi tiếp và nhật ký ghi lý do, không xóa gì.
55. **Chạy lại sau khi engine dừng giữa chừng:** lượt của một job đã được lưu nhưng job chưa xong (engine dừng sau khi lưu, trước khi job được ghi là xong) thì khi job đó chạy lại, lượt cuối mang mã của chính job này bị bỏ trước khi nối tiếp. Không có lượt nào được lưu hai lần.
56. **Điều 13 làm rõ:** "đổi model" là đổi model id của module; "đổi danh sách công cụ" là đổi tập tên công cụ module được dùng. Đổi tùy chọn của model (số token xuất tối đa, mức suy luận, chính sách thử lại) không làm hội thoại bắt đầu mới.
57. **Điều 32 làm rõ:** ping không gửi tùy chọn suy luận (thinking) dù module có bật, vì nhà cung cấp không nhận yêu cầu `max_tokens: 0` có thinking. Nếu bỏ thinking làm ping trượt đệm thì điều 34 (ping báo đọc đệm bằng 0) làm lần giữ ấm dừng.
## Không được phá

- **N1.** Mọi test đã khóa trước G12 vẫn qua mà không sửa.
- **N2.** Module `ai` chưa bật Giữ hội thoại, hoặc khóa rỗng: gửi model đúng những yêu cầu như trước G12, và ứng dụng không gửi thêm lần gọi nào.
- **N3.** Module chưa bật Giữ ấm thì không có ping nào cho hội thoại của nó.
- **N4.** Báo cáo chi phí của các run đã có không đổi số tiền.
- **N5.** Nút "Thử kết nối" (`ai.ping`) chạy như hôm nay và không bị tính là ping giữ ấm.
- **N6.** Hủy job, `timeout_s`, `retry`, `max_steps`, `max_parallel` chạy như hôm nay. Ping không làm job lỗi và không làm job bị tính là quá giờ.
- **N7.** Ứng dụng không sửa nội dung lời nhắc để có đệm: chỉ thêm dấu xin đệm.
- **N8.** Mọi chỗ đang che bí mật vẫn che. Khóa API và bí mật của plugin không nằm trong hội thoại trên đĩa, sự kiện, `run.log`, nhật ký ping.
- **N9.** Job đứng chờ plugin (`state/parked/`) chạy như hôm nay. G12 không đọc, không sửa dấu chờ.
- **N10.** Trợ lý nổi chạy và tính chi phí y như hôm nay.
- **N11.** Không test nào gọi API thật. Dùng model giả của G4. Thời gian (8 giờ, chu kỳ ping) được kiểm bằng đồng hồ giả.
- **N12.** Lõi và giao diện không có chữ nào riêng của Teams hay đơn hàng.

## Ngoài phạm vi

- Chat của trợ lý nổi: không giữ ấm, không xin đệm, không đổi cách tính chi phí.
- Cảnh báo đệm nguội dạng hộp thoại, hỏi trước khi gửi, ước tính chi phí trước khi bật.
- Tự bật Giữ ấm theo bất kỳ cách nào.
- Mã hóa hội thoại trên đĩa. Bí mật ứng dụng không biết (ví dụ mật khẩu trong một tệp AI đọc) không che được.
- Ping khi ứng dụng đã thoát: dịch vụ nền, tác vụ hẹn giờ của hệ điều hành. Ping khi chạy bằng lệnh `ahw`.
- Mang tệp trong thư mục làm việc của job trước sang job sau. AI nhớ nội dung tệp đã đọc vì kết quả công cụ nằm trong hội thoại.
- Chia sẻ hội thoại giữa hai module `ai`, giữa hai workflow, hoặc với trợ lý nổi.
- Xem, sửa, xuất nội dung hội thoại đang giữ. Trí nhớ dài hạn, giữ không thời hạn.
- Giữ lượt dở của job lỗi để chạy tiếp từ giữa.
- Module của plugin giữ hội thoại. Chỉ module `ai` dựng sẵn.
- Sắp lại lời nhắc để tăng tỉ lệ trúng đệm. Xóa đệm theo yêu cầu. Gọi theo lô.
- Module gọi workflow khác (G11). G12 không phụ thuộc G11: hai job cùng khóa tới cùng module bằng cách nào cũng nối tiếp được.

## Đã chốt với PO (16/12/2026)

1. **Phạm vi:** chỉ module `ai` trên canvas. Không làm cho chat của trợ lý nổi.
2. **Gồm cả hai phần:** nối tiếp hội thoại theo từng đơn, và ping giữ ấm trong lúc chờ.
3. **Kiểu model:** cả model gọi qua API (`anthropic`, `openai`) lẫn model kiểu `cli`. Với `cli` thì nối tiếp phiên của CLI; ứng dụng nhớ mã phiên theo khóa.
4. **Model kiểu `anthropic`:** đệm 1 giờ trong lúc giữ ấm, 5 phút khi không giữ ấm. Con số chốt lại ở bước Plan bằng giá thật.
5. **Mặc định:** giữ 8 giờ; trần chi phí ping cho một lần giữ ấm 0,5 USD; tối đa 3 hội thoại được ping cùng lúc. Chỉnh được.
6. **Bật giữ ấm bằng tay:** là một lựa chọn ở module `ai`, mặc định tắt; không tự bật theo cách nào khác. Sau một lần ghi đệm nguội: không tự bật, chỉ hiện gợi ý.
7. **Giá đọc đệm và ghi đệm:** ứng dụng điền sẵn theo hệ số trong tài liệu nhà cung cấp; người dùng sửa được như giá nhập, giá xuất.
8. **Lượt sửa tới mà đệm đã nguội** (hết hạn, hết trần, ứng dụng đã tắt): job vẫn chạy và vẫn nối tiếp hội thoại nếu hội thoại còn trong hạn giữ; phần ghi lại đệm được ghi vào chi phí và nhật ký của job. Không có hộp cảnh báo, không dừng chờ duyệt.
9. **Workflow chạy bằng lệnh `ahw`** (không mở ứng dụng desktop): không ping; vẫn nối tiếp hội thoại được.

## Chốt thêm với PO (16/12/2026), thay cho "Câu hỏi còn mở"

1. **Thôi giữ ấm khi đơn xong.** PO: "khi chạy qua module Gửi hoàn thành sẽ có phần tắt giữ ấm". Tức là khi job của đơn đi qua module gửi hoàn thành (module của plugin Teams), hội thoại của đơn đó thôi được ping. Cách một module khác báo cho ứng dụng "hội thoại của khóa này kết thúc" chưa có trong mã: bước Plan phải thiết kế (ví dụ một module dựng sẵn "kết thúc hội thoại" đặt cạnh, hoặc một khai báo trong `plugin.toml` của module) và nói rõ hội thoại bị xóa hay chỉ thôi ping. PO chọn khác đề xuất của AI (không cần biết).
2. **Ping phiên CLI:** PO cho phép thêm một lượt ngắn vào phiên của CLI để giữ ấm. PO hỏi thêm hai điều mà AI CHƯA trả lời được, bước Plan phải kiểm bằng tài liệu chính thức và đo thật: (a) lượt ping thế nào thì tốn ít token nhất; (b) phiên CLI được giữ đệm bao lâu (5 phút hay 1 giờ, có khác theo kiểu thanh toán không). Chưa có hai câu trả lời đó thì chưa bật ping cho `cli`.
3. **Lượt sửa chạy ở đúng module `ai` đã làm lượt đầu** (cùng workflow, cùng module). Hội thoại giữ theo từng module và khóa.

## Điều chưa biết, phải kiểm ở bước Plan bằng tài liệu chính thức

- CLI dùng đệm 5 phút hay 1 giờ, và có khác nhau theo kiểu thanh toán không.
- Một lần chạy CLI nối tiếp phiên với lời nhắc ngắn có làm mới đệm của phiên không.
- CLI nối tiếp phiên có đòi chạy trong cùng thư mục làm việc với lần trước không. Mỗi job đang có thư mục làm việc riêng.
- Khi nối tiếp phiên, `usage` CLI báo là của riêng lần chạy đó hay cộng dồn cả phiên. Trang đã đọc chỉ nói `total_cost_usd` là tổng cả phiên.
- CLI giữ phiên trên đĩa bao lâu; có tới 8 giờ, 72 giờ không.
- Tên trường token đệm trong câu trả lời `chat/completions` (đường ứng dụng đang gọi). Trang đã đọc chỉ nêu tên của API Responses.
- Các endpoint tương thích `openai` khác (ví dụ model chạy trên máy) có đệm không, báo số thế nào, thời hạn bao lâu. Không biết thời hạn thì không tính được chu kỳ ping.
- Mức tối thiểu để được đệm của từng model kiểu `anthropic`. Ngoại lệ giá đọc đệm theo model.
- Yêu cầu `max_tokens: 0` có dùng được với phiên bản API ứng dụng đang gửi không (`ANTHROPIC_VERSION` trong `ai/provider.rs`), và có dùng được khi yêu cầu có `tools` không.
- Đổi từ đệm 5 phút sang 1 giờ giữa chừng (người dùng bật Giữ ấm sau lượt đầu) có phải trả một lần ghi mới không.
- Một ping đọc đệm 1 giờ có kéo hạn thêm 1 giờ không, hay chỉ theo thời hạn mặc định.
- Giá thật của 8 giờ ping với đệm 1 giờ so với một lần ghi lại đệm nguội, cho cỡ hội thoại của một đơn thật. Dùng để chốt quyết định 4 và trần 0,5 USD.
- Model kiểu `anthropic` có nhận lại hội thoại cũ khi lời nhắc hệ thống đã đổi (điều 9) mà không lỗi không. Với `openai` cũng vậy.
