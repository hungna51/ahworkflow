# G25: Kế hoạch, checklist, việc

Ngày 26/12/2026. Spec: [spec.md](spec.md), PO đã duyệt.

## Cách làm

**Đợt 1**
- Plugin Teams: `hanh_dong.rs` nhận gói `{job, inputs}` của AHW và trả `{outputs: …}`, giữ dạng trần cho skill (như kho PR #37).
- `ahw-core/src/plugin.rs`: chương trình thoát lỗi mà in `{"error"}` ở stdout thì đưa câu đó vào lỗi.
- `claude/guard/sends.rs` (mới): bốn loại gửi, đọc dòng `gui-khong-hoi`, nhận biết lệnh thuộc loại nào.
- `claude/guard/danger.rs`: bỏ các lý do không còn trong mục 5 của spec; lệnh gửi được skill cho phép thì qua.
- `assistant/auto.rs` (mới): mức hỏi của công cụ AHW ở chế độ Auto. Chế độ khác giữ `Tools::level`.
- `plugin.toml` có thêm hai khóa cho công cụ: `send` (loại gửi) và `ask_on` (chỉ hỏi khi `hanh_dong` thuộc danh sách).
- Công cụ `file_trash` bỏ tệp vào Thùng rác.
- Skill đang mở: đọc từ nhật ký của chat (lượt gọi `Skill`, tin bắt đầu bằng `/tên-skill`).

**Đợt 2**: tin chen gửi thẳng vào Claude Code đang chạy; tệp quy tắc `CLAUDE.md` ở thư mục dữ liệu.

**Đợt 3**: giữ Claude Code mở giữa các lượt, việc nền, lịch hẹn.

## Checklist soát spec

- Mục 2 và 3 có đủ loại lệnh và công cụ: đã đối chiếu với các bảng mức quyền trong mã.
- Mục 4 của G22 (việc chỉ người dùng làm) giữ nguyên: xác nhận bằng chứng trong kho, công tắc tự gửi, chế độ quyền.
- Cài đặt của plugin có tên chứa khóa, Gemini hoặc báo Teams thì vẫn hỏi, theo lời PO dặn riêng về Gemini.
- Đổi địa chỉ của model thì vẫn hỏi: khóa sẽ được gửi tới địa chỉ mới.
