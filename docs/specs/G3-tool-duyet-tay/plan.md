# G3: Kế hoạch (bước 3, bản nháp chờ Tech lead duyệt)

Cách làm cho `spec.md`. Chỉ đổi `ahw-core` (engine, plugin, lệnh, `ahw`) và `ahw-app` (Inspector, chuông). Không thêm crate. Đọc từ `engine.rs`, `plugin.rs`, `events.rs`, `registry.rs` ngày 2026-12-12.

## 1. Chạy Tool

1. **Ánh xạ tham số** (`plugin.rs`, hàm mới `expand_args`): thay `{{in.data}}`, `{{in.data.<đường-dẫn>}}`, `{{in.files}}`, `{{in.files.<n>}}` trong từng phần tử `command` và trong bảng `env` của cấu hình, sau khi đã tách thành mảng. Mỗi phần tử vẫn là một đối số do `Command::args` truyền thẳng, không qua shell. `in.data` lấy từ giá trị cổng json/text, `in.files` là đường dẫn tuyệt đối các file cổng file. Biến không tồn tại là lỗi khối, nêu tên biến. Plugin không có `{{` thì không đổi gì. `plugin.toml` thêm trường `env` (tùy chọn); plugin cũ đọc được như cũ.
2. **Kết quả lần chạy** (`run_process` trả thêm `RunReport { exit_code, duration_ms, stdout, stderr, outcome }`, outcome là `ok | exit | timeout | cancelled`): runner của registry vẫn trả `Result<outputs, String>`; báo cáo đi kèm qua kênh phụ (`RunInput` thêm `report: &dyn Fn(RunReport)`), nên khối có sẵn không phải đổi.
3. **Nhật ký:** `EventKind` thêm `ToolRun { command, exit_code, duration_ms, outcome, truncated }`. Toàn văn stdout/stderr ghi `workspaces/<khối>/<job>/run.log` (ghi nguyên tử, mỗi lần thử một đoạn); trong `events.jsonl` chỉ giữ phần đầu và phần cuối tổng 1 MB mỗi luồng (Q6). Thay giá trị cài đặt kiểu khóa bí mật bằng `***` trước khi ghi (G3 chỉ làm với giá trị khai báo ở `env`; khóa trong cài đặt plugin là G5).
4. **Hết giờ, mã thoát:** giữ logic `wait` hiện có; thêm `outcome` rõ vào báo cáo. Mã thoát khác 0 vẫn vào `execute_with_retry` (không đổi).
5. **Hủy** (`engine.rs`, `Engine::cancel(job)`): (a) job đang chạy: đặt cờ giết riêng cho job đó (hiện `kill_under` giết theo thư mục workflow; thêm khóa theo `(workspace)` để giết đúng một tiến trình), tiến trình dừng với `outcome=cancelled`; (b) job đang chờ trong hàng đợi: bỏ file khỏi hàng đợi. Job bị hủy ghi `EventKind::Cancelled`, không đặt `PausedError`, không giao cho khối sau; job con của job cha bị hủy cũng bị hủy (Q5). Workspace và nhật ký giữ nguyên.
6. **Tiến trình con mồ côi:** thêm đoạn `shortcut:` cũ thành việc thật cho hủy: trên Windows tạo tiến trình trong Job Object (`windows` crate hoặc `win32job`) để giết cả cây. Rủi ro nêu ở mục 5.

## 2. Duyệt tay

7. **Khối `approval`** đăng ký qua `registry::register` như mọi khối (cổng vào `in` kiểu `json`, hai cổng ra `approved` và `rejected` cùng kiểu cổng vào; cấu hình: `prompt` chữ hướng dẫn người duyệt). `Group` của giao diện thêm nhóm "Duyệt tay" màu `#ec4899`.
8. **Đỗ job thay vì chạy** (`engine.rs`, `run_job`): khi `b.kind == "approval"`, engine không gọi `execute`; nó ghi `state/waiting/<khối>/<job>.json` (thời điểm, `prompt`), phát `AwaitingApproval`, **để job ở `inflight/`** (đã lấy khỏi hàng đợi, nên job khác vẫn qua khối, khối **không** vào trạng thái tạm dừng). Dùng `inflight` để không thêm kho dữ liệu thứ ba.
9. **Khôi phục:** `recover()` hiện trả mọi job inflight chưa có `done.json` về hàng đợi. Sửa: job có `state/waiting/<khối>/<job>.json` thì **bỏ qua** (vẫn chờ). Không chạy lại khối.
10. **Quyết định** (`Engine::decide(block, job, Decision, by, reason)`): kiểm tra job có trong `waiting`; chuyển `in/` sang `out/approved` hoặc `out/rejected` (chép dữ liệu, lý do ghi vào `out/rejected` cạnh dữ liệu dưới `reason.json`); gọi lại `finish` (ghi `done.json`, `Finished`, `deliver`, `complete`) rồi xóa file `waiting`. Ghi `Approved { by }` hoặc `Rejected { by, reason }` trước `finish`. Lần quyết định thứ hai vì không còn file `waiting` nên trả lỗi `AlreadyDecided`. Quyết định thực hiện dưới `delivery` lock như `deliver`.
11. **Lớp lệnh chung** (`command.rs`, G2): `approve`, `reject`, `cancel`, `list_pending`, kèm nhật ký thao tác với `by: Actor { User | Assistant }`. Giao diện và `ahw` gọi cùng hàm. Hủy và quyết định chạy được cả khi engine không chạy (chỉ cần khóa ghi trạng thái); nếu engine đang chạy ở tiến trình khác thì ghi file và engine ở đó thấy ở lần nhìn kế (như `trigger`).
12. **Dòng lệnh** (`bin/ahw.rs`): `approve`, `reject [--reason]`, `pending`, `cancel`.

## 3. Giao diện (`ahw-app`)

13. **Inspector khối Duyệt tay** (`inspector.rs`): thêm vùng "Chờ duyệt" liệt kê job (200 mới nhất), xem dữ liệu và danh sách file chỉ đọc (Q8), nút Duyệt, Từ chối (ô lý do), Mở thư mục. Cổng ra hiện đúng tên "Đã duyệt" và "Từ chối".
14. **Trạng thái khối:** chip "Chờ duyệt (n)" màu `#ec4899`, không tô đỏ, không tính vào "lỗi". Chuông (`bell.rs`) thêm dòng "chờ duyệt" cho mỗi job tới khối.
15. **Chạy Tool:** ô lệnh có gợi ý biến `{{in.*}}`, `timeout_s`, `retry`, danh sách `env`; Inspector hiện `ToolRun` (mã thoát, thời lượng, stdout/stderr, nút mở `run.log`); nút **Hủy** (có hỏi xác nhận) trên job đang chạy và job đang chờ.
16. Chuỗi giao diện gom ở `strings.rs`. Màu từ biến CSS; chạy `node tools/app-css/build.mjs`.

## 4. Ví dụ và tài liệu

17. `examples/6-approval/`: `tool` (đặt dữ liệu) rồi `approval`, hai nhánh `write_files`; `input.json`, `expected/`. `examples/7-tool-args/`: `{{in.data}}` có ký tự đặc biệt. Cập nhật `examples/README.md`, `GLOSSARY.md` nếu có (Q10).

## 5. Rủi ro

- **Cao:** hủy giết cả cây tiến trình trên Windows (Job Object); nếu không làm được gọn thì hạ tiêu chí 4 xuống "giết tiến trình chính, ghi giới hạn đã biết" và hỏi lại PO.
- **Vừa:** sửa `recover()` và `run_job` là chỗ nhạy của G1 (test T8, T9, T6); mọi test khóa G1/G2 phải xanh. Dùng `inflight` cho job chờ có thể làm công cụ `ahw job` hiển thị sai nếu không phân biệt; thêm trạng thái `waiting` cho `job_view`.
- **Vừa:** thêm `report` vào `RunInput` đổi chữ ký struct dùng ở mọi runner; làm trường tùy chọn để test cũ biên dịch được, và ghi vào danh sách test bị ảnh hưởng (xin PO phép nếu phải sửa test khóa).
- **Thấp:** `{{in.*}}` sai chỗ hoặc thiếu biến thành lỗi khối rõ ràng, không chạy lệnh.
