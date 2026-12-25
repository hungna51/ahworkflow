# G19 đợt 3: kế hoạch

Theo `spec.md` phần 4 và điều 65.

## Luật an toàn

1. **Một cổng gửi.** `ahw_core::donai::gate` quyết gửi ngay hay chờ duyệt. Chỉ `donai::outbox` tạo được `Permit`, mà `Sender::send` bắt buộc có `Permit`: không chỗ nào khác gọi gửi được, bắt ngay lúc biên dịch.
2. **Độ khó do app đọc** ngay lúc gửi, không lấy từ lời model. Đọc không được, để trống hay lạ thì coi là mức 5.
3. **Công tắc "Tự nhận và gửi đơn"** mặc định tắt: tắt thì mọi lần gửi chờ duyệt và không tự nhận việc.
4. **Không gửi trùng.** Mỗi lần gửi ghi vào `outbox.json` trước khi gửi. Cùng đơn, cùng việc, cùng nội dung thì không gửi lại. Không rõ kết quả (lỗi mạng, app tắt giữa chừng) thì đọc lại luồng tin; không thấy thì chờ người bấm, không tự gửi lại.
5. **Phiên đơn không đi vòng được cổng.** `claude::guard::check_order` từ chối hẳn: chạy `teams-plugin`, gọi mạng để gửi, công cụ MCP gửi hay xóa. Tiến trình Claude Code của phiên đơn được trỏ kho đăng nhập của plugin vào thư mục trống. Phiên đơn không có công cụ workflow của AHW.
6. **Người gửi** là tài khoản AI trong cài đặt của plugin, app tự đặt.
7. Thẻ "PO duyệt" là bản ghi trong `outbox.json`, không hết hạn.

Đây là các lớp chặn lỗi; một phiên cố ý phá bằng mã tự viết vẫn có thể đi vòng, vì nó chạy lệnh được trên máy.

## Phạm vi của "mọi lần gửi"

Cổng này áp cho việc **AI** gửi (phiên đơn và Điều phối). Người tự gửi ở cửa sổ đơn, thẻ chi tiết, sửa hàng loạt, và các luật tự động người dùng đã đặt vẫn như cũ.

## Việc

1. Lõi (PR 3a): `ahw-core/src/donai/{mod,outbox,intake,board}.rs`, `check_order`. Test `crates/ahw-core/tests/g19_don.rs` (G19-71 đến G19-84). Soát riêng trước khi gộp.
2. Giao diện và nối plugin (PR 3b): thẻ AI của cửa sổ đơn thành khung chat (bỏ phần chạy workflow trong thẻ đó), công cụ của phiên đơn (đọc tin, gửi check, nộp, hỏi), theo dõi tin tag, Người triển khai = AI, thẻ duyệt, chat Điều phối ghim, bảng tình trạng, dòng chuông người lạ, trang Cài đặt, giữ ấm đơn chờ check. Plugin giả để test.

## PR 3b phần 1: nối plugin, phiên đơn, thẻ AI

### Lõi (`ahw-core/src/donai/`)

- `order.rs`: một đơn là `(plugin, nguồn, id)`; khóa của đơn trong sổ gửi là mảng JSON của ba chữ đó. Tệp của đơn ở `<data>/don/<plugin>/<nguồn>/<id>/`. Cuộc chat ở `<data>/donai/chats/<plugin>/<nguồn>/<id>/`, ngoài lịch sử của trợ lý chính, và chỉ bộ chạy phiên đơn mở nó (luôn có `Agent::with_order`).
- `settings.rs`: `<data>/donai/settings.json`. Công tắc mặc định tắt; thiếu hoặc hỏng thì coi là tắt. Trạng thái ghi khi gửi check và khi nộp, người phụ trách, bảng quyền theo độ khó.
- `teams.rs`: `Sender` thật, chạy plugin qua trait `PluginRun`. Tài khoản gửi là tài khoản AI của plugin (`tab tai-khoan ai`); chưa đặt, hoặc plugin chưa biết gửi một lần (`mot_lan`), thì từ chối gửi. Lỗi rõ là chưa gửi → `Refused`; mọi lỗi khác → `Unknown`. `was_sent` trả lỗi khi không đọc được cả chuỗi tin, so giờ lệch được 10 phút. Gửi xong mới ghi cột và đính tệp; lỗi ở hai bước này chỉ cảnh báo, không gửi lại tin.
- `tools.rs`: công cụ của phiên đơn (`doc_don`, `doc_chuoi`, `gui_check`, `nop_bai`, và chính sách của `ask_user`). Đơn, cột và người được tag do app đặt. Tệp gửi phải nằm trong thư mục đơn. Trong một lượt, lần gửi thứ hai cùng loại phải chờ PO. Thẻ chờ mới thay thẻ chờ cũ cùng loại. Quá 3 vòng sửa thì không gửi nữa.
- Hỏi người phụ trách là một loại gửi mới (`SendKind::Question`), đi qua cùng cổng với quyền của gửi check; hình được khoanh hẳn vào ảnh.

### Plugin Teams (repo `ahw-plugin-teams`)

Cần sửa: khi Teams trả 5xx lúc tạo chuỗi, plugin đăng tin lần hai dạng link. Thêm tham số `mot_lan` cho `gui-tin` (không đăng lần hai sau 5xx) và lệnh đọc `tab tai-khoan ai`.

### Giao diện

Thẻ AI của cửa sổ đơn thành khung chat của phiên: dòng thời gian, thẻ câu hỏi (nút gửi người phụ trách), thẻ xin phép, thẻ duyệt gửi, hàng đợi, ô nhập; nút **Làm đơn** khi chưa có phiên. Cửa sổ hẹp dưới 1000px mở thẻ bằng nút trên thanh tiêu đề. Một `Board` cho cả app.

Test: `crates/ahw-core/tests/g19_phien.rs` (G19-85 đến G19-99), `crates/ahw-app/src/order_ai/tests.rs` (G19-100 đến G19-106).

Thêm khi làm: lần gửi đi được cũng bỏ thẻ chờ cũ cùng loại; thẻ AI báo ngay khi mở nếu thiếu Claude Code hoặc skill.

Chạy thử không cần Teams: `tools/fake-teams/` (plugin giả) và chữ `lamdon` của `tools/fake-claude`.

## PR 3b phần 2: tự nhận việc, Điều phối, Cài đặt, giữ ấm, hạn mức

### Plugin Teams

Một lệnh chỉ đọc mới, `tab nhan-viec`:

- `tai-khoan`: tài khoản AI và tài khoản workflow (không gọi mạng).
- `nguoi`: tìm người trong kênh theo tên, trả `id` và tên.
- không tham số, stdin `{tu_ms, moc}`: tin mới tag tài khoản AI (kèm `id` người gửi), và các đơn có Người triển khai vừa thành tài khoản AI (kèm người đặt, lấy từ lịch sử phiên bản của dòng; không biết thì để trống). `moc` là con trỏ app giữ hộ; `loi` liệt kê phần đọc không được.

Không ghi, không gửi.

### Lõi (`ahw-core/src/donai/`)

- `inbox.rs`: `donai/inbox.json` giữ mốc, con trỏ, việc chờ giao và dòng chuông. Công tắc tắt thì không gọi plugin. Việc được ghi xuống đĩa **trước** khi đánh dấu đã xử lý (`seen.json`), và chỉ xóa khi lượt của phiên kết thúc: app tắt giữa chừng thì giao lại.
- Mốc chỉ tiến khi đọc trọn; mỗi lần đọc lùi 10 phút, `seen.json` chống lặp.
- `status.rs`: bảng tình trạng từ `Board` và `Outbox::records`; đơn đang chờ phản hồi sau khi gửi check.
- `coordinator.rs`: hai công cụ `tinh_trang`, `mo_phien`. Không có công cụ gửi.
- `Agent::with_coordinator`: như phiên đơn (plugin trỏ vào thư mục trống, không MCP của máy) và từ chối mọi công cụ riêng của Claude Code.
- Hạn mức: lượt bị từ chối vì hết hạn mức ghi dòng `Limit` có giờ mở lại; phiên đơn chờ tới giờ đó rồi chạy tiếp.

### App

- `order_ai/intake.rs`: luồng nền đọc mỗi 60 giây khi công tắc bật, giao việc vào `Board` qua hub của phiên đơn, chạy cả khi app ở khay.
- Chat **Điều phối** ghim trên cùng lịch sử, có bảng tình trạng; bấm một đơn mở thẻ AI.
- Chuông: người lạ (kèm nút thêm), đơn không rõ ai giao, câu hỏi và thẻ duyệt đang chờ.
- Cài đặt › Trợ lý AI: công tắc (hỏi lại, ghi giờ bật), người được phép, lệnh nhanh, quyền theo độ khó, người phụ trách, giá trị cột trạng thái, giữ ấm đơn chờ check.
- Giữ ấm đơn chờ check dùng lại bộ giữ ấm của chat (chung giới hạn số chat và số giờ).

Test: `crates/ahw-core/tests/g19_nhan.rs` (G19-113 đến G19-129), `crates/ahw-app/src/order_ai/intake_tests.rs` (G19-130 đến G19-138), và `i_nv.rs` trong repo plugin.

## Sửa sau lần chạy thật: thư mục phiên đơn được dùng

Phiên đơn chỉ có thư mục đơn, nên skill thật đọc thư mục của nó cũng hiện thẻ xin phép. Không ai bấm thì không đơn nào xong (điều 25: danh sách thư mục thêm hoặc bỏ được).

- Cài đặt › Trợ lý AI › Tự nhận và gửi đơn có danh sách **Thư mục phiên đơn được dùng**, mỗi mục "chỉ đọc" hoặc "đọc và ghi". Lưu ở `donai/settings.json` (`folders`). Mặc định trống; trống thì y như trước.
- Luật ở `claude/guard/folders.rs`, chỉ cho phiên đơn:
  - "chỉ đọc": Read, Glob, Grep và lệnh shell chắc chắn chỉ đọc (danh sách lệnh cho phép, không chuyển hướng ra tệp, không biến, không lệnh con) thì không hỏi; còn lại hỏi.
  - "đọc và ghi": như thư mục đơn.
  - Mục lồng nhau thì mục sâu nhất quyết. Lệnh không chỉ đọc mà chỉ tới thư mục chứa một mục "chỉ đọc" thì hỏi.
  - Đường dẫn hai phía được phân giải (liên kết, `..`) rồi mới so.
  - Mọi luật chặn (gửi, Teams, mạng, `donai/`, tệp của cổng gửi, thư mục plugin, workflow) chạy trước và không đổi.
- Không nhận mục quá rộng, và bỏ qua nếu nó nằm sẵn trong tệp: thư mục trên mạng (cả ổ mạng đã gán chữ), gốc ổ đĩa, thư mục người dùng và cha của nó, thư mục dữ liệu AHW (và cha, con), dữ liệu plugin Teams, `.claude` (trừ thư mục `skills` bên trong), nơi giữ khóa và mật khẩu.
- Thư mục được đưa cho Claude Code bằng `--add-dir` để nó không tự hỏi. `--add-dir` cũng cho sửa tệp theo chế độ quyền (Auto), nên "chỉ đọc" do hook giữ: hook trả `ask` thì Claude Code vẫn phải hỏi.
- Lời dặn của phiên đơn: đơn đã nhận và tệp đã tải sẵn, không chạy `--nhan-don`, chép gói check vào thư mục đơn trước khi gọi `gui_check`; kể tên các thư mục được dùng.
- Script chạy với `--nhan-don` (nhận đơn, ghi lên Teams/Lists) mà không có `--thu`: phiên đơn bị chặn, nơi khác thì hỏi, như `--gui-chuoi-don` (G19-167).
- Bấm Dừng khi thẻ xin phép đang mở: bỏ dòng "Đang chờ bạn".

Test: `crates/ahw-core/tests/g19_thu_muc.rs` (G19-152 đến G19-161, G19-166), `crates/ahw-app/src/order_ai/folder_tests.rs` (G19-162 đến G19-165).

## Sửa bốn chỗ của hàng rào phiên đơn

- **Cổng gửi.** Script của skill chỉ hiểu `--thu`, cờ lạ bị bỏ qua. Với script Python/Node, chỉ `--thu` là chạy thử; `--dry-run`, `--help`, `--version` không còn được tính (chương trình `.exe` vẫn như cũ). `gui-tin`, `sua-don`, `dinh-tep` không có `--thu`: phiên đơn bị chặn, nơi khác thì hỏi. Tùy chọn của trình chạy (`-X utf8`) và `pythonw` không còn che được script. Chỗ này đổi cả khi danh sách thư mục trống.
- **Đường dẫn có dấu cách** (chỉ khi có danh sách thư mục). `claude/guard/words.rs` chỉ tách lệnh khi chắc chắn; đường dẫn nằm trong dấu nháy được xét nguyên cả. Không chắc thì xét như cũ. Dấu nháy cong luôn hỏi.
- **Script check ở thư mục chỉ đọc.** Không hỏi đúng một dạng: `python -I <đường dẫn đầy đủ tới .py có thật trong thư mục chỉ đọc> …` (hoặc `py`), mọi đường dẫn khác ở thư mục đơn hoặc "đọc và ghi".
- **Thư mục người dùng.** `$HOME`, `~/` đầu từ (bash, PowerShell) và `$env:USERPROFILE` (PowerShell) được viết ra rồi mới xét. `%USERPROFILE%` chỉ cmd hiểu nên vẫn hỏi. Đường dẫn bắt đầu bằng biến khác thì hỏi.

Vẫn hỏi: `cmd /c`, `bash -c`, `python -c` và chương trình đọc lại chữ; dấu nháy lẻ hay lồng nhau, `''`, ký tự thoát, biến, lệnh con, khối, chú thích; `$HOME` không nháy trong bash khi thư mục người dùng có dấu cách.

Test: `crates/ahw-core/tests/g19_rao_*.rs` (G19-172 đến G19-190).

## Phiên đơn làm được việc khi không có người ngồi canh

- **Python.** Lối tắt Python của Microsoft Store chỉ in "Python was not found". Khi mở phiên đơn, app thử `python`, `py`, `python3` (`claude/python.rs`, tối đa 10 giây mỗi cái, ngoài luồng giao diện, nhớ kết quả tới khi đóng app). Chỉ lấy từ các thư mục tuyệt đối trong `PATH`, không bao giờ từ thư mục hiện tại, thư mục đơn, thư mục "đọc và ghi" hay thư mục dữ liệu AHW. Thư mục của nó đứng đầu `PATH` của tiến trình Claude Code; lời dặn bảo dùng `python -I`, hoặc nói rõ là không có Python.
- **Guard.** Lệnh gọi đúng `python.exe` đó bằng đường dẫn đầy đủ (kể cả `& "…"`) được xét như `python`; chỉ ở chỗ lệnh được chạy. Đường dẫn Python khác vẫn như cũ.
- **Thẻ xin phép** của phiên đơn chờ 3 phút (`ORDER_WORK_WAIT`) rồi tự từ chối; Claude nhận lý do của guard và gợi ý cách khác (spec 48a). Thẻ gửi (sổ gửi) và `ask_user` không đổi; chat Điều phối và bảng chính không đổi.
- **Lệnh chỉ đọc thêm:** `where` (`/r` xét thư mục), `which`, `command -v`, `Get-Command`, `py -0p`, `python --version`.

Test: `crates/ahw-core/tests/g19_python.rs` (G19-191 đến G19-201, G19-205, G19-206), `crates/ahw-app/src/order_ai/wait_tests.rs` (G19-202 đến G19-204).

## Đợt 3e

- `sed -n '<N>p'` và `sed -n '<N>,<M>p'` là lệnh chỉ đọc trong Git Bash; mọi dạng sed khác xét như trước (G19-207, G19-208).
- Phiên đơn được dặn viết đường dẫn đầy đủ thẳng trong lệnh, không dùng biến; luật chặn không được mở rộng để hiểu biến (G19-209).
- Không thêm việc dừng lượt sau vài thẻ không ai bấm: chạy thật cho thấy phiên tự đổi cách sau mỗi thẻ.

## Bớt thẻ hỏi thừa (sau đợt 3e)

Chạy đơn thật vẫn ra nhiều thẻ dù thư mục đã được cấp, phần lớn vì đường dẫn có dấu cách nằm trong mã sau `python -c`.

- **Mã `python -c`** (`claude/guard/code.rs`): lấy từng chuỗi trong mã. Mọi đường dẫn tuyệt đối hoặc có `..` đều viết nguyên và nằm trong nơi được ghi (không chứa thư mục chỉ đọc bên trong) thì phần mã không bị xét theo từng từ nữa. Chuỗi ba nháy, `\x`, `\u`, ghép chuỗi đường dẫn, mã có tên hàm xóa, chuyển, chạy chương trình khác, đọc biến môi trường hoặc leo lên thư mục cha: xét như cũ.
- **Từng đoạn lệnh:** lệnh nhiều đoạn (`;`, `&&`, `||`, xuống dòng) được xét từng đoạn. Đoạn đọc thư mục chỉ đọc chỉ được miễn khi các đoạn còn lại cũng chỉ đọc, là mã Python đã xét được, hoặc là việc Teams tại chỗ. Lệnh có gán biến vẫn xét nguyên khối.
- **Biến:** biến gán một lần ở đầu lệnh bằng một đường dẫn tuyệt đối trong nháy được thay giá trị rồi xét, kể cả cho luật từ chối.
- **Việc Teams tại chỗ:** tệp `.exe` của plugin nằm trong thư mục chỉ đọc, lệnh con thuộc `teams_allowed`, mọi đường dẫn khác nằm trong nơi được ghi.
- **Đọc thêm:** `uniq` không có tệp, `sort` chỉ với cờ sắp xếp.
- Câu tự từ chối nhắc thêm "đừng xóa tệp tạm"; subagent nhận câu này qua chính công cụ bị từ chối.

Hạn chế: đường dẫn lấy từ tệp hay ghép lúc chạy thì guard không thấy (đây không phải hộp cát); đường dẫn kiểu `/d/…` viết trong mã Python vẫn hỏi.

Test: `crates/ahw-core/tests/g19_the_hoi.rs` (G19-210 đến G19-217).

## Bớt thẻ lần 2: theo quyết định của PO ngày 24/12/2026

Thay phần "Mã `python -c`" ở mục trên.

- **Mã `python -c`** (`claude/guard/pycode.rs`): hỏi "Lệnh xóa" khi mã gọi hàm xóa thật (`os.remove`, `unlink`, `rmtree`, `send2trash`, `DeleteFile`…); hỏi khi nêu đường dẫn tuyệt đối hoặc `..` ra ngoài mọi thư mục được cấp (chỉ đọc cũng tính là được cấp), tên thư mục chứa khóa, thư mục tạm, thư mục cha của một thư mục được cấp, hoặc đường dẫn bị cắt khúc. Còn lại cho qua. Mã chạy chương trình khác (`subprocess`, `os.system`, `exec`…) xét như cũ.
- **`cd`** vào thư mục được cấp: các đoạn sau xét từ thư mục đó; đã vào thư mục chỉ đọc thì đoạn không chỉ đọc vẫn hỏi.
- **Dạng PowerShell chỉ đọc:** `ForEach-Object { $_ }`, `(Get-Content …).Lines`, chuỗi `@…@` đưa cho `Add-Content`/`Set-Content`. `sed -i` chỉ thay chữ thì phần biểu thức không bị đọc thành đường dẫn.
- **Hai chỗ chặn nhầm:** dấu `\` giữa hai tên trong mã Python không chạy chương trình khác được đọc như dấu đường dẫn; chữ trong mã đó không bị coi là lệnh chạy chương trình.

Hạn chế: đường dẫn ghép lúc chạy (biến môi trường, `chr`, đọc từ tệp) thì không thấy; `subprocess` nhận danh sách đối số thì luật từ chối đọc từng chữ như trước đây.

Test: `g19_the_hoi.rs` (đổi 11 ca và G19-216 theo quyết định), `g19_the_hoi_2.rs` (G19-218 đến G19-226), một dòng của G19-155 bỏ.

## Gửi câu hỏi cho người phụ trách: PO duyệt ngày 25/12/2026 (spec 46a–46d)

Nguyên nhân: phiên đơn không có công cụ gửi câu hỏi; nút trên thẻ câu hỏi mất khi thẻ đóng, tag người check và không thêm trạng thái.

- `donai/tools.rs`: công cụ `gui_cau_hoi` (loại `Question`), đi cùng `Desk::send`. `in_charge` tìm người được tag, dùng chung cho công cụ, nút trên thẻ và mức "gửi người phụ trách"; lỗi thì ghi một dòng vào chat của đơn. Mức đó mà không tìm được người thì câu hỏi về thẻ của PO.
- `donai/teams.rs`: `OrderInfo::in_charge` đọc cột có tên bắt đầu bằng `担当者`; `member` đối chiếu qua lệnh `chat-thanh-vien` của plugin; `with_status` đọc trạng thái ngay trước khi ghi và thêm vào sau. Plugin không phải đổi.
- `donai/settings.rs`: `owner_names`, thêm một ô ở trang Cài đặt.
- Thẻ duyệt gửi hiện ảnh gửi kèm (tới 10 MB) và ghi "Thêm trạng thái".
- Lời dặn phiên nêu công cụ mới.

Test: `g19_phien.rs` (G19-228 đến G19-231), `g19_python.rs` (G19-234), `order_ai/tests.rs` (G19-232), `order_ai/intake_tests.rs` (G19-233). Đổi theo luật mới: danh sách công cụ ở G19-92, cột đổi ở G19-97, người được tag ở G19-98 và G19-105.
