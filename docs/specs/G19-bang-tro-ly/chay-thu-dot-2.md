# G19 đợt 2: chạy thử Claude Code

**Chưa chạy thử**: máy viết code không có Claude Code đã đăng nhập. Phải thử trên máy có Claude Code 2.1.337 trở lên. Cột "Đang làm theo" là điều code đang giả định.

| # | Điểm phải thử | Đang làm theo | Kết quả |
|---|---|---|---|
| 1 | Thẻ xin phép đến qua `can_use_tool` khi có `--permission-prompt-tool stdio` | Mã Agent SDK | chưa thử |
| 2 | Câu hỏi `AskUserQuestion` đến cùng đường đó, trả lời bằng `updatedInput.answers` | Tài liệu Agent SDK | chưa thử |
| 3 | `interrupt` dừng lượt, phiên vẫn nối tiếp được | Tài liệu | chưa thử |
| 4 | `--resume` với model hoặc chế độ quyền khác | Tài liệu | chưa thử |
| 5 | Hook `PreToolUse` trả `ask` vẫn hỏi ở chế độ Auto, cả khi đọc ngoài thư mục | Tài liệu quyền | chưa thử |
| 6 | Công cụ AHW qua máy chủ MCP kiểu `sdk` gọi được | Mã Agent SDK | chưa thử |
| 7 | Tin giữ ấm (`--fork-session`) đọc được đệm (token đọc đệm > 0), không thêm gì vào phiên | Suy từ tài liệu, không phải cách được ghi | chưa thử |
| 8 | Mã `tool_use` của công cụ AHW đọc từ `params._meta["claudecode/toolUseId"]` của lời gọi MCP | Đoán theo mã Agent SDK; không có thì app tự đặt mã | chưa thử |
| 9 | Nối phiên cũ không còn thì lỗi chứa chữ "No conversation found" | Đoán; đúng thì tin sau mở phiên mới từ bản tóm tắt | chưa thử |
| 10 | `total_cost_usd` cộng dồn qua các lần `--resume` | Đoán là cộng dồn; chi phí một lượt = số mới trừ số cũ | chưa thử |
| 11 | Công cụ của plugin có tên chứa ký tự ngoài bộ MCP cho phép vẫn khai và gọi được | Gửi nguyên tên | chưa thử |
| 12 | Bản cài qua npm (`claude.cmd`) chạy được, `--mcp-config` đưa bằng tệp | `claude.cmd` chỉ dùng khi không có `claude.exe` | chưa thử |
