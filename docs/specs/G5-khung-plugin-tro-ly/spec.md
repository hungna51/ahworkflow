# G5: Cài đặt đầy đủ, Plugin, khung Files và Trợ lý nổi

Trạng thái: **bước 1 và 2 xong (2026-12-13)**. PO trả lời Q1, Q2, Q3, Q12: **đồng ý cả bốn đề xuất** (chia bốn đợt G5a đến G5d; Đơn hàng là plugin riêng, G5 chỉ làm chỗ cắm; khóa lưu ở Windows Credential Manager; Trợ lý chia d1 và d2). Mười câu còn lại (Q4 đến Q11, Q13, Q14) PO chưa trả lời riêng nên **áp dụng đề xuất**; PO muốn đổi câu nào thì sửa thẳng trong mục "Câu hỏi cho PO". Chưa có plan.
Nguồn: `docs/decisions.md` (mục Công cụ dùng chung, Plugin, Cài đặt, Trợ lý nổi, Giai đoạn), `docs/prototype/ohta_teams_rust_preview.html` (khung Files bên phải, Kho Plugin, Cài đặt chung, Trợ lý điều phối AI, Đơn hàng), `docs/specs/G1-engine/` đến `G4-phong-ai-model/` (các mục ghi "để G5").

## Mục tiêu

Sau G5, AHWorkflow là một phần mềm dùng được hằng ngày, không chỉ là một sơ đồ:
- mọi thông số đổi được nằm trong Cài đặt, chia trang rõ ràng, khóa bí mật có chỗ lưu an toàn;
- plugin cài, gỡ, bật tắt được và có trang cài đặt tự vẽ từ `plugin.toml`;
- mở được file ngay trong ứng dụng (khung Files), không phải bật File Explorer;
- một **Trợ lý nổi** điều khiển phần mềm thay người dùng bằng lời, dùng cùng lớp lệnh với giao diện, có quyền hạn ba mức và nhật ký thao tác.

Đơn hàng OHTA **không** là tính năng của lõi (`decisions.md`: Đơn hàng, Teams, ZWCAD, DXF là plugin). G5 chỉ làm chỗ cắm để plugin Đơn hàng gắn vào (mục "Chỗ cắm cho Đơn hàng").

## Vì sao phải chia G5

Năm việc trong dòng G5 của `decisions.md` (Files, Plugin, Đơn hàng, Trợ lý nổi, Cài đặt) không làm chung một vòng chín bước được: riêng Trợ lý nổi (nhiều cuộc chat, bản nháp, gộp tự động, nén ngữ cảnh) lớn hơn cả G4. Đề xuất **chia thành bốn đợt**, mỗi đợt một vòng chín bước riêng như G2b và G2c, theo thứ tự phụ thuộc:

| Đợt | Nội dung | Phụ thuộc |
|---|---|---|
| **G5a** | Nền: Cài đặt đầy đủ, nơi lưu khóa bí mật, nhật ký thao tác chung, dọn dữ liệu cũ | G2b, G4 |
| **G5b** | Plugin: danh sách, cài, gỡ, bật tắt, trang cài đặt tự vẽ, chỗ cắm tab thanh bên | G5a |
| **G5c** | Khung Files: cây file và xem nhanh bên phải | G2c (làm song song được với G5b) |
| **G5d** | Trợ lý nổi: chat, công cụ, quyền ba mức; sau đó nhiều chat song song, bản nháp, gộp, nén ngữ cảnh | G5a, G5b, G4 |

## Hiện trạng (đọc từ code, 2026-12-13, `staging` b823b88)

- **Lớp lệnh chung** có ở `ahw-core::command` (`open`, `apply`, `undo`, `redo`, `assign_model`, `add_model`...) và mỗi lệnh sửa luồng trả về một đối tượng thay đổi đảo ngược được; luồng có số phiên bản (G2). Chưa có lệnh cho cài đặt, plugin, chạy và tạm dừng ngoài `Host`.
- **Cài đặt** có cửa sổ trang riêng với ba trang: Giao diện, Lưu trữ, Model và API. `settings.json` có `theme`, `accent`, `grid`, `window`, `open_tabs`, `inspector_width`. Chưa có nơi lưu khóa bí mật (G4 chỉ đọc khóa từ biến môi trường), chưa có trang Ngôn ngữ và định dạng, chưa có dọn dữ liệu.
- **Plugin** nạp lúc khởi động từ `plugins/<tên>/plugin.toml` (`plugin::load_dir`): khối `[[block]]` và công cụ `[[tool]]`. Chưa có cài, gỡ, bật tắt, nạp lại khi đang chạy, mục cài đặt riêng của plugin.
- **Nhật ký thao tác chung** chưa có (G3 chỉ ghi trường `by` ở sự kiện duyệt). `events.jsonl` là nhật ký của job, không phải của thao tác người dùng.
- **Khung Files, Trợ lý, Đơn hàng, thanh bên Plugin:** chưa có; thanh trái chỉ có Workflow và Cài đặt (G2c cố ý không vẽ nút giả).
- **Model và API, Phòng AI, chi phí** đã có (G4): Trợ lý dùng lại, không dựng thêm danh sách model.

## Mẫu có gì

- **Khung Files** (bên phải, kéo đổi độ rộng, nút ẩn hiện): cây file, xem nhanh nội dung một file, chia đôi cây và xem nhanh, mở rộng toàn khung; mở được như một tab.
- **Kho Plugin:** danh sách chia nhóm (Phòng Workflow, Nút Đơn hàng, Giao diện riêng, Sự kiện hệ thống), nút tạo plugin mới bằng form (tên, loại hành động, hook, phạm vi), tự sinh `plugin.json`.
- **Cài đặt chung:** Giao diện và hiển thị, Ngôn ngữ và định dạng (tiếng Việt, Nhật, Anh; múi giờ; đơn vị mm hoặc inch), Trợ lý điều phối AI (bật bong bóng, model, endpoint, **khóa API có nút Hiện**, tự gợi ý sửa lỗi, cho phép trợ lý tạo plugin), Quản lý file và lưu trữ (thư mục làm việc, thư mục plugin, thời gian giữ file, dọn file tạm, đồng bộ danh sách đơn mỗi 60 giây).
- **Trợ lý điều phối AI:** bong bóng kéo đặt được ở mọi nơi, mở thành hộp chat.
- **Đơn hàng:** danh sách đơn OHTA (mã, trạng thái, hạn, người làm, chú ý, tính tiền) lấy từ nguồn ngoài.
- **Mẫu là mô phỏng:** khóa API chỉ là ô nhập, model là danh sách cứng, danh sách đơn có 0 dòng "(mẫu)", chuỗi tiếng Nhật chỉ là nhãn. Các chỗ này không đưa vào lõi như mẫu vẽ; mục dưới nói cách làm thật.

## Phạm vi

### G5a. Nền: Cài đặt, khóa bí mật, nhật ký thao tác, dọn dữ liệu
1. **Trang Cài đặt mới** cạnh ba trang có sẵn: **Ngôn ngữ và định dạng** (múi giờ, định dạng ngày, đơn vị mm hoặc inch; *chưa* có ô chọn ngôn ngữ cho tới khi có bản dịch, không vẽ nút giả: Q9), **Lưu trữ và lưu giữ** (hiện đường dẫn thư mục dữ liệu và nút mở, thời gian giữ, dọn; *chưa* cho đổi thư mục dữ liệu, xem "Bổ sung từ checklist"), **Trợ lý AI** (đặt chỗ cho G5d; chỉ hiện khi G5d xong, Q11).
2. **Khóa bí mật** (Q3): ô loại "khóa bí mật" lưu vào **Windows Credential Manager**, không ghi file. Giao diện che khóa, có "Hiện" tạm thời và "Xóa". Model của G4 có thêm cách lấy khóa: nếu `key_env` có và biến đã đặt thì dùng biến (như G4); nếu không thì dùng khóa đã lưu theo mã model. Khóa không bao giờ ra `events.jsonl`, `run.log`, `settings.json`, nhật ký thao tác hay ảnh chụp.
3. **Nhật ký thao tác chung** (`actions.jsonl` trong thư mục dữ liệu, chỉ ghi thêm): mỗi lệnh qua lớp lệnh ghi `{ thời gian, ai (user hoặc assistant), lệnh, đối tượng, kết quả }`. Việc mức hai hoàn tác được từ nhật ký. Giao diện có một trang xem (lọc theo ai và theo ngày).
4. **Lưu giữ và dọn dữ liệu** (Q8): chọn giữ 7, 30, 90 ngày hoặc vĩnh viễn (mặc định vĩnh viễn, giống hành vi hiện tại) cho `runs/` và `workspaces/` đã xong. Có nút **Dọn ngay** hiện trước số job và dung lượng sẽ xóa và hỏi xác nhận; không bao giờ xóa dữ liệu của job còn chờ, đang chạy hoặc khối đang tạm dừng.
5. Mọi mục đổi là có hiệu lực ngay và hoàn tác được như các trang hiện có; mục nguy hiểm (khóa API, dọn) hỏi xác nhận.

### G5b. Plugin
6. **Trang Plugin** (thanh trái có mục Plugin; Q2): liệt kê plugin trong `plugins/` (tên, phiên bản, mô tả, số khối, số công cụ), trạng thái bật hoặc tắt, lỗi nạp nếu có (nêu tên file và dòng).
7. **Cài và gỡ** (Q4): cài từ một thư mục hoặc file `.zip` trên máy (chép vào `plugins/`); gỡ xóa thư mục và cả cài đặt của plugin. Cả hai là việc "hỏi trước" và qua lớp lệnh. Không tải từ mạng, không có kho trực tuyến.
8. **Bật tắt và nạp lại:** tắt một plugin gỡ mọi đăng ký của nó (khối, công cụ); khối đang có trong workflow hiện "plugin đã tắt" và workflow chạy tới khối đó thì tạm dừng khối với lý do rõ (không mất job). Nạp lại không cần khởi động lại ứng dụng.
9. **Trang cài đặt của plugin** (`decisions.md`): `plugin.toml` thêm `[[setting]]` (tên, nhãn, kiểu chữ, số, bật tắt, chọn, thư mục, khóa bí mật, mặc định). App vẽ thành một trang cùng kiểu dáng, lưu ở `plugins/<tên>/settings.json`, truyền cho tiến trình plugin qua biến môi trường `AHW_SETTING_<TÊN>` (khóa bí mật chỉ truyền cho đúng tiến trình đó). Plugin không khai báo thì không có trang.
10. **Chỗ cắm tab thanh bên** (Q2): `plugin.toml` khai báo `[[tab]]` (tên, biểu tượng, lệnh); app dựng một mục trên thanh trái, và vùng làm việc hiện **kết quả JSON của lệnh** vẽ bằng một số kiểu cố định (bảng, danh sách, văn bản, nút gọi lệnh). Plugin không tự vẽ HTML. Đây là chỗ plugin Đơn hàng sẽ gắn vào.
11. **Không làm** hook chạy ngầm (trước hoặc sau Phòng AI, khi lỗi, mọi sự kiện toàn phần mềm) và form "Tạo plugin mới" của mẫu (Q5, Q6).

### G5c. Khung Files
12. **Khung Files bên phải** của màn Workflow: cây thư mục của workflow đang mở (`workspaces/`, `runs/`, `workflow.json`) và thư mục dữ liệu; kéo đổi độ rộng, ẩn hiện, nhớ trạng thái. Mở được từ khối ("Mở thư mục" của Inspector chuyển thành xem trong khung, vẫn giữ nút mở File Explorer).
13. **Xem nhanh chỉ đọc** (Q7): văn bản, JSON (có định dạng), CSV (bảng), ảnh; tối đa 1 MB mỗi file (quá thì hiện phần đầu và báo cắt). File loại khác (DXF, PDF, exe) chỉ hiện tên, kích thước và nút "Mở bằng ứng dụng mặc định". Không sửa file trong khung.
14. Chia đôi cây và xem nhanh; làm việc bằng bàn phím (mũi tên, Enter, Esc); hai theme và 375 px (khung thành lớp phủ ở màn hẹp).

### G5d. Trợ lý nổi
15. **Bong bóng nổi** kéo đặt được, mở thành hộp chat; mỗi cuộc chat là nhật ký sự kiện chỉ ghi thêm (`assistant/sessions/<id>/events.jsonl`); phát lại được. Model lấy từ danh sách của G4 (Q10); chỉ làm khi có lệnh, không chạy nền.
16. **Công cụ của Trợ lý** là các lệnh của lớp lệnh chung (xem, chạy, tạm dừng, bật lại khối, mở workflow, đọc nhật ký, tìm file, thêm bỏ nối khối, sửa cấu hình, gán model, quản lý plugin) cộng công cụ plugin; **mức rủi ro** theo `decisions.md`: làm thẳng, làm thẳng và hoàn tác được, hỏi trước (xóa dữ liệu, cài gỡ plugin, đổi thư mục dữ liệu, sửa khóa API, mọi việc gửi ra ngoài hoặc tốn tiền). Công cụ không khai báo mức thì hỏi trước. Mức hỏi trước hiện thẻ xác nhận trong chat nêu đúng việc sắp làm.
17. **Ngữ cảnh màn hình** thêm mỗi lượt như một tin riêng (workflow đang mở, khối đang chọn, khối đang lỗi); Trợ lý **biết plugin nào đang cài** bằng lệnh liệt kê, không ghi cứng vào prompt. Skill của Trợ lý nằm ở `assistant/skills/<tên>/SKILL.md` (Q5 của G4).
18. **Khóa bí mật** Trợ lý dùng được nhưng không thấy; app che trong chat và nhật ký.
19. **Nhiều cuộc chat song song, bản nháp và gộp tự động, nén ngữ cảnh** (đợt sau của G5d, Q12): mỗi cuộc chat sửa trên một bản nháp riêng của luồng; gộp theo đúng khối, dây, cấu hình đã đổi (không theo dòng chữ); hai cuộc sửa cùng một giá trị thì cuộc sau thắng, ghi nhật ký, báo cả hai cuộc chat, hoàn tác được; thay đổi làm hỏng cấu trúc (xóa khối đang có job chờ) bị chặn. Nén khi lịch sử đầy 80% cửa sổ model, giữ khoảng 16% gần nhất, tóm tắt phần cũ, nhật ký gốc không bị sửa.
20. Tác nhân trong **Phòng AI** vẫn **không** sửa workflow (Q7 của G4 giữ nguyên); chỉ Trợ lý nổi sửa.

### Chỗ cắm cho Đơn hàng
21. Plugin Đơn hàng (dự án riêng, dùng `cli-anything-ohta-teams` và skill OHTA hiện có) gắn vào bằng `[[tab]]` (mục 10), `[[setting]]` (mục 9, ví dụ thư mục đơn, chu kỳ đồng bộ) và công cụ `[[tool]]` (G4). G5 kèm một **plugin mẫu "Đơn mẫu"** chỉ có dữ liệu giả trong repo để kiểm thử chỗ cắm; không phải sản phẩm.

## Ngoài phạm vi G5
Plugin Đơn hàng thật (đọc Microsoft Lists, Teams, ZWCAD, DXF; dự án riêng sau G5). Tải plugin từ mạng, kho trực tuyến, ký số plugin, WebAssembly, MCP. Hook chạy ngầm theo sự kiện. Form tạo plugin không cần code (để Trợ lý làm: Q6). Tiếng Nhật và tiếng Anh (cần bản dịch; làm khi có người dịch). Nhiều người dùng, đồng bộ đám mây. Trí nhớ dài hạn tự động. Cron (đã hẹn ở G3, chưa xếp). Streaming từng chữ ra canvas. Sửa file trong khung Files.

## Tiêu chí nghiệm thu (đo được)

**G5a**
1. Lưu một khóa vào Credential Manager rồi chạy khối `ai`: khối gọi model thật hoặc giả với khóa đó; quét toàn thư mục dữ liệu và mọi nhật ký không thấy giá trị khóa.
2. Mỗi lệnh qua lớp lệnh sinh đúng một dòng `actions.jsonl` có `ai` là `user` hoặc `assistant`; test kiểm 5 loại lệnh.
3. Giữ 30 ngày: dữ liệu job xong cũ hơn 30 ngày bị dọn khi bấm **Dọn ngay** và đã xác nhận; dữ liệu job còn chờ, đang chạy, khối tạm dừng không bao giờ bị xóa (test với 3 trạng thái); số job và dung lượng hiện trước khi xóa khớp số thật.
4. Đổi múi giờ hoặc định dạng ngày: mọi thời gian hiển thị (nhật ký, chuông, chi phí) đổi theo ngay, không khởi động lại.

**G5b**
5. Cài một plugin từ thư mục và từ `.zip`: khối và công cụ của nó hiện trong bảng khối mà không khởi động lại; gỡ thì biến mất và thư mục cùng cài đặt của nó bị xóa sau khi xác nhận.
6. Tắt plugin đang có khối trong workflow: khối hiện "plugin đã tắt", job tới khối đó tạm dừng khối, không mất job; bật lại thì "Chạy tiếp từ đây" chạy được.
7. `plugin.toml` có `[[setting]]` đủ 7 kiểu: trang vẽ đúng, lưu ở `plugins/<tên>/settings.json`, tiến trình plugin nhận giá trị qua biến môi trường; plugin cũ không khai báo vẫn chạy y nguyên.
8. `plugin.toml` có `[[tab]]`: mục thanh trái hiện, bấm chạy lệnh và vẽ đúng bốn kiểu kết quả; lệnh lỗi thì tab báo lỗi kèm lý do.

**G5c**
9. Mở một workflow: cây file hiện đúng thư mục, mở file văn bản, JSON, CSV, ảnh ở khung xem; file lớn hơn 1 MB hiện phần đầu và báo cắt; file DXF chỉ hiện tên và nút mở ngoài.
10. Khung dùng được hoàn toàn bằng bàn phím; hai theme; 1000 x 640 và 375 x 700 không đè hay tràn ngang.

**G5d**
11. Trợ lý (model giả) nhận "tạm dừng khối a": khối tạm dừng, dòng nhật ký thao tác có `ai = assistant`; "thêm khối Ghi file" thêm được và hoàn tác được một lần.
12. Công cụ mức hỏi trước (xóa workspace, gỡ plugin): không chạy cho tới khi người dùng bấm xác nhận trong thẻ; từ chối thì model nhận "không được phép" và không có gì đổi (kiểm bằng dữ liệu còn nguyên).
13. Khóa API không xuất hiện trong chat, `assistant/sessions/*/events.jsonl` hay nhật ký thao tác sau một lần Trợ lý gọi khối dùng khóa.
14. Đóng và mở lại ứng dụng: cuộc chat phát lại đúng từ nhật ký.
15. (Đợt sau) Hai cuộc chat sửa hai khối khác nhau: cả hai thay đổi vào luồng thật; cùng một giá trị: cuộc sau thắng, cả hai cuộc được báo; xóa khối đang có job chờ bị chặn.
16. (Đợt sau) Lịch sử vượt 80% cửa sổ: tóm tắt tự chạy, `events.jsonl` gốc không đổi, lượt kế tiếp vẫn hiểu việc đang làm (kiểm bằng model giả có kịch bản).

**Chung**
17. Mọi điều khiển mới dùng được bằng bàn phím và có tên truy cập; chạy thử app thật ở hai theme, 1000 x 640 và 375 x 700 (`CLAUDE.md` bước 9); không nút giả. Test cũ của G1 đến G4 vẫn xanh; không test nào gọi mạng thật.

## Kiểm thử (ràng buộc cho bước 7)

Không test nào gọi API thật. Dùng model giả của G4 (`tests/support/fake_model.rs`). Credential Manager cần một lớp kho khóa có hai bản: thật (Windows) và trong bộ nhớ (test), để test chạy được trên CI. Plugin mẫu "Đơn mẫu" và các plugin thử nằm trong `tests/` hoặc `examples/`. Kiểm tay bước 9 cho từng đợt: một lần với khóa thật qua Credential Manager (PO), hai theme, 1000 x 640 và 375 x 700.

## Câu hỏi cho PO (bước 2)

Mỗi câu có đề xuất. **Đã chốt (PO, 2026-12-13):** Q1, Q2, Q3, Q12 theo đề xuất. **Áp dụng đề xuất vì PO chưa phản đối:** Q4 đến Q11, Q13, Q14.

- **Q1. Chia G5 thành bốn đợt G5a, G5b, G5c, G5d và làm theo thứ tự a, b, c, d (c làm song song được với b)?** Đề xuất: **có**. Lý do: Trợ lý nổi (đợt d) cần nền ở a và b, và một vòng chín bước cho cả G5 sẽ vượt khả năng duyệt của PO.
- **Q2. Đơn hàng là plugin riêng của OHTA, G5 chỉ làm chỗ cắm (`[[tab]]`, `[[setting]]`) và một plugin mẫu dữ liệu giả?** Đề xuất: **có**, đúng `decisions.md`. Hệ quả: mục Đơn hàng và Plugin trên thanh trái chỉ hiện khi có plugin cấp tab hoặc ở G5b (không vẽ nút giả).
- **Q3. Nơi lưu khóa bí mật: Windows Credential Manager (qua crate `keyring`), thay vì file mã hóa tự làm?** Đề xuất: **Credential Manager**. Lý do: có sẵn trên Windows 11, không tự giữ mã hóa, khóa theo tài khoản Windows. Biến môi trường của G4 vẫn dùng được và được ưu tiên nếu đặt.
- **Q4. Cài plugin chỉ từ thư mục hoặc `.zip` trên máy, không tải từ mạng?** Đề xuất: **có** (v1 một người một máy; tải plugin từ mạng là rủi ro bảo mật lớn, để sau).
- **Q5. Chưa làm hook chạy ngầm của plugin (trước hoặc sau Phòng AI, khi lỗi, mọi sự kiện)?** Đề xuất: **chưa làm**. Lý do: chạy không người và không hỏi; cần bàn riêng về quyền hạn; công cụ, khối, trang cài đặt và tab đã đủ cho plugin Đơn hàng.
- **Q6. Chưa làm form "Tạo plugin mới" của mẫu; Trợ lý tạo plugin sau này theo mức hỏi trước (ghi vào `plugins/`)?** Đề xuất: **có**. Lý do: form không code sinh `plugin.json` mà lõi không dùng; Trợ lý làm được việc đó tốt hơn và có hỏi trước.
- **Q7. Khung Files chỉ đọc, giới hạn 1 MB, chỉ xem văn bản, JSON, CSV, ảnh; DXF và PDF mở bằng ứng dụng ngoài?** Đề xuất: **có**. Lý do: viewer DXF là một dự án riêng; sửa file trong khung gây rủi ro lẫn với engine.
- **Q8. Dọn dữ liệu: mặc định giữ vĩnh viễn, tự dọn tắt; chỉ dọn khi bấm "Dọn ngay" sau xác nhận, và không bao giờ xóa dữ liệu của job còn sống?** Đề xuất: **có**. Lý do: giống hành vi G1 ("không tự xóa"), tránh mất dữ liệu đột ngột.
- **Q9. Trang "Ngôn ngữ và định dạng" chỉ có múi giờ, định dạng ngày, đơn vị đo; chưa có ô chọn ngôn ngữ cho tới khi có bản dịch tiếng Nhật hoặc Anh?** Đề xuất: **có** (không vẽ nút giả; chuỗi giao diện đã gom một chỗ, thêm ngôn ngữ sau không phải làm lại).
- **Q10. Trợ lý dùng model từ danh sách Model và API của G4, không có danh sách model hay ô khóa riêng như mẫu?** Đề xuất: **có**. Lý do: một nơi khai báo model, khóa đi theo Q3.
- **Q11. Trang "Trợ lý AI" trong Cài đặt (model, skill, mức rủi ro từng công cụ, ngôn ngữ trả lời, ngưỡng nén) chỉ dựng ở G5d?** Đề xuất: **có**, vì chưa có Trợ lý thì trang đó là nút giả.
- **Q12. Đợt d chia hai: d1 (một cuộc chat, công cụ, quyền ba mức, nhật ký) làm trước, d2 (nhiều cuộc chat song song, bản nháp và gộp tự động, nén ngữ cảnh) làm sau?** Đề xuất: **có**. Lý do: d1 đã dùng được; d2 là phần rủi ro nhất (gộp, xung đột) nên tách để duyệt riêng. Số cuộc chat song song tối đa: **3**.
- **Q13. Nhật ký thao tác chung (`actions.jsonl`) làm ở G5a, trước Trợ lý?** Đề xuất: **có**. Lý do: Trợ lý và việc hoàn tác từ nhật ký cần nó; làm sớm thì mọi lệnh mới tự ghi.
- **Q14. Khi cài một plugin trùng tên khối hoặc công cụ với plugin đã có: từ chối cài và nêu tên trùng, không ghi đè?** Đề xuất: **có** (lõi đăng ký đã báo trùng, `DuplicateKind`).

## Chỗ chưa chắc (của người viết spec)

- **Credential Manager trong CI:** runner Windows của GitHub có Credential Manager nhưng không chắc dùng được không cần phiên người dùng; cần thử ở bước plan, nếu không thì dùng lớp kho khóa giả khi chạy test và chỉ kiểm thật ở bước 9.
- **Kiểu vẽ của `[[tab]]`:** bốn kiểu (bảng, danh sách, văn bản, nút) đủ cho Đơn hàng không thì chưa biết; cần PO cho xem một màn Đơn hàng thật (nguồn dữ liệu, các cột, các hành động) trước khi chốt, và có thể phải thêm kiểu.
- **Bản nháp và gộp (mục 19):** `decisions.md` mô tả ý tưởng nhưng chưa có định dạng đối tượng thay đổi để gộp; G2 đã có đối tượng thay đổi đảo ngược, cần kiểm xem đủ cho gộp không trước khi hứa trong plan.
- **Nén ngữ cảnh** phụ thuộc cửa sổ ngữ cảnh khai báo của từng model (G4 đã có), nhưng chưa thử với model thật dài.
- **Kích thước:** ước tính sơ bộ G5a và G5c mỗi đợt cỡ G3, G5b cỡ G4, G5d1 cỡ G4 và G5d2 lớn hơn; sẽ chia thẻ cụ thể ở bước 5.

## Bổ sung từ checklist G5a (bước 4, 2026-12-13)

Sáu chỗ thiếu của `g5a-checklist.md`; PO chưa có ý khác nên áp dụng đề xuất:
- **Đổi thư mục dữ liệu không thuộc G5a.** Trang chỉ hiện đường dẫn và nút "Mở thư mục"; việc đổi (chép hay di chuyển dữ liệu, khởi động lại) là thẻ riêng sau G5a.
- **Xóa model xóa luôn khóa đã lưu** trong Credential Manager; hộp xác nhận nói rõ; hoàn tác khôi phục model nhưng báo "Chưa có khóa, nhập lại".
- **Múi giờ:** ô chọn "Theo máy" (mặc định), "UTC", "UTC+07:00 (Việt Nam)", "UTC+09:00 (Nhật Bản)", cộng ô nhập lệch tay `+HH:MM` từ −12:00 đến +14:00; nhập sai thì báo lỗi, không lưu.
- **Tuổi của job** tính từ sự kiện cuối trong `runs/<job>/events.jsonl`; job không có file này thì không dọn.
- **Dọn khi engine đang chạy:** cho phép, chỉ dọn job đã xong và quá hạn, kiểm lại hàng đợi ngay trước khi xóa; hộp xác nhận ghi số workflow đang chạy bị quét.
- **Không có Credential Manager hoặc bị chặn:** báo lỗi rõ, không lưu khóa ra file; người dùng dùng biến môi trường như G4.

## Bổ sung từ G5b (bước 3 và 4, 2026-12-14; AI chốt theo ủy quyền của PO)

- **Mục 6 sửa:** trang quản lý Plugin là một trang của Cài đặt, không phải mục cố định của thanh trái (test khóa `shell.rs` đếm hai mục; không nút giả). Thanh trái chỉ có thêm mục khi một plugin khai báo `[[tab]]`.
- **Mục 7 thêm:** thẻ xác nhận cài nêu mọi lệnh plugin sẽ chạy; cài thử rồi mới giữ; zip chống thoát đường dẫn, tối đa 1000 mục và 50 MB; chọn tệp bằng ô nhập đường dẫn.
- **Mục 8 làm rõ:** khối của plugin đã tắt dùng đúng cơ chế loại khối chưa đăng ký của engine (khối tạm dừng, job không mất); chỉ đổi câu chữ thành "plugin `x` đã tắt".
- **Mục 9 làm rõ:** `[plugin]` (`title`, `version`, `description`) tùy chọn; `[[setting]]` sáu kiểu; khóa `secret` lưu ở kho khóa của G5a, không ở `settings.json`.
- **Mục 10 làm rõ:** `[[tab]]` hiện kết quả JSON ba kiểu `table`, `list`, `text` cộng nút gọi lệnh; chưa có kiểu thứ tư.

## Bổ sung từ G5c (bước 3 và 4, 2026-12-14; AI chốt theo ủy quyền của PO)

- **Mục 12 sửa:** khung Files là một tab ở cột phải cạnh Inspector (cùng chỗ, cùng cách kéo độ rộng và ẩn hiện); ở 375 px xếp dưới canvas như Inspector, không có lớp phủ. Hai gốc cố định: Workflow và Dữ liệu.
- **Mục 12 làm rõ:** nút "Mở thư mục" của Inspector giữ nguyên (mở File Explorer); thêm nút riêng "Xem trong khung Files" (test khóa `v28_04`, `v31_04`).
- **Mục 13 làm rõ:** chỉ đọc, không ra khỏi gốc, không theo liên kết ra ngoài; CSV tối đa 200 hàng và 50 cột; không theo dõi thay đổi tự động, có nút làm mới.

## Bổ sung từ G5d1 (bước 3 và 4, 2026-12-14; AI chốt theo ủy quyền của PO)

- **Mục 15 làm rõ:** d1 có một cuộc chat đang mở và danh sách các cuộc cũ để mở và tiếp tục; **không** có công tắc "tự gợi ý sửa lỗi khi khối lỗi" của mẫu (Trợ lý chỉ làm khi có lệnh).
- **Mục 16 làm rõ:** mức "hỏi trước" gồm xóa dữ liệu và workspace, cài và gỡ plugin, sửa hoặc xóa khóa API, tạo job cho workflow có khối `ai`, công cụ plugin `irreversible`; thẻ xác nhận chặn thật, từ chối hoặc hết 10 phút thì model nhận "không được phép". Người dùng đổi được mức công cụ trừ các mục luôn hỏi.
- **Mục 16 làm rõ:** Trợ lý sửa luồng qua `Editor` đang mở của giao diện (`as_actor(Assistant)`); hoàn tác dùng chung lịch sử với giao diện; `set_key` do người dùng nhập giá trị ở thẻ, model không bao giờ thấy.
- **Mục 19 giữ cho d2:** nhiều cuộc chat song song, bản nháp, gộp tự động, nén ngữ cảnh; d1 báo lỗi "cuộc chat quá dài" khi chạm 95% cửa sổ.
- **Chỗ chưa chắc thêm:** chưa có hạn mức chi phí theo ngày cho Trợ lý (hiện token và chi phí cuối mỗi lượt).
## Bổ sung từ G5d2 (bước 1 và 2, 2026-12-14; AI chốt theo ủy quyền của PO)
- **Mục 19 chi tiết hóa** ở `g5d2-spec.md`: tối đa 3 cuộc chat đang chạy; bản nháp tự gộp khi lượt kết thúc bình thường, Dừng hoặc lỗi thì giữ nháp chờ Gộp hoặc Bỏ; xung đột với người dùng sửa tay thì người dùng thắng, giữa hai cuộc chat thì cuộc gộp sau thắng; gộp tất cả hoặc không gì; nén ở 80% giữ 16% gần nhất, tóm tắt bằng model của cuộc chat, không sửa nhật ký gốc.
