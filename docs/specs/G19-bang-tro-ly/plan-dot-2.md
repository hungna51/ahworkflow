# G19 đợt 2: kế hoạch

Theo `spec.md` phần 3 và điều 59 đến 64.

## Chạy thử trước

Máy làm đợt này không có Claude Code đã đăng nhập, nên không chạy thử được. Bộ nối viết theo tài liệu chính thức và mã Agent SDK, test bằng tiến trình giả. Bảng các điểm phải thử thật nằm trong `chay-thu-dot-2.md`.

## Cách làm

- Claude Code là một bộ máy bên trong `Agent` (`Agent::with_claude`). Bản nháp, thẻ xin phép, nhật ký, giới hạn 3 cuộc chạy và hàng chờ giữ nguyên, `ChatPool` không đổi.
- Mỗi lượt mở một tiến trình `claude -p` dạng `stream-json`, nối phiên cũ bằng `--resume`. Đổi model, mức suy nghĩ hay chế độ quyền có hiệu lực từ lượt sau.
- Công cụ AHW đưa vào bằng máy chủ MCP kiểu `sdk` qua chính kênh điều khiển, không mở cổng. Mọi lời gọi đi qua `Agent::run_tool`, nên mức quyền, bản nháp và thẻ hỏi áp dụng cả ở Auto. Chế độ Lập kế hoạch chỉ cho công cụ đọc.
- Hook `PreToolUse` cho mọi công cụ. `claude::guard::check` quyết: ngoài thư mục thì hỏi; sửa thẳng `workflow.json` thì từ chối; lệnh xóa, gửi, đẩy mã thì hỏi; công cụ MCP khác có tên gửi hoặc xóa thì hỏi. Cũng tại hook, app đọc tệp trước khi sửa để dựng diff.
- Câu hỏi của Claude Code (`AskUserQuestion`) thành thẻ câu hỏi của đợt 1.
- Đổi bộ máy: tóm tắt dựng ngay từ nhật ký (không gọi model), ghi thành dòng `Summary` và `Engine`. Bộ máy mới bắt đầu từ bản tóm tắt.
- Nóng, nguội: lấy thời hạn đệm từ số liệu lượt cuối. Giữ ấm là một lượt `--resume --fork-session --no-session-persistence`, không để lại gì trong chat. Lịch gửi là `ai::keepwarm::schedule`, đặt cạnh bộ giữ ấm G12; mức chung của app đổi từ 3 lên 5.
- App không đọc, không giữ thông tin đăng nhập Claude.

## Giới hạn đã biết

- Đường dẫn nằm trong lệnh Bash/PowerShell chỉ bắt được dạng tuyệt đối hoặc có `..`. Đây không phải hàng rào thật.
- Model của AHW không có icon lửa, băng.

## Việc

1. Lõi `ahw-core/src/claude/`, test `crates/ahw-core/tests/g19_claude.rs` (G19-21 đến G19-37).
2. Giao diện trong `ahw-app`: ô chọn model hai nhóm, chế độ quyền, mức suy nghĩ, danh sách thư mục, diff, lệnh `/` và skill đã cài, chi phí và hạn mức, hộp đổi bộ máy, hướng dẫn cài, lửa, băng và giữ ấm.

| Test | Nội dung |
|---|---|
| G19-41 | Ô chọn model có nhóm "Claude Code" và "Model AHW" |
| G19-42 | Nút chế độ quyền: 4 lựa chọn, mặc định Auto, nhớ lựa chọn cuối |
| G19-43 | Danh sách thư mục ở đầu bảng: thêm, bỏ; thư mục workflow đang mở tự có |
| G19-44 | Diff hiện dưới lần sửa tệp, mở ra thấy dòng thêm và bớt |
| G19-45 | Đổi bộ máy trong chat có nội dung thì hiện hộp nhắc; không đồng ý thì giữ như cũ |
| G19-46 | Máy không có Claude Code: hiện hướng dẫn cài, nhóm Model AHW vẫn chọn được |
| G19-47 | Lửa kèm "còn N phút", băng kèm "Đã nguội", ở đầu bảng và lịch sử; chat nguội có dòng nhắc |
| G19-48 | Bật "Giữ ấm chat này" (mặc định tắt); tối đa 5 chat, 8 giờ, chỉnh được trong Cài đặt |
| G19-49 | Lịch sử có nhãn bộ máy |
