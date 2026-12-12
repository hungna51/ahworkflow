# G3: khối Chạy Tool đầy đủ và Duyệt tay

Trạng thái: **bước 2 xong** (PO chốt Q1 đến Q10 theo đề xuất, 2026-12-12). Bước 3 đến 7 là bản nháp chờ duyệt: `plan.md`, `checklist.md`, `tasks.md`, `tests.md`.
Nguồn: `docs/decisions.md` (mục Quy trình, Plugin, Vai trò của AI), `docs/spec/AHWorkflow_Spec.md` mục 2.2, `docs/prototype/ohta_teams_rust_preview.html`, `docs/specs/G1-engine/`, `docs/specs/G2-canvas/`. Tài liệu này nói G3 **làm gì**, không nói làm thế nào.

## Mục tiêu

Sau G3, một workflow có thể (a) gọi một công cụ ngoài với tham số lấy từ dữ liệu của job, thấy rõ mã thoát, hết giờ, kết quả và nhật ký của lần chạy, hủy được lần chạy đang dở; (b) dừng ở khối **Duyệt tay** chờ người xem và bấm **Duyệt** hoặc **Từ chối**, rồi đi tiếp theo nhánh tương ứng; làm được trong giao diện G2 và bằng dòng lệnh.

## Hiện trạng (đọc từ code, 2026-12-12)

**G1 đã có cho khối Chạy Tool** (`crates/ahw-core/src/plugin.rs`):
- `run_process`: chạy `command` (chuỗi hoặc mảng) trong `workspaces/<khối>/<job>/`, gửi `{ "job", "inputs" }` qua stdin, đọc `{ "outputs" }` từ stdout.
- Mã thoát khác 0, stdout không phải JSON đúng dạng, hoặc quá `timeout_s` (mặc định 600) đều là lỗi của khối; lỗi kèm stderr.
- `kill_under(dir)` giết mọi tiến trình đang chạy dưới một workflow (G2 dùng khi dừng gọn).
- `plugin.toml` chỉ khai báo `[[block]]` với `kind`, `command`, `inputs`, `outputs`, `timeout_s`. Mọi khối plugin đăng ký chung bộ đăng ký với khối có sẵn.
- Lỗi thì thử lại theo `retry` (nghỉ 1s, 2s, 4s... tối đa 60s), hết lượt thì khối "Lỗi, tạm dừng" (`engine.rs`, `BlockPaused`).
- Sự kiện job: `Queued`, `Started`, `Finished`, `BlockPaused`, `WorkflowChanged` ghi vào `runs/<job>/events.jsonl`.

**G2 đã có:** khối tiến trình nằm trong bảng khối nhóm Chạy Tool; Inspector sinh form từ mô tả cấu hình; xem lý do dừng, nhật ký sự kiện, nút Mở thư mục, Chạy tiếp từ đây; dừng gọn giết tiến trình con sau 5 giây; **không có lệnh hủy job** (G2 ghi là giới hạn đã biết: khối giữ job kẹt không xóa được).

**G1/G2 chưa có (G3 phải làm):**
1. Ánh xạ tham số `{{in.data}}`, `{{in.files}}` vào dòng lệnh. Hiện chỉ có JSON qua stdin, `command` là chuỗi cố định.
2. Phân biệt các loại kết thúc (thành công, mã thoát khác 0, hết giờ, bị hủy) trong sự kiện; hiện chỉ có `BlockPaused { error }`.
3. Ghi stdout/stderr của lần chạy vào nhật ký; hiện stderr chỉ xuất hiện khi lỗi, stdout bị bỏ.
4. Hủy một job đang chạy hoặc đang chờ.
5. Trạng thái **chờ người** của khối, khối Duyệt tay, hai cổng ra, màn hình duyệt.
6. Khối Cron (nếu PO xếp vào G3, xem Q1).

## Mẫu có gì (`docs/prototype/ohta_teams_rust_preview.html`)

- **Chạy Tool** (`ROOM_TYPES.tool`, nhãn `PHÒNG TOOL`, màu `#f59e0b`): "Chạy thẳng 1 công cụ cố định (CLI, Python, HTTP, CAD) với biến `{{in.field}}`"; có ô lệnh mẫu `python plugins/doc_excel.py --input "{{in.files}}"`; có `retry`; cổng vào "Tham số {{in.data}}", cổng ra "Kết quả Tool". Mô phỏng ghi `[MAP] input.files = {{in.files}} · input.data = {{in.data}}`.
- **Duyệt tay** (`ROOM_TYPES.human`, nhãn `DUYỆT TAY`, màu `#ec4899`): "Tạm dừng luồng theo Run ID để kỹ sư kiểm tra, sửa dữ liệu và bấm Tiếp tục"; cổng vào "Bản xem trước", hai cổng ra **"Đã duyệt"** và **"Yêu cầu sửa"** (mẫu workflow dùng "Duyệt xuất CAP" và "Yêu cầu sửa"); mô phỏng ghi "Chờ xác nhận thủ công (Duyệt / Từ chối)"; mẫu gắn công cụ `teams_cli`.
- **Cron:** chỉ là chữ trong mô tả khối Đầu vào ("thủ công, lịch Cron, theo dõi thư mục, webhook"; preset "Trigger · Cron / Watch"). Mẫu **không có** cấu hình lịch nào; spec gốc mục 2.2 xếp Cron vào "Đầu vào / Trigger".
- Mẫu không vẽ màn hình duyệt riêng, không có nút Duyệt/Từ chối thật.

## Phạm vi (đề xuất, phần tô đậm là chỗ chờ PO ở mục Câu hỏi)

### A. Chạy Tool đầy đủ
1. **Ánh xạ tham số.** Mỗi phần tử của `command` (và biến môi trường, xem Q3) có thể chứa `{{in.data}}` hoặc `{{in.data.<đường-dẫn>}}`, `{{in.files}}`, `{{in.files.<n>}}`. Giá trị thay vào là **một đối số** (không qua shell), nên khoảng trắng và dấu ngoặc trong dữ liệu không tách đối số hay chạy lệnh thêm.
2. Giữ nguyên giao thức stdin/stdout JSON của G1; ánh xạ là lớp thêm, plugin cũ không đổi hành vi.
3. **Mã thoát.** 0 là thành công; khác 0 là lỗi, đi vào luồng retry rồi tạm dừng khối của G1. **Q4**: có mã thoát nào coi là "thành công có điều kiện" hay không.
4. **Hết giờ.** `timeout_s` cấu hình được từng khối (đã có); hết giờ giết tiến trình, tính là lỗi, sự kiện ghi rõ "hết giờ".
5. **Hủy.** Hủy một job đang chạy ở khối Chạy Tool (giết tiến trình, job không tính là lỗi) và hủy job đang chờ ở một khối. **Q5**: job bị hủy đi đâu.
6. **Nhật ký.** Mỗi lần chạy ghi vào nhật ký job: lệnh đã dựng (đã ẩn giá trị khóa bí mật), mã thoát, thời lượng, stdout và stderr (cắt theo giới hạn **Q6**). Inspector hiện theo thời gian thực.
7. Giao diện: Inspector có ô lệnh với gợi ý biến `{{in.*}}`, `timeout_s`, `retry`; nút **Hủy** trên job đang chạy.

### B. Duyệt tay
8. Khối mới `approval` (nhóm riêng "Duyệt tay", màu `#ec4899`) đăng ký chung bộ đăng ký như mọi khối. Một cổng vào, hai cổng ra **`approved`** và **`rejected`** (**Q7**: tên và ý nghĩa cổng thứ hai).
9. Job tới khối thì khối giữ job ở trạng thái **Chờ duyệt** (khác "Lỗi, tạm dừng" và "Bạn đã tắt"; không tính là lỗi, không tô đỏ). Các job khác vẫn qua khối được, mỗi job chờ riêng.
10. Người bấm **Duyệt**: dữ liệu đi ra cổng `approved`. Bấm **Từ chối** (kèm lý do chữ, tùy chọn): dữ liệu đi ra cổng `rejected`, lý do đi theo.
11. **Chờ duyệt không mất khi tắt ứng dụng**: trạng thái nằm trên đĩa; mở lại vẫn chờ, không chạy lại khối từ đầu.
12. **Màn hình duyệt** trong Inspector của khối: danh sách job đang chờ (200 mới nhất như G2), xem dữ liệu và danh sách file của job (**Q8**: có được sửa dữ liệu hay không), nút Duyệt, Từ chối, Mở thư mục.
13. Chuông thông báo G2 thêm dòng "chờ duyệt" cho mỗi job tới khối; số chưa đọc tính cả loại này.
14. Dòng lệnh `ahw approve <workflow> <khối> <job>` và `ahw reject <workflow> <khối> <job> [--reason ...]`, `ahw pending <workflow>` liệt kê job đang chờ. Mọi thao tác duyệt đi qua **lớp lệnh chung** của G2, giao diện và dòng lệnh gọi cùng lớp đó.
15. Sự kiện mới trong `events.jsonl`: `AwaitingApproval`, `Approved { by }`, `Rejected { by, reason }`. **Q9**: có hạn chờ hay không.
16. Không có ai duyệt thay: Trợ lý nổi (G5) khi làm sẽ ở mức "hỏi người dùng trước" cho thao tác duyệt; G3 chỉ cần lớp lệnh phân biệt được "người" với "trợ lý" trong nhật ký (trường `by`).

### C. Cron (chờ Q1)
Nếu PO xếp Cron vào G3: khối Đầu vào kiểu `cron` tạo một job mỗi lần đến hạn (biểu thức cron 5 trường, giờ máy), chỉ chạy khi engine đang chạy, không bù lần bỏ lỡ lúc ứng dụng tắt (**Q2**).

## Ngoài phạm vi G3

Phòng AI, model, chi phí (G4). Duyệt qua Teams/email/di động; Trợ lý nổi (G5). Nhiều người duyệt, phân quyền, duyệt theo nhóm. Gọi tool qua MCP. WebAssembly. Cài plugin từ kho (G5). Tự dọn dữ liệu cũ (G5). Cron nếu PO không xếp vào G3.

## Tiêu chí nghiệm thu (đo được)

1. `{{in.data}}` chứa khoảng trắng, dấu nháy, `&`, `;` được truyền nguyên vẹn thành đúng một đối số; test với dữ liệu có ký tự đó không chạy thêm lệnh nào.
2. Khối chạy lệnh trả mã thoát 0, 1, 2 ghi đúng mã vào nhật ký; mã khác 0 vào luồng retry của G1 (số lần thử đúng `retry`).
3. Công cụ ngủ quá `timeout_s`: bị giết trong vòng 1 giây sau hạn, nhật ký ghi "hết giờ", job không mất.
4. Hủy job đang chạy: tiến trình biến mất trong 2 giây, không để tiến trình con mồ côi; khối không rơi vào "Lỗi, tạm dừng".
5. Nhật ký lần chạy có stdout và stderr; đầu ra vượt giới hạn Q6 bị cắt kèm dấu hiệu rõ.
6. Job tới khối Duyệt tay thì dừng ở "Chờ duyệt"; job khác vẫn chạy qua khối được.
7. Duyệt và Từ chối đưa dữ liệu ra đúng cổng, khối phía sau nhận đúng job; từ chối kèm lý do thì lý do có trong nhật ký.
8. Kill ứng dụng khi có 3 job chờ duyệt, mở lại: vẫn 3 job chờ, không chạy lại khối, không mất dữ liệu.
9. Duyệt hai lần cùng một job: lần hai bị từ chối với lý do "đã duyệt", không tạo job thừa.
10. Giao diện và dòng lệnh cho cùng kết quả (test ở `ahw-core` cho lớp lệnh; giao diện chỉ gọi lớp đó).
11. Chạy thử trên giao diện ở cả hai theme và cửa sổ 1000 x 640 (`AGENTS.md` bước 9); mọi điều khiển mới dùng được bằng bàn phím.
12. Mẫu mới trong `examples/` (ví dụ `6-approval`) chạy được và có `expected/`; 5 mẫu cũ không đổi kết quả. CI xanh.

## Quyết định của PO (bước 2, chốt 2026-12-12)

PO nói trong chat: "không cần trả lời, bạn tự viết giúp". Hiểu là **chấp nhận đề xuất của cả 10 câu** Q1 đến Q10 như viết bên dưới. Hệ quả: **Cron không thuộc G3** (Q1; mục C và Q2 chỉ để tham khảo, không làm); Q3 đến Q10 theo đề xuất. Muốn đổi câu nào thì sửa ở đây.

## Câu hỏi cho PO (đề xuất, đã chấp nhận)

Mỗi câu: "đồng ý" nghĩa là chấp nhận đề xuất.

- **Q1. Cron thuộc G3 hay giai đoạn khác?** Đề xuất: **không đưa vào G3**, để cùng nhóm Đầu vào/Trigger ở G5 (hoặc giai đoạn riêng), vì G3 đã có hai khối lớn và Cron cần thêm quyết định về múi giờ, bù lần lỡ, nhiều trigger song song. Mẫu cũng chưa có giao diện cấu hình lịch.
- **Q2.** (Chỉ khi Q1 là "vào G3".) Đề xuất: biểu thức cron 5 trường theo giờ máy, chỉ chạy khi engine đang chạy, **không bù** lần bỏ lỡ khi ứng dụng tắt.
- **Q3. Tham số đi vào đâu?** Đề xuất: thay `{{in.*}}` vào các phần tử của `command` (mỗi phần tử một đối số, không qua shell) và vào biến môi trường khai báo trong cấu hình khối; stdin JSON của G1 vẫn gửi như cũ. Không hỗ trợ ghi ra file tham số tạm trong G3.
- **Q4. Mã thoát.** Đề xuất: chỉ 0 là thành công, mọi mã khác là lỗi như đã chốt ở `decisions.md`; không có bảng "mã thoát chấp nhận được". Lỗi thì nhật ký ghi mã cụ thể.
- **Q5. Job bị hủy đi đâu?** Đề xuất: job bị **bỏ khỏi hàng đợi**, nhật ký ghi `Cancelled` (giữ workspace và nhật ký, G1 không tự xóa), khối phía sau không nhận gì, hủy job cha thì hủy luôn job con của nó. Có hỏi xác nhận trước khi hủy.
- **Q6. Giới hạn nhật ký stdout/stderr.** Đề xuất: giữ **1 MB** mỗi luồng mỗi lần chạy trong `events.jsonl` (phần đầu và phần cuối, cắt giữa kèm dấu hiệu), toàn văn ghi ra file `workspaces/<khối>/<job>/run.log`. Giá trị bí mật khai báo trong cài đặt plugin bị thay bằng `***`.
- **Q7. Hai cổng ra của Duyệt tay.** Đề xuất: tên `approved` ("Đã duyệt") và `rejected` ("Từ chối"). Mẫu ghi "Yêu cầu sửa"; spec dùng "Từ chối" cho khớp mô tả mẫu "bấm Duyệt hoặc Yêu cầu sửa" thành cùng một ý. Nếu muốn nhãn "Yêu cầu sửa" thì chỉ đổi chữ hiển thị, không đổi hành vi. Từ chối không tự gọi lại khối trước; muốn làm lại thì nối dây từ `rejected` về khối cần làm lại (đồ thị phải không vòng, nên cần khối riêng; **không có vòng lặp trong G3**).
- **Q8. Người duyệt có được sửa dữ liệu không?** Mẫu nói "kiểm tra, sửa dữ liệu". Đề xuất G3: **chỉ xem**, không sửa trong ứng dụng; muốn sửa thì mở thư mục workspace sửa tay rồi duyệt (dữ liệu duyệt là dữ liệu lúc bấm). Sửa dữ liệu ngay trong màn hình duyệt để giai đoạn sau.
- **Q9. Hạn chờ duyệt.** Đề xuất: **không có hạn**, job chờ tới khi người bấm; chuông nhắc khi mở lại ứng dụng. Không tự duyệt, không tự từ chối khi quá hạn.
- **Q10. Đặt tên và thuật ngữ.** Đề xuất: khối tên hiển thị "Duyệt tay" (nhãn `DUYỆT TAY`), mã loại `approval`, trạng thái "Chờ duyệt"; mô tả mẫu "Chờ người duyệt" dùng làm mô tả ngắn. Đồng ý thì ghi thêm vào `GLOSSARY.md` khi có.

## Chỗ chưa chắc (của người viết spec)

- Chưa chạy thử phần mềm; "Hiện trạng" đọc từ `plugin.rs`, `events.rs`, `registry.rs` và spec G1/G2, chưa đọc hết `engine.rs` (31 KB) và `ahw-app`. Cần đối chiếu ở bước plan: engine có chỗ nào sẵn để giữ job ở trạng thái chờ ngoài "tạm dừng" của khối hay không.
- Repo chưa có `GLOSSARY.md` và `docs/adr/`, nên thuật ngữ lấy từ `decisions.md` và các spec G1/G2.
- Giới hạn 1 MB (Q6) và "hủy job cha thì hủy job con" (Q5) là con số và quy tắc do người viết đặt, chưa có nguồn.
- Chưa rõ `teams_cli` trong mẫu Duyệt tay là công cụ thông báo qua Teams; G3 coi đó là plugin của khối Chạy Tool đặt trước Duyệt tay, không phải tính năng của khối Duyệt tay.
