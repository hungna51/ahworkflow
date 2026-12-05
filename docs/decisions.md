# Quyết định kiến trúc (2026-12-04)

Chốt qua buổi hỏi đáp trước khi bắt đầu G0. Mã số Q tương ứng câu hỏi trong buổi đó. Muốn đổi một quyết định: sửa ở đây trong cùng PR với thay đổi code, ghi ngày và lý do.

## Sản phẩm

- **Công cụ dùng chung (Q25, Q30).** AHWorkflow điều phối luồng việc cho nhiều loại tác vụ. Đơn hàng OHTA chỉ là một trường hợp dùng. `ahw-core` chỉ biết khái niệm chung: workflow, khối, dây, cổng, job, hàng đợi, workspace. Mọi thứ riêng của OHTA (Đơn hàng, Teams, ZWCAD, DXF) là plugin.
- **v1: một người, một máy, Windows 11, lưu cục bộ (Q5, Q8).**
- **Skill OHTA hiện có sẽ chuyển thành khối sau (Q6).**

## Công nghệ và repo

- **Toàn bộ code bằng Rust (Q2).** Giao diện dùng **Dioxus Desktop** (Q13, Q19): logic Rust, hiển thị HTML/CSS qua WebView2, để dùng lại thiết kế của `docs/prototype/`. egui bị loại vì không đạt độ đẹp như bản web.
- **Cargo workspace hai crate (Q10, Q14).** `ahw-core`: engine, đóng vai Host như Harness, không phụ thuộc giao diện. `ahw-app`: giao diện Dioxus, nhận sự kiện từ core.
- **Repo private `ahworkflow` trên tài khoản của chủ dự án, đặt ở `D:\dev\ahworkflow`**, ngoài OneDrive để tránh lỗi đồng bộ `.git` và `target/` (Q3, Q4, Q12).
- **Ngôn ngữ (Q35).** Code, comment, commit: tiếng Anh. Spec, giao diện, tài liệu: tiếng Việt. Chuỗi giao diện gom một chỗ để thêm tiếng Nhật sau.
- **CI (Q35).** GitHub Actions trên Windows chạy `fmt`, `clippy`, `build`, `test` cho mỗi PR. `main` luôn xanh.

## Quy trình (Q1, Q9, Q11)

- Chia giai đoạn, mỗi giai đoạn kết thúc bằng một thứ chạy được:
  - **G0** khung dự án, spec, CI
  - **G1** engine chạy không cần giao diện
  - **G2** canvas: kéo thả khối, nối dây, chạy từng nhịp, hiện trạng thái tạm dừng
  - **G3** khối Chạy Tool đầy đủ và Duyệt tay
  - **G4** Phòng AI, tab Model và Chi phí
  - **G5** Khung Files, Plugin, Đơn hàng, Trợ lý nổi, Cài đặt
- Mỗi giai đoạn: `docs/specs/<giai-đoạn>/spec.md` (làm gì), `plan.md` (làm thế nào), `tasks.md` (danh sách việc). Chủ dự án duyệt spec và plan trước khi viết code.
- Mỗi việc trong `tasks.md` là một issue, một nhánh, một PR.

## Plugin: kiểu Harness (Q31, Q36)

Học theo "Everything is a Plugin" của DeepSeek Harness (Cordis):

- Một `Context` giữ dịch vụ theo khóa; plugin khai báo dịch vụ nó cần.
- Bus sự kiện có kiểu; mọi đăng ký (khối, dịch vụ, listener) gỡ được khi plugin gỡ.
- Mọi loại khối, kể cả khối có sẵn (If, Merge, Ghi file), đăng ký qua cùng một bộ đăng ký. Lõi không phân biệt khối có sẵn với khối plugin.
- Plugin cài thêm sau: thư mục có `plugin.toml`, chạy thành **tiến trình riêng** (exe, PowerShell, Python, `claude -p`), trao đổi JSON qua stdin/stdout, mã thoát khác 0 là lỗi. WebAssembly để sau.

## Dữ liệu (Q15, Q20, Q21, Q34, Q37, Q38, Q39)

- Thư mục dữ liệu mặc định `%USERPROFILE%\AHWorkflow\` (đổi được trong Cài đặt), chứa `workflows\`, `plugins\`, `settings.json`.
- Mỗi workflow là một thư mục:
  ```
  workflows/<workflow-id>/
    workflow.json                  khối, dây, vị trí, cấu hình, schema_version
    workspaces/<block-id>/<job-id>/  thư mục làm việc của khối cho job đó
    runs/<job-id>/events.jsonl     nhật ký sự kiện, chỉ ghi thêm
  ```
- **Cổng có kiểu, do chính khối quy định.** Kiểu: text, json, file, ảnh, thư mục, và kiểu riêng do plugin khai báo (ví dụ dxf).
- **Nối dây:** chỉ cùng kiểu, hoặc kiểu con vào kiểu cha (ảnh vào file, dxf vào file). Sai kiểu thì không nối được.
- **Lưu trữ:** khối lưu **đầu vào** của mình trong workspace. Đầu ra có dây nối được **di chuyển** sang đầu vào của khối sau; một cổng nối nhiều khối thì chép cho mỗi khối. Đầu ra không có dây nối **giữ lại** ở khối tạo ra nó, không xóa.
- **Điều kiện của If** viết bằng **CEL** (Common Expression Language), kiểm tra cú pháp lúc nạp workflow.
- **Lưu giữ:** G1 không tự xóa workspace hay nhật ký; dọn dẹp theo Cài đặt ở G5.

## Cách chạy (Q16, Q17, Q22 đến Q29)

- Luồng là đồ thị không vòng (DAG). Khối **Chia** (tên cũ `Loop`) tách một danh sách thành **job con** `<job>.<thứ-tự>` chạy song song; **Merge** chế độ gom chờ đủ job con rồi gộp theo thứ tự (chốt 2026-12-04).
- **Dây chuyền chạy liên tục.** Mỗi lần khối Đầu vào kích hoạt (một file, một đơn, một lần bấm) tạo ra một **job** có mã riêng, đi qua các khối.
- **Mỗi khối có hàng đợi đầu vào lưu trên đĩa.** "Qua 1 nhịp" = mỗi khối đang có dữ liệu xử lý đúng một job.
- **Khi khối lỗi:** thử lại theo `retry`; vẫn lỗi thì **cả khối tạm dừng** ("Lỗi, tạm dừng"). Khối phía trước vẫn chạy, job mới xếp hàng chờ ở khối lỗi. Khối phía sau không nhận gì mới. Nhánh không nằm sau khối lỗi chạy bình thường.
- **Merge** giữ phần dữ liệu đã đến và chỉ chạy khi job có đủ dữ liệu từ mọi đầu vào.
- **Bật lại khối** (sau khi sửa) = xử lý tiếp hàng đợi theo thứ tự ("Chạy tiếp từ đây").
- Khối bị tắt bằng công tắc: **tạm dừng, giữ hàng đợi** (giống trạng thái lỗi nhưng do người bấm). Không có "bỏ qua khối" trong G1 (chốt 2026-12-04).
- **Không mất dữ liệu khi tắt ứng dụng.** Job đang chạy dở được chạy lại từ đầu ở khối đó.
- Engine phát sự kiện khi khối tạm dừng. Giao diện (G2) hiện ở chuông thông báo và tô đỏ khối kèm số job chờ.

## Vai trò của AI (chốt 2026-12-05)

AI là **bộ não**; khối AI là **phòng làm việc** của nó. Vào phòng nào, AI được cấp ngữ cảnh, kỹ năng và công cụ cho việc của phòng đó, nên biết mình cần làm gì.

- **Mỗi phòng một tác nhân.** Mỗi khối AI có tác nhân riêng, với skill, ngữ cảnh và công cụ riêng. Chạy song song và tạm dừng từng phòng như mọi khối khác; hàng đợi và lỗi xử lý giống khối thường. Không có một bộ não duy nhất đi qua cả luồng.
- **Skill là thư mục file.** Mỗi skill là một thư mục có `SKILL.md` (kiểu skill của Claude Code), gắn vào phòng bằng cấu hình. Soạn bằng tay, không cần biên dịch lại.
- **Công cụ là plugin của ahw.** Đúng giao thức `plugin.toml` đã có ở G1 (tiến trình riêng, JSON qua stdin/stdout, mã thoát khác 0 là lỗi). Một công cụ viết một lần, dùng được ở khối thường lẫn phòng AI. Chưa hỗ trợ MCP; xét lại ở G4 nếu cần.
- **AI chỉ đề xuất khi sửa workflow.** Trợ lý nổi (G5) và các tác nhân có thể đề xuất thêm khối, nối dây, sửa cấu hình. Thay đổi chỉ có hiệu lực sau khi người xem và duyệt. Muốn vậy, sửa workflow phải đi qua một thao tác có thể xem trước (diff) và hoàn tác, làm ở G5.
- **Hệ quả cho G2.** Bảng cấu hình khối trên canvas sinh từ mô tả cấu hình trong bộ đăng ký khối, không cứng theo từng loại khối, để G4 thêm các mục skill, ngữ cảnh, công cụ mà không phải làm lại giao diện.

## Cài đặt (chốt 2026-12-05)

Thay cho mục 8 của spec gốc (bốn nhóm trong một hộp thoại).

- **Cửa sổ riêng.** Chọn Cài đặt (hoặc `Ctrl + ,`) mở một **cửa sổ riêng**, chạy song song với cửa sổ chính, không chặn công việc đang làm. Mở lần nữa thì đưa cửa sổ đang có lên trước, không mở thêm.
- **Mọi thứ đổi được đều nằm ở đây.** Nguồn lấy dữ liệu và các thông số có thể thay đổi không cố định trong code; chúng được chỉnh trong Cài đặt, **chia thành từng trang** rõ ràng. Danh sách trang chốt ở spec của giai đoạn làm chúng (G5), dự kiến: Giao diện, Ngôn ngữ và định dạng, Nguồn dữ liệu, Lưu trữ và lưu giữ, Model và API (từ G4), Plugin.
- **Mỗi plugin có trang cài đặt riêng.** Cài đặt của plugin không trộn vào phần cài đặt chung của phần mềm. Mỗi plugin một trang riêng trong mục Plugin; giá trị lưu trong thư mục của chính plugin (`plugins/<plugin>/settings.json`), không lưu vào `settings.json` của phần mềm. Gỡ plugin thì mất cài đặt của nó, không để lại gì trong phần chung.
- **Plugin khai báo, app tự vẽ.** `plugin.toml` mô tả các mục cài đặt (tên, kiểu: chữ, số, bật/tắt, chọn, thư mục, khóa bí mật, giá trị mặc định). App vẽ thành một trang cùng kiểu dáng với Cài đặt, nên plugin viết bằng ngôn ngữ nào cũng có trang cài đặt mà không phải tự làm giao diện. Giao thức đọc `plugin.toml` ở G1 chưa có phần này; thêm vào không phá plugin cũ (plugin không khai báo thì không có trang). Plugin tự mở cửa sổ cài đặt riêng chưa làm; xét lại khi có plugin cần.
- **Lưu ngay khi sửa.** Đổi là có hiệu lực, có nút hoàn tác. Mục nguy hiểm (đường dẫn thư mục dữ liệu, khóa API) hỏi xác nhận. Mục kiểu khóa bí mật được che khi hiện; nơi lưu chốt khi làm G5.
- **Hệ quả cho G2.** Giao diện cần hỗ trợ nhiều cửa sổ ngay từ khung ứng dụng. G2 chỉ cần dựng được cửa sổ Cài đặt riêng với thanh trang và một vài trang rỗng; nội dung từng trang làm theo giai đoạn của tính năng tương ứng.

## Khối có trong G1 (Q33)

Đầu vào (bấm tay, theo dõi thư mục), Chạy Tool (khối tiến trình theo giao thức plugin), Điều phối (If, Merge, Chia), Đầu ra (ghi file). Cron, Duyệt tay, Phòng AI để sau.
