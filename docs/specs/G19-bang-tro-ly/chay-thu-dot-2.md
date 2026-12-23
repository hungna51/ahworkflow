# G19 đợt 2: chạy thử Claude Code

Đã chạy thử trên Claude Code 2.1.337 bằng script, cùng tham số và giao thức như app. Cột "Đang làm theo" là điều code giả định lúc viết.

| # | Điểm phải thử | Đang làm theo | Kết quả |
|---|---|---|---|
| 1 | Thẻ xin phép đến qua `can_use_tool` khi có `--permission-prompt-tool stdio` | Mã Agent SDK | đạt |
| 2 | Câu hỏi `AskUserQuestion` đến cùng đường đó, trả lời bằng `updatedInput.answers` | Tài liệu Agent SDK | đạt |
| 3 | `interrupt` dừng lượt, phiên vẫn nối tiếp được | Tài liệu | đạt: dừng thì trả về `result` có `is_error`, `subtype` là `error_during_execution`; phiên nối tiếp vẫn nhớ |
| 4 | `--resume` với model hoặc chế độ quyền khác | Tài liệu | đạt (auto sang default, sonnet sang haiku) |
| 5 | Hook `PreToolUse` trả `ask` vẫn hỏi ở chế độ Auto, cả khi đọc ngoài thư mục | Tài liệu quyền | đạt: ở chế độ Auto, `Read` ngoài thư mục và `rm` đều đến `can_use_tool` |
| 6 | Công cụ AHW qua máy chủ MCP kiểu `sdk` gọi được | Mã Agent SDK | đạt |
| 7 | Tin giữ ấm (`--fork-session`) đọc được đệm (token đọc đệm > 0), không thêm gì vào phiên | Suy từ tài liệu, không phải cách được ghi | đạt: 53.314 token đọc đệm, tệp phiên không thêm dòng nào |
| 8 | Mã `tool_use` của công cụ AHW đọc từ `params._meta["claudecode/toolUseId"]` của lời gọi MCP | Đoán theo mã Agent SDK; không có thì app tự đặt mã | đạt, đúng `_meta["claudecode/toolUseId"]` |
| 9 | Nối phiên cũ không còn thì lỗi chứa chữ "No conversation found" | Đoán; đúng thì tin sau mở phiên mới từ bản tóm tắt | đạt, đúng chuỗi "No conversation found with session ID" |
| 10 | `total_cost_usd` cộng dồn qua các lần `--resume` | Đoán là cộng dồn; chi phí một lượt = số mới trừ số cũ | đạt, thử qua giao diện app: tổng 0,1691 rồi 0,2110 rồi 0,2264. Tiến trình bị tắt ngang thì đếm lại từ đầu; app lấy tổng mới làm chi phí của lượt đó |
| 11 | Công cụ của plugin có tên chứa ký tự ngoài bộ MCP cho phép vẫn khai và gọi được | Gửi nguyên tên | đạt: model thấy ký tự khác thành dấu gạch dưới, `tools/call` vẫn gửi tên gốc. Hai tên trông giống nhau thì app thêm số |
| 12 | Bản cài qua npm (`claude.cmd`) chạy được, `--mcp-config` đưa bằng tệp | `claude.cmd` chỉ dùng khi không có `claude.exe` | chưa thử (máy chạy thử dùng `claude.exe`) |

Đã thử thêm qua giao diện app thật, với Claude thật, đều đạt:

- Thẻ câu hỏi có hình: 2 câu, trả lời xong và được tóm tắt.
- Thẻ xin phép khi đọc ngoài thư mục ở chế độ Auto, và từ chối thẻ đó.
- Biểu tượng lửa hiện "còn 60 phút".
- Liên kết Markdown hiện thành nút.

## Thử qua giao diện app (máy PO, Claude Code thật, sau hungna51/ahworkflow#570)

- Câu hỏi về bản vẽ PNG: Claude tự dùng `path` và `mark`, khoanh đúng chỗ, hiện đúng trên thẻ và khi phóng to.
- Ở Auto, lệnh ghi lên Teams bằng công cụ dòng lệnh ra thẻ xin phép; từ chối thì dừng.
- Giữ ấm qua 50 phút: biểu tượng về lại còn 58 phút, tệp phiên không đổi, chat không thêm dòng.
- Liên kết `https` mở trình duyệt, `file:///` mở trong khung Files.
- agy: thử bằng dòng lệnh với đúng lời dặn gọi công cụ, gọi được `list_workflows` và `ask_user` có hình. Chưa thử qua giao diện.
- Điểm 12 (`claude.cmd` của npm): chưa thử.
