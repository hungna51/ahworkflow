# G6a: Đổi chữ "khối" thành "module" (bước 1)

Trạng thái: **đã làm phần A (2026-12-15), phần còn lại hoãn.** PO thu hẹp trong chat ngày 15/12/2026: "chỉ đổi phần hiển thị thôi".

## Phạm vi đã thu hẹp (2026-12-15)

- **Đã làm:** mục A (chuỗi giao diện trong `strings.rs`, điều 1 đến 3), test nhóm A1 đến A12 và test mới G6a-01 trong `tests.md`.
- **Hoãn, chưa làm:** mục B (chữ sinh trong `ahw-core`: câu báo lỗi, dòng lệnh `ahw`, lời nhắc và mô tả công cụ của Trợ lý), mục C (`GLOSSARY.md`, README, `plugins-mau`, mẫu HTML, chú thích code), test A13 và A14.
- **Hệ quả:** vài câu do lõi sinh ra vẫn hiện chữ "khối" trên màn hình (ví dụ lỗi khi xóa module còn job, tin báo xung đột của Trợ lý), và Trợ lý vẫn có thể trả lời bằng chữ "khối". N1, N2, N6 chưa đạt.
- Làm trên nhánh chỉnh theo ngày `chinh-2026-12-15`, không mở nhánh riêng như `plan.md` ghi.
Nguồn: PO yêu cầu trong chat ngày 15/12/2026 ("đổi khối thành module cho chuyên nghiệp"), chốt phạm vi "mọi chữ trên giao diện + GLOSSARY; tên trong code và file dữ liệu giữ nguyên".
Việc đi kèm, spec riêng: G6b, khung Files toàn app đa tab.

## Mục tiêu

Người dùng không còn thấy chữ "khối" ở bất kỳ đâu trong AHWorkflow. Thứ đặt trên canvas, nối với nhau bằng dây, được gọi là **module**.

Đây là đổi tên gọi. Không đổi hành vi, không đổi bố cục, không đổi dữ liệu đã lưu.

## Hiện trạng (đọc từ code, `staging` 2179747)

| Nơi | Số lần xuất hiện "khối" | Ghi chú |
|-----|------------------------|---------|
| `crates/ahw-app/src/strings.rs` | 45, trên 44 dòng | Toàn bộ chữ giao diện nằm ở đây |
| `crates/ahw-core/src` (11 file) | 55 | Câu báo lỗi, dòng lệnh `ahw`, lời nhắc và mô tả công cụ gửi cho model của Trợ lý |
| Test trong `crates/ahw-app/src` | 36 | Test khóa, so chữ |
| `crates/ahw-core/tests` (7 file) | 10 | Test khóa, so chữ |
| Chú thích code trong `ahw-app` | 7 | Không ai ngoài lập trình viên thấy |
| `README.md`, `examples/README.md`, `plugins-mau/` | 10 | Tài liệu cho người dùng và người viết plugin |
| `docs/prototype/ohta_teams_rust_preview.html` | 58 | Mẫu giao diện |
| `docs/specs`, `docs/decisions.md`, `docs/board-map.md`, `docs/super-board` | hơn 1200 | Hồ sơ các giai đoạn đã xong |

Chữ "module" hiện chưa xuất hiện trong `strings.rs`. `GLOSSARY.md` chưa có trong repo.

## Phạm vi

### A. Chữ trên giao diện

1. Mọi chuỗi trong `strings.rs` có "khối" đổi thành "module", giữ nguyên phần còn lại của câu. Ví dụ:
   - "Hoạt động khối" thành "Hoạt động module"
   - "+ Thêm khối" thành "+ Thêm module"
   - "{blocks} khối · {wires} dây nối" thành "{blocks} module · {wires} dây nối"
   - "Bật hoặc tắt khối" thành "Bật hoặc tắt module"
   - "Chọn một khối trên canvas để xem chi tiết" thành "Chọn một module trên canvas để xem chi tiết"
2. Viết hoa theo vị trí: đầu câu, đầu nhãn hoặc tiêu đề cột thì "Module"; giữa câu thì "module". Không viết "mô-đun", không viết "MODULE".
3. Tên truy cập (`aria-label`, `title`) đổi theo cùng quy tắc, vì trình đọc màn hình đọc chúng lên.

### B. Chữ từ lõi tới người dùng

4. Câu báo lỗi và thông báo sinh ra trong `ahw-core` mà giao diện hoặc dòng lệnh `ahw` hiện ra cho người dùng đổi theo cùng quy tắc (`command.rs`, `registry.rs`, `engine.rs`, `ai/models.rs`, `ai/tool.rs`, `assistant/merge.rs`, `assistant/hub.rs`, `assistant/compact.rs`, `assistant/agent.rs`).
5. Lời nhắc hệ thống và mô tả công cụ gửi cho model của Trợ lý (`assistant/prompt.rs`, `assistant/tools.rs`) cũng đổi, để Trợ lý trả lời người dùng bằng đúng chữ "module". Lời nhắc ghi thêm một câu: tên công cụ vẫn có chữ `block`, và `block` nghĩa là module.

### C. Tài liệu

6. Tạo `GLOSSARY.md` ở gốc repo với mục **Module**: định nghĩa, ghi rõ trong code là `Block`, trong `workflow.json` là `blocks`, và trước ngày 15/12/2026 giao diện gọi là "khối".
7. `README.md`, `examples/README.md`, `plugins-mau/README.md` và mô tả trong `plugins-mau/don-mau/plugin.toml` đổi theo.
8. Chữ hiển thị trong mẫu `docs/prototype/ohta_teams_rust_preview.html` đổi theo, để mẫu và app nói cùng một chữ. Chỉ đổi chữ, không đổi mã hay kiểu dáng; `app.css` sinh ra không đổi.
9. Chú thích tiếng Việt trong code có chữ "khối" đổi theo.

### D. Giữ nguyên

10. Tên trong code: `Block`, `block_id`, `add_block`, mọi `data-role`, mọi khóa chuỗi (`canvas.add`, `inspector.activity`), chỗ giữ chỗ `{blocks}` và `{block}`.
11. Dữ liệu: khóa `blocks` trong `workflow.json`, tên công cụ của Trợ lý, lệnh và cờ của `ahw`. Không có bước chuyển đổi dữ liệu. Workflow cũ mở ra như trước.
12. Dữ liệu đã ghi: `actions.jsonl`, `events.jsonl` và các tin chat cũ giữ chữ "khối" như lúc ghi.
13. Hồ sơ các giai đoạn đã xong (`docs/specs/G1` đến `G5`, `docs/spec/AHWorkflow_Spec.md`, `docs/decisions.md`, `docs/board-map.md`, `docs/super-board`, `docs/anti-slop`) không sửa. `GLOSSARY.md` là nơi nối hai tên gọi.
14. Chữ do plugin của bên khác tự viết trong `plugin.toml` của họ.

### E. Test

15. Test đã khóa đang so chữ "khối" (36 chỗ trong `crates/ahw-app/src`, 10 chỗ trong `crates/ahw-core/tests`) được sửa đúng một việc: thay chữ mong đợi từ "khối" sang "module". Không đổi điều kiện kiểm, không bỏ test. Danh sách từng test nộp ở bước 7 để PO duyệt rồi khóa lại.
16. Thêm một test mới: không chuỗi nào trong `strings.rs` còn chứa "khối".

## Tiêu chí nghiệm thu

- N1. Tìm "khối" (không phân biệt hoa thường) trong `crates/`, `README.md`, `examples/`, `plugins-mau/`, `docs/prototype/` cho 0 kết quả.
- N2. `GLOSSARY.md` có mục Module đúng điều 6.
- N3. `cargo test --workspace` xanh; `cargo fmt --all --check` và `cargo clippy --workspace --all-targets -- -D warnings` sạch; `node tools/app-css/build.mjs --check` báo `app.css is up to date`.
- N4. Mở một `workflow.json` lưu từ bản trước: mở được, số module và dây nối như cũ, lưu lại không đổi cấu trúc file.
- N5. Chụp app thật ở theme tối, theme sáng và cửa sổ 375 px. Chữ "module" dài hơn "khối" nên phải kiểm các chỗ chật không bị cắt hay xuống dòng xấu: dòng đếm "7 module · 0 dây nối", nút "+ Thêm module", tiêu đề "Hoạt động module", cột "Module" của bảng chi phí, nhãn "Bật hoặc tắt module".
- N6. Hỏi Trợ lý "luồng này có gì": câu trả lời dùng chữ "module", các công cụ vẫn gọi được.

## Ngoài phạm vi

Đổi tên trong code hay trong `workflow.json`. Đổi tên "Workflow", "dây nối", "job", "Phòng AI", "Tool". Khung Files (G6b). Sửa hồ sơ các giai đoạn cũ.

## Câu hỏi cho PO (bước 2, đã chốt: lấy đề xuất ở cả 6 câu)

Mỗi câu đã có đề xuất; trả lời "đồng ý" là lấy đề xuất.

- **Q1. Cách viết.** Dùng "module" (chữ Latin, viết thường giữa câu), không dùng "mô-đun". Đề xuất: đồng ý.
- **Q2. "Model" và "module" nhìn gần giống nhau.** Màn Model và Chi phí sẽ có câu như "Model của các module AI", "Gán tất cả module AI", "Chưa module nào dùng model này". Đề xuất: chấp nhận, vì hai chữ chỉ hai thứ khác nhau và luôn đứng cạnh danh từ làm rõ nghĩa. Nếu PO thấy dễ nhầm thì phương án khác là đổi các câu đó thành "Model của các Phòng AI".
- **Q3. Chữ gửi cho model của Trợ lý** (điều 5) cũng đổi. Có thể làm câu trả lời của Trợ lý khác đi đôi chút. Đề xuất: đổi.
- **Q4. Mẫu HTML** (điều 8) cũng đổi chữ. Đề xuất: đổi.
- **Q5. Hồ sơ cũ** (điều 13) giữ chữ "khối". Đề xuất: giữ, không sửa hơn 1200 chỗ trong tài liệu đã đóng.
- **Q6. Chữ trong ngoặc kiểu "Phòng AI (khối `ai`)"** thành "Phòng AI (module `ai`)". Đề xuất: đồng ý.
