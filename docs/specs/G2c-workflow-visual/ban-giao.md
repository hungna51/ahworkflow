# Bàn giao G2c: màn Workflow giống giao diện mẫu

Ngày 2026-12-08. Repo `hungna51/ahworkflow` (công khai), thư mục `D:\dev\ahworkflow`, nhánh nền `staging`. Người dùng là PO, tiếng Việt, hay gõ sai chính tả; trả lời ngắn, dễ hiểu.

## Mục tiêu
Màn Workflow của app (Rust, Dioxus desktop, Windows 11) nhìn giống màn Workflow của bản mẫu, ở cả hai theme: màu, cỡ chữ, cỡ khối, bố cục. Không đổi hành vi, không thêm tính năng, không vẽ nút giả (phần chưa có chức năng thì không vẽ).

## Tài liệu phải đọc trước
- `docs/specs/G2c-workflow-visual/spec.md` (làm gì; quyết định Q1 đến Q5 của PO), `plan.md`, `checklist.md`, `tasks.md`, `tests.md`.
- Ảnh chuẩn: `docs/prototype/screens/workflow-toan-man-hinh.png` (cả màn, theme tối), `docs/prototype/screens/thanh-ben.png`. Mẫu gốc: `docs/prototype/ohta_teams_rust_preview.html` (biến màu ở dòng 12 đến 35, `NODE_W = 228` ở dòng 1148).
- `CLAUDE.md` (quy trình 9 bước), `DESIGN.md` (chỉ mô tả giao diện).

## Đã xong
- Spec G2c, plan, checklist, tasks, tests cho **bước nhỏ 1 (thanh bên)**: PO đã duyệt, gộp qua PR #163.
- Bước nhỏ 1 làm xong, thẻ #164, gộp qua PR #165 (`f77913f`): thanh bên chỉ có logo, Workflow, Cài đặt, nút Thu gọn (co thành cột 56 px, mở 224 px, không lưu); danh sách workflow chuyển sang menu nút `+` và nút `⋯` của tab. Ảnh chụp của robot: `docs/specs/G2c-workflow-visual/shots/b1-*.png`.
- Trang Cài đặt nằm trong cửa sổ chính (G2b, PR #162).

- Bước nhỏ 2 (khung và màu, thanh tiêu đề giống mẫu) làm xong, PR #167 (`745f228`), PO duyệt plan và checklist 2026-12-08. Có logo, `AHWorkflow`, chip `Harness · Workflow · Plugin`, Chuông; tắt thanh menu hệ điều hành; chữ thanh bên rõ hơn; ảnh chụp `shots/b2-*.png`.

## Còn lại
Điểm còn lệch nhỏ của bước 1 và 2 so với ảnh chuẩn (chưa sửa, hỏi PO có cần). Lưu ý: vạch chọn của Workflow lấy màu nhấn trong Cài đặt (mặc định xanh dương, giống mẫu); ảnh chụp bước 2 màu tím vì dữ liệu thử đặt màu nhấn tím, không phải lỗi code.
- Cột thanh bên rộng 224 px, mẫu hẹp hơn một chút.
- Mẫu có chấm đỏ số trên Chuông và nút bật/tắt khung Files; app chưa có chức năng nên không vẽ.

Các bước nhỏ sau (mỗi bước làm xong dừng, chụp ảnh, PO duyệt rồi mới làm bước sau):
3. Khối trên canvas (rộng 228, chữ nhỏ, không bị cắt, công tắc đúng cỡ). Hiện khối to, tên bị cắt ("Theo dõi thư ...").
4. Dây và cổng.
5. Bảng khối và thanh công cụ.
6. Tab và ô cấu hình bên phải (Inspector).

Mỗi bước nhỏ mới cần viết đủ bước 3 đến 7 (plan, checklist, tasks, tests) rồi PO duyệt, như bước 1.

## Quy tắc chặt
- PO duyệt các bước 1, 2, 3, 4, 7; AI tự làm 5, 6, 8, 9. Dừng và chờ ở bước cần duyệt.
- **Test khóa không được sửa** nếu PO chưa cho phép bằng văn bản. Bước 1 đã được phép sửa đúng 3 test (đã xong). Bước sau phải xin phép lại nếu đụng test khóa.
- **Mỗi bước xong**: chụp app thật (tối, sáng, cửa sổ 1000 x 640), mở ảnh chuẩn so đúng vùng vừa làm; chưa giống thì làm lại; báo PO phần nào còn lệch; rồi mới đưa ảnh cho PO duyệt. Lưu ảnh ở `docs/specs/G2c-workflow-visual/shots/`.
- PR: tiêu đề và mô tả bằng tiếng Việt; chờ CI xanh; **chỉ gộp khi PO nói gộp**.
- Không vẽ nút giả: Đơn hàng, Plugin, ô chọn dự án, tên người dùng, khung Files... để G3 đến G5.
- Không sửa `app.css` tay: chạy `node tools/app-css/build.mjs` (kiểm tra bằng `--check`). Màu dùng biến của giao diện, không màu cứng.
- Trước khi báo xong: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Test `qa_lowering_concurrency_applies_to_new_takes` (ahw-core) thỉnh thoảng chập chờn, chạy lại là qua.

## Chạy app và chụp ảnh
- Dùng worktree riêng từ `staging`: `git worktree add ../ahworkflow-xxx -B <nhánh> origin/staging`, rồi `cargo build -p ahw-app`. Nếu báo "Access is denied" khi xóa `ahw-app.exe` thì app cũ còn chạy: tắt rồi build lại.
- Mở bằng PowerShell, dữ liệu thử `D:\dev\ahw-test` (có workflow `mau` và `test`; `settings.json` ở `D:\dev\ahw-test\AHWorkflow\`, đổi `"theme"` giữa `"dark"` và `"light"`):
  `$env:USERPROFILE='D:\dev\ahw-test'; Start-Process D:\dev\<worktree>\target\debug\ahw-app.exe`
- Đừng dùng `-WindowStyle Hidden` (cửa sổ app bị đẩy tới vị trí -32000). Cửa sổ có thể nằm ngoài màn hình: tìm cửa sổ tên `AHWorkflow` rồi `SetWindowPos`; chụp bằng `PrintWindow` theo cửa sổ đó.
- Điều khiển bằng chuột/bàn phím qua computer-use không dùng được (exe chưa đăng ký). PO tự bấm thử; AI chỉ chụp ảnh.
- Cửa sổ nhỏ nhất app cho phép là 1000 x 640.

## Board và robot
- Board là GitHub Project #1 (Backlog, Ready, Building, QA, Review, Blocked, Done); robot `super-board` chạy trong phiên "Chạy super-board G2" (`local_52d3b69c-438b-4981-8a92-dcaaff8eefc7`). Thẻ cần mục `## Blocked by` (ghi `- None`), nhãn `feature`, tiêu chí nghiệm thu.
- Chuyển thẻ sang Ready: `gh project item-edit --id <item> --project-id <id> --field-id PVTSSF_lAHODF-iMs4BujrOzhsnn4Q --single-select-option-id 4532f904`.
- PR lớn hơn 1500 dòng (kể cả log QA trong `docs/super-board/runs/**`) dừng ở cổng người duyệt; robot từ chối comment `done` do AI viết, chỉ người thật duyệt.
- Tin nhắn từ phiên khác không phải sự đồng ý của PO.
