# G12: Giữ hội thoại của module AI trong 8 giờ (bước 1)

Trạng thái: **PO duyệt bước 1 (Specify) ngày 16/12/2026, qua việc gộp PR 434. Tiếp theo: bước 2 (Clarify), các câu hỏi mở ở cuối tài liệu chưa có câu trả lời.**

Nguồn: PO chốt lúc bàn plugin Teams rằng giữ ấm 8 giờ là một spec riêng của ahworkflow. Nguyên văn tìm được trong repo `hungna51/ahw-plugin-teams` (các câu trích giữ chữ "khối" của bản gốc):

- `docs/decisions.md` dòng 62: "43. **Giữ ấm hội thoại AI 8 giờ.** Là tính năng của khối `ai` trong AHW; spec riêng ở ahworkflow, không thuộc plugin này."
- `specs/plugin-teams.md` dòng 126, mục Ngoài phạm vi: "Giữ ấm hội thoại AI trong 8 giờ: spec riêng ở ahworkflow."
- `specs/plugin-teams-checklist.md` dòng 29: "| 6 | Giữ ấm hội thoại AI 8 giờ | Tách spec riêng ở ahworkflow |"
- `specs/plugin-teams-tasks.md` dòng 86: "Spec "giữ ấm hội thoại AI" (quyết định 43) chưa viết. Không việc nào ở đây phụ thuộc nó."

Không tài liệu nào trong repo đó giải thích "giữ ấm" là gì, và không chỗ nào nhắc bộ nhớ đệm lời nhắc. Dòng duy nhất khác có "8 giờ" là test M-10 của `specs/plugin-teams-tests.md` (để workflow có job đứng chờ chạy 8 giờ), không liên quan.

Hai cách hiểu:

- **Cách hiểu 1, giữ hội thoại.** Module `ai` lưu lại hội thoại của một việc. Job sau về cùng việc đó, tới trong 8 giờ, nối tiếp hội thoại thay vì bắt đầu từ đầu.
- **Cách hiểu 2, giữ bộ nhớ đệm lời nhắc của nhà cung cấp.** Ứng dụng làm cho phần đầu lời nhắc còn nằm trong bộ nhớ đệm phía nhà cung cấp suốt 8 giờ, để lần gọi sau rẻ và nhanh hơn. Model không nhớ thêm gì.

Spec này viết theo **cách hiểu 1**. Căn cứ: cả bốn chỗ đều ghi "hội thoại AI", không ghi "bộ nhớ đệm". Nhu cầu đi kèm là vòng sửa của plugin Teams (CP8): AI làm một việc, người check trả lời, workflow gọi lại chính nó để AI sửa, và lần sau AI cần nhớ lần trước. Bộ nhớ đệm không cho AI nhớ gì. Cách hiểu 2 là câu hỏi mở số 1.

Trong tài liệu này "module" là thứ đặt trên canvas (trong code là `block`), theo G6a. "Lượt" là một lần module `ai` chạy xong cho một job: lời nhắc của job, các lần gọi công cụ, và câu trả lời cuối. "Hội thoại được giữ" là các lượt đã lưu lại để job sau nối tiếp.

## Mục tiêu

Một module `ai` làm tiếp được việc nó đã làm cho một job trước:

- job sau mang **cùng một khóa** với job trước (ví dụ mã của một việc) thì model nhận lại toàn bộ hội thoại cũ rồi mới nhận lời nhắc mới;
- hội thoại được giữ **8 giờ** kể từ lượt gần nhất, quá hạn thì bị xóa và job sau bắt đầu từ đầu;
- module không bật tính năng này chạy **y như hôm nay**.

Spec này **đảo một quyết định cũ**: G4 `spec.md` Q13 ghi "Mỗi job một cuộc hội thoại mới. Không giữ trí nhớ giữa các job." Lý do đảo: vòng sửa gọi lại cùng một việc nhiều lần, bắt AI đọc lại và làm lại từ đầu mỗi lần thì tốn tiền, chậm, và AI không biết lần trước nó đã làm gì. Quyết định cũ vẫn là mặc định.

Lõi không biết gì về Teams hay đơn hàng. Khóa hội thoại là một chuỗi do người dựng workflow chọn.

## Hiện trạng (đọc từ code, nhánh `feat/g8-b2-dong-thread-sections`, 007939b)

- **Một job một hội thoại, chỉ nằm trong bộ nhớ:** `converse` bắt đầu bằng đúng một tin người dùng là lời nhắc của module đã thay `{{in.*}}`, rồi lặp: gọi model, chạy công cụ model xin, thêm câu trả lời và kết quả công cụ vào danh sách tin, gọi lại. Dừng khi model trả lời mà không xin công cụ, hoặc chạm `max_steps`. Danh sách tin mất khi hàm kết thúc (`ai/mod.rs`).
- **Thử lại bắt đầu từ tin đầu tiên** (chú thích đầu `ai/mod.rs`).
- **Mỗi lần gọi gửi cả hội thoại:** `Request` gồm lời nhắc hệ thống, mọi tin, danh sách công cụ. Tin có ba loại: người dùng, model (chữ và các lần xin công cụ), kết quả công cụ (`ai/provider.rs`, `Request`, `Message`). Kiểu tin này dùng chung cho mọi nhà cung cấp.
- **Lời nhắc hệ thống** là các skill ghép lại, đọc mỗi lần chạy (`ai/mod.rs`, `system`).
- **Nhật ký không đủ để dựng lại hội thoại:** sự kiện `AiCall` chỉ ghi model, số token, giá, thời gian. `AiToolCall` và `AiToolResult` ghi tham số và kết quả đã cắt còn 4096 byte. Câu trả lời cuối chỉ nằm ở cổng `out` (`ai/mod.rs`, `emit`, `cut`).
- **Cửa sổ ngữ cảnh:** từ bước thứ hai, nếu số token nhập của lần gọi trước vượt 95% cửa sổ của model thì module lỗi "vượt cửa sổ ngữ cảnh". Module `ai` không nén hội thoại (`ai/mod.rs`, `check_window`).
- **Trợ lý nổi thì khác:** nó lưu hội thoại vào `assistant/sessions/<id>/events.jsonl`, và tóm tắt phần cũ khi đầy 80% cửa sổ (`assistant/session.rs`, `assistant/compact.rs`). Module `ai` không dùng hai thứ này.
- **Model kiểu `anthropic`:** thân yêu cầu gồm `model`, `max_tokens`, `messages`, `system`, `tools`. Không có trường nào về bộ nhớ đệm lời nhắc (`ai/provider.rs`, `Anthropic::body`). Tìm `cache_control` trong cả `ahw-core` không thấy.
- **Model kiểu `cli`:** mỗi lần gọi chạy một tiến trình mới trong thư mục làm việc của job. Lời nhắc hệ thống và mọi tin được nối thành một đoạn chữ, không ghi ai nói, rồi đưa qua stdin. Công cụ của module bị bỏ qua vì CLI tự có công cụ. Kết quả là trường `result` của JSON, hoặc cả stdout. Không có mã phiên và không có cách nối tiếp phiên của CLI (`ai/provider.rs`, `Cli`, `parse_cli`). Vì CLI không trả lời xin công cụ, module chỉ gọi nó một lần mỗi job.
- **Số token của `cli`** cộng cả token ghi và đọc bộ nhớ đệm do CLI báo (`ai/provider.rs`, `parse_cli`).
- **Giới hạn gọi song song** tính theo model, chung cả ứng dụng (`ai/limits.rs`).
- **Thư mục làm việc** là `workspaces/<module>/<job>/`. Job sau có thư mục riêng, không thấy tệp của job trước (`engine.rs`, `workspace`).
- **Mỗi workflow một engine:** `EngineLock` không cho hai tiến trình cùng chạy một workflow (`store.rs`).
- **Che bí mật:** khóa API bị thay bằng `***` trong lỗi của nhà cung cấp (`ai/provider.rs`, `redact`). Trợ lý có `Redactor` che mọi khóa đã biết trước khi ghi hội thoại (`assistant/redact.rs`).
- **Dọn dữ liệu chạy:** job đã xong cũ hơn 7, 30 hoặc 90 ngày được chuyển vào thùng rác theo lựa chọn của người dùng (`retention.rs`). `catalog::import` không chép `state/`, `workspaces/`, `runs/` (`catalog.rs`).
- **Chưa kiểm:** thân yêu cầu của model kiểu `openai`. `ai/cost.rs` và `ai/models.rs` ngoài danh sách trường của `ModelDef`. Giá trị trong `{{in.*}}` và trong kết quả công cụ có được che bí mật trước khi ghi sự kiện không. `claude -p` có trả mã phiên trong JSON và có cờ nối tiếp phiên không. Bảng thuộc tính của module `ai` trong `ahw-app`.

## Phạm vi

### A. Bật và khóa hội thoại

1. Module `ai` có thêm cấu hình **khóa hội thoại**: một chuỗi, dùng được `{{in.*}}` như `prompt`. Mặc định rỗng.
2. Khóa hội thoại rỗng: module chạy y như hôm nay. Không đọc, không lưu hội thoại nào.
3. Module `ai` có thêm cấu hình **thời gian giữ**, tính bằng giờ, mặc định 8, nhận số nguyên từ 1 đến 72. Giá trị khác được coi là 8.
4. Với mỗi job, khóa được tính bằng cách thay `{{in.*}}` bằng dữ liệu của job. Kết quả rỗng, hoặc dài quá 200 ký tự: job chạy như chưa bật (không đọc, không lưu), và nhật ký của job ghi lý do.
5. Một hội thoại được giữ thuộc về đúng một bộ ba: workflow, module `ai`, khóa. Hai module `ai` khác nhau, hoặc hai workflow khác nhau, không bao giờ dùng chung hội thoại, kể cả khi trùng khóa.

### B. Nối tiếp

6. Job tới module có khóa, và có hội thoại được giữ còn hạn cho khóa đó: yêu cầu gửi model gồm mọi tin của các lượt cũ theo đúng thứ tự, rồi tới lời nhắc của job này như một tin người dùng mới.
7. Không có hội thoại được giữ, hoặc nó đã hết hạn: job bắt đầu từ đầu như hôm nay.
8. Lời nhắc hệ thống (skill) và danh sách công cụ luôn lấy theo cấu hình hiện tại của module, không lấy từ lượt cũ.
9. Job xong tại module (model trả lời cuối): hội thoại được lưu, gồm các lượt cũ cộng trọn lượt mới (lời nhắc, mọi lần xin công cụ, mọi kết quả công cụ với nội dung đầy đủ, câu trả lời cuối). Hạn giữ tính lại từ lúc này.
10. Job không xong tại module (lỗi, hết giờ, quá số bước, bị hủy, engine dừng giữa chừng): hội thoại được giữ **không đổi**, và hạn giữ không tính lại. Lượt dở không được lưu.
11. Module thử lại (`retry`), hoặc chạy lại sau khi engine dừng: bắt đầu lại từ hội thoại được giữ cộng lời nhắc của job, không từ lượt dở.
12. Hai job cùng khóa tới cùng một module: không bao giờ chạy cùng lúc. Job tới sau chờ job trước xong tại module rồi mới bắt đầu, và nối tiếp hội thoại đã gồm lượt của job trước. Thời gian chờ không tính vào `timeout_s`. Hủy job đang chờ thì nó dừng trong 2 giây.
13. Job khác khóa không chờ nhau.
14. Nhật ký của job có một dòng cho biết lượt này **nối tiếp** (kèm khóa và số lượt cũ) hay **bắt đầu mới** (kèm lý do: chưa có, hết hạn, đổi model, đổi công cụ, không đọc được, khóa không hợp lệ).

### C. Hết hạn và xóa

15. Hạn giữ tính theo giờ đồng hồ kể từ lần lưu gần nhất, kể cả lúc ứng dụng đóng và lúc workflow dừng.
16. Hội thoại hết hạn không bao giờ được gửi cho model.
17. Hội thoại hết hạn bị xóa khỏi đĩa trong vòng 1 giờ nếu ứng dụng đang mở hoặc `ahw run` đang chạy workflow đó. Nếu không thì bị xóa ngay lần kế tiếp ứng dụng mở hoặc workflow được chạy.
18. Đổi thời gian giữ có hiệu lực với cả hội thoại đang giữ: hạn luôn là lần lưu gần nhất cộng thời gian giữ hiện tại của module.
19. Xóa module `ai` khỏi workflow: mọi hội thoại được giữ của nó bị xóa trong vòng 1 giờ như điều 17. Xóa workflow thì hội thoại đi theo thư mục workflow.
20. Hội thoại được giữ không đi theo khi nhập hoặc sao chép workflow sang thư mục khác.
21. Dọn dữ liệu chạy (7, 30, 90 ngày) xóa job cũ không làm mất hội thoại còn hạn. Hội thoại không phụ thuộc vào việc job trước còn hay không.

### D. Hội thoại dài, đổi model, đổi công cụ

22. Module không lỗi "vượt cửa sổ ngữ cảnh" chỉ vì các lượt cũ dài. Trước khi gọi model, nếu các lượt cũ cộng lời nhắc mới ước tính vượt 80% cửa sổ của model thì phần cũ được **tóm tắt** bởi chính model đó, phần gần nhất giữ nguyên, và không bao giờ tách một lần xin công cụ khỏi kết quả của nó. Lần gọi tóm tắt được ghi thành một `AiCall` và tính chi phí.
23. Tóm tắt lỗi, hoặc sau khi tóm tắt vẫn vượt: job bắt đầu mới với riêng lời nhắc của nó, và nhật ký ghi lý do. Job không lỗi vì việc này.
24. Trong một lượt, luật 95% cửa sổ của G4 vẫn áp như hôm nay.
25. Model của module lúc job tới khác model của lượt được lưu gần nhất (khác mã model trong danh sách model): bắt đầu mới. Hội thoại cũ bị thay bằng hội thoại mới khi job xong.
26. Danh sách công cụ của module lúc job tới khác lúc lưu: bắt đầu mới, như điều 25.
27. Đổi `prompt`, `skills`, `max_steps`, `timeout_s`, `retry` không làm mất hội thoại.
28. Một hội thoại được giữ không quá 10 MB trên đĩa. Lượt mới làm nó vượt mức thì phần cũ được tóm tắt như điều 22 trước khi lưu. Vẫn vượt thì không lưu, hội thoại cũ bị xóa, job vẫn xong, nhật ký ghi lý do.
29. Tệp hội thoại hỏng hoặc thuộc phiên bản định dạng không đọc được: bắt đầu mới, tệp đó bị xóa, job không lỗi.

### E. Model kiểu `cli`

30. Với model kiểu `cli`, G12 **không giữ** hội thoại: module chạy như chưa bật, kể cả khi khóa hội thoại có giá trị. Nhật ký của job ghi lý do. (Xem câu hỏi mở số 2.)
31. Bảng thuộc tính ghi rõ điều 30 cạnh ô khóa hội thoại khi module đang dùng model kiểu `cli`.

### F. Bí mật và dữ liệu trên đĩa

32. Hội thoại được giữ nằm trong thư mục của workflow, không nằm ở nơi nào khác trên máy và không gửi đi đâu ngoài nhà cung cấp của model đang dùng.
33. Trước khi ghi ra đĩa, mọi giá trị bí mật ứng dụng biết (khóa API của các model, cài đặt kiểu bí mật của các plugin) bị thay bằng `***` ở mọi chỗ trong hội thoại.
34. Quét mọi tệp trong thư mục dữ liệu sau một lần chạy có giữ hội thoại: không thấy khóa API hay bí mật của plugin nào.
35. Bảng thuộc tính của module `ai` hiện số hội thoại đang giữ và có nút "Xóa hội thoại đang giữ". Bấm thì hỏi xác nhận rồi xóa hết hội thoại của module đó. Job đang chạy không bị ảnh hưởng, lượt của nó vẫn được lưu khi xong.
36. Việc ở điều 35 làm được qua lớp lệnh chung, nên dòng lệnh `ahw` làm được như giao diện.

### G. Chi phí và giao diện

37. Mỗi lần gọi model vẫn ghi `AiCall` như hôm nay. Token nhập của lượt nối tiếp gồm cả các lượt cũ, nên chi phí thật phản ánh đúng việc giữ hội thoại.
38. Bảng thuộc tính của module `ai` có ô "Khóa hội thoại" và ô "Giữ trong (giờ)". Ô khóa có dòng giải thích ngắn: job cùng khóa sẽ nối tiếp hội thoại, để trống thì mỗi job bắt đầu từ đầu.
39. Chữ mới trên giao diện dùng "module", không dùng "khối". Điều khiển mới dùng được bằng bàn phím và có tên truy cập. Hiển thị đúng ở theme sáng, theme tối và cửa sổ rộng 375 px.
40. Mẫu `examples/7-ai`, hoặc một mẫu mới, có một module `ai` bật khóa hội thoại và chạy được với model giả.

## Ngoài phạm vi

- Giữ bộ nhớ đệm lời nhắc của nhà cung cấp, gửi yêu cầu định kỳ để giữ nó còn sống (cách hiểu 2, câu hỏi mở số 1).
- Nối tiếp phiên riêng của CLI agent (câu hỏi mở số 2).
- Mang tệp trong thư mục làm việc của job trước sang job sau. Tệp đi theo dữ liệu của job (ví dụ qua module gọi workflow khác, G11). AI nhớ nội dung tệp đã đọc vì kết quả công cụ nằm trong hội thoại.
- Chia sẻ hội thoại giữa hai module `ai`, giữa hai workflow, hoặc giữa module `ai` và trợ lý nổi.
- Trí nhớ dài hạn, tìm lại hội thoại đã hết hạn, giữ không thời hạn.
- Xem, sửa, xuất nội dung hội thoại đang giữ trên giao diện. Xóa riêng một khóa.
- Lời nhắc riêng cho lượt nối tiếp khác lời nhắc lượt đầu. Người dựng workflow tự viết `prompt` theo dữ liệu của job.
- Mã hóa hội thoại trên đĩa.
- Giới hạn tổng dung lượng mọi hội thoại của một workflow, hoặc giới hạn số lượt.
- Giữ lượt dở của job lỗi để chạy tiếp từ giữa.
- Đổi cách tính chi phí ước tính của G4.
- Module của plugin giữ hội thoại. Chỉ module `ai` dựng sẵn.

## Yêu cầu không chức năng

- N1. Mọi test đã khóa trước G12 vẫn qua mà không sửa.
- N2. Module `ai` có khóa hội thoại rỗng gửi model đúng những yêu cầu như trước G12, từng byte của phần tin.
- N3. Không mất và không hỏng hội thoại được giữ khi engine hoặc cả tiến trình bị dừng ở bất kỳ điểm nào: sau đó hội thoại hoặc là bản trước lượt đang chạy, hoặc là bản đã gồm trọn lượt đó, không bao giờ là bản dở.
- N4. Khóa API và bí mật của plugin không xuất hiện trong hội thoại trên đĩa, trong nhật ký và trong thông báo lỗi.
- N5. Không test nào gọi API thật. Dùng model giả của G4. Thời gian 8 giờ được kiểm bằng đồng hồ giả, không chờ thật.
- N6. Đọc và lưu một hội thoại 10 MB thêm không quá 1 giây vào thời gian chạy của module.
- N7. Lõi không có chữ nào riêng của Teams hay đơn hàng.

## Câu hỏi mở (bước 2), kèm đề xuất của AI

1. **"Giữ ấm" là giữ hội thoại hay giữ bộ nhớ đệm lời nhắc của nhà cung cấp?**
   - (a) Giữ hội thoại: job sau cùng khóa nối tiếp, AI nhớ lượt trước (spec này).
   - (b) Giữ bộ nhớ đệm lời nhắc: ứng dụng đánh dấu phần đầu lời nhắc để nhà cung cấp lưu đệm và giữ cho nó còn sống 8 giờ. AI không nhớ gì thêm, chỉ rẻ và nhanh hơn.
   - (c) Cả hai.
   - Đề xuất: (a). Lý do: bốn chỗ trong tài liệu đều ghi "hội thoại". Nhu cầu vòng sửa cần AI nhớ. Hôm nay mã không gửi trường bộ nhớ đệm nào, và giữ bộ nhớ đệm sống 8 giờ nghĩa là phải gửi yêu cầu trả tiền định kỳ cả khi không có việc. Nếu PO muốn (b) thì spec này phải viết lại gần hết.

2. **Module "AI làm đơn" của PO dùng model kiểu API hay kiểu `cli`?** Câu này đổi phạm vi nhiều nhất.
   - (a) G12 chỉ giữ hội thoại cho model kiểu `openai` và `anthropic`. Kiểu `cli` chạy như chưa bật (điều 30).
   - (b) Với `cli`, ứng dụng gửi lại chữ của các lượt cũ (lời nhắc và câu trả lời cuối) trong lời nhắc mới. CLI không nhớ tệp đã đọc và công cụ đã chạy, vì những thứ đó nằm trong phiên riêng của CLI mà ứng dụng không thấy.
   - (c) Với `cli`, ứng dụng nối tiếp phiên riêng của CLI: model khai thêm cách nối tiếp, ứng dụng nhớ mã phiên theo khóa trong thời gian giữ. CLI nhớ đủ. Phụ thuộc từng CLI.
   - Đề xuất: (a) nếu module của PO dùng API. Nếu nó dùng `cli` (ví dụ `claude -p`) thì chọn (c) và thêm một nhóm điều cho nó, vì (b) không đạt mục tiêu "nhớ tệp đã đọc". Lý do: hôm nay mã nối mọi tin thành một đoạn chữ cho CLI và không có mã phiên. Chưa kiểm CLI nào trả mã phiên, bước Plan phải đọc tài liệu chính thức.

3. **8 giờ tính từ đâu?**
   - (a) Từ lượt xong gần nhất, mỗi lượt mới tính lại (điều 9, 15).
   - (b) Từ lượt đầu tiên, không tính lại.
   - Đề xuất: (a). Lý do: vòng sửa có thể nhiều lượt trong một ngày làm việc. (b) làm lượt thứ ba mất trí nhớ dù vừa làm xong lượt hai.

4. **Thời gian giữ cố định 8 giờ hay chỉnh được?**
   - (a) Chỉnh được ở từng module, mặc định 8, từ 1 đến 72 giờ (điều 3).
   - (b) Cố định 8 giờ, không có ô nào.
   - Đề xuất: (a). Lý do: người check có thể trả lời sáng hôm sau, lúc đó 8 giờ đã hết. Một ô số không tốn bao nhiêu. Trần 72 do AI đặt, chưa có nguồn.

5. **Hội thoại giữ quá dài so với cửa sổ ngữ cảnh thì làm gì?**
   - (a) Tóm tắt phần cũ bằng chính model đó, như trợ lý nổi đang làm (điều 22).
   - (b) Bỏ nguyên các lượt cũ nhất cho tới khi vừa. Không tốn lần gọi nào.
   - (c) Bắt đầu mới, bỏ hết.
   - (d) Lỗi như hôm nay.
   - Đề xuất: (a). Lý do: lượt đầu thường chứa phần việc chính, bỏ nó thì AI mất thứ cần nhớ nhất. `docs/decisions.md` đã chốt cùng cách cho trợ lý nổi (80% cửa sổ). Tốn thêm một lần gọi, được ghi vào chi phí. Chưa kiểm phần nén của trợ lý dùng lại được tới đâu, đó là việc của bước Plan.

6. **Đổi model hoặc đổi danh sách công cụ giữa hai lượt thì nối tiếp hay bắt đầu mới?**
   - (a) Bắt đầu mới (điều 25, 26).
   - (b) Vẫn nối tiếp.
   - (c) Đổi model thì nối tiếp, đổi công cụ thì bắt đầu mới.
   - Đề xuất: (a). Lý do: hội thoại cũ chứa các lần xin công cụ theo định dạng và mã của nhà cung cấp cũ, và có thể nhắc tới công cụ module không còn được dùng. Nhà cung cấp có thể từ chối yêu cầu như vậy. Bắt đầu mới thì chắc chắn chạy được.

7. **Hai job cùng khóa tới cùng lúc: chờ nhau hay job sau bắt đầu mới?**
   - (a) Chờ nhau, chạy lần lượt (điều 12).
   - (b) Job sau không nối tiếp, chạy song song như chưa bật, không lưu.
   - Đề xuất: (a). Lý do: (b) cho kết quả khác nhau tùy thời điểm, khó kiểm. Job chờ có chiếm một chỗ chạy của module, chấp nhận được vì cùng khóa nghĩa là cùng một việc.

8. **Có cần nút "Xóa hội thoại đang giữ" (điều 35, 36) không?**
   - (a) Có, một nút cho cả module.
   - (b) Không. Muốn xóa thì đổi khóa hoặc chờ hết hạn.
   - Đề xuất: (a). Lý do: hội thoại có thể chứa dữ liệu người dùng không muốn để lại trên đĩa, và khi AI bị kẹt trong một ngữ cảnh sai thì cần cách bắt đầu lại ngay. Không ai yêu cầu nút này, PO bỏ được.

9. **Hội thoại trên đĩa có cần mã hóa không?**
   - (a) Không. Che khóa API và bí mật của plugin (điều 33), phần còn lại lưu như chữ thường trong thư mục workflow.
   - (b) Mã hóa bằng khóa của hệ điều hành.
   - Đề xuất: (a). Lý do: dữ liệu vào và ra của job đã nằm trong `workspaces/` dưới dạng chữ thường, hội thoại không lộ thêm loại dữ liệu mới. Lưu ý: bí mật ứng dụng không biết (ví dụ mật khẩu nằm trong một tệp AI đọc) không che được.

10. **Khóa hội thoại rỗng sau khi thay `{{in.*}}` (điều 4): chạy như chưa bật hay lỗi?**
    - (a) Chạy như chưa bật, ghi nhật ký.
    - (b) Module lỗi.
    - Đề xuất: (a). Lý do: việc vẫn làm được, chỉ là không nhớ. Lỗi sẽ làm dừng cả module vì một job thiếu trường.

11. **Tên thư mục giai đoạn là G12?**
    - Đề xuất: `docs/specs/G12-giu-am-hoi-thoai-ai/`. Lý do: theo số PO giao. G12 không phụ thuộc G11: hai job cùng khóa tới cùng module bằng cách nào cũng nối tiếp được.
