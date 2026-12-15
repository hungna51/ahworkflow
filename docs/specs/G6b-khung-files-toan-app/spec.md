# G6b: Khung Files toàn app, đa tab (bước 1)

Trạng thái: **bước 1 và 2 xong, PO duyệt trong chat (2026-12-15)**. PO đồng ý cả 6 đề xuất ở mục "Câu hỏi cho PO". Plan: `plan.md`. Checklist: `checklist.md`. Chưa có test.
Nguồn: buổi hỏi đáp với PO ngày 15/12/2026; `docs/spec/AHWorkflow_Spec.md` mục 4 "Khung Files Đa Tab Kiểu DeepSeek"; mẫu `docs/prototype/ohta_teams_rust_preview.html` (`renderRightDock`, `renderFilesListHtml`, `#btn-toggle-tree`). Khi mẫu và app DeepSeek Harness khác nhau thì lấy mẫu.
Nối tiếp G5c (khung Files trong workflow, test FL-11 đến FL-20) và commit cd5d24a (phần nhìn của khung Files theo mẫu).

## Mục tiêu

Files thôi là một tab nằm trong khung "Hoạt động module" của một workflow. Nó thành một **khung riêng của cả app**, mở bằng một nút trên thanh tiêu đề, dùng được ở mọi trang, và mở được **nhiều file cùng lúc, mỗi file một tab**.

Hai phần tách hẳn nhau:
- **Hoạt động module:** ở trong trang Workflow, chỉ nói về module đang chọn.
- **Files:** của cả app, không gắn với workflow nào.

## Hiện trạng (đọc từ code, `staging` 2179747 cộng cd5d24a và 5e5ee0d)

- Cột phải của canvas có hàng tab `Hoạt động module | Files` (`dock.rs`, `settings::Dock`). Chọn tab nào được nhớ theo từng workflow trong `view.json` (`View.dock`, `View.files_split`).
- `FilesDock` chỉ dựng được khi có `WorkflowDir` trong ngữ cảnh; không có thì hiện "Chưa mở workflow nào."
- Hai gốc cố định: thư mục workflow đang mở và thư mục dữ liệu app (`RootKind`).
- Mỗi lúc chỉ xem được một file. Không chia đôi thì phần xem nhanh thay chỗ cây, có nút "Quay lại cây".
- Cây mở tại chỗ, đọc từng thư mục khi mở lần đầu, tối đa 500 mục mỗi thư mục; xem nhanh tối đa 1 MiB, CSV 200 hàng 50 cột; liên kết trỏ ra ngoài gốc không mở được (`ahw-core/src/files.rs`).
- Nút "Xem trong khung Files" ở tab trạng thái của module gửi `FilesRequest`; canvas tự chuyển cột phải sang tab Files.
- Hộp chọn thư mục của Windows đã có sẵn (`dialogs.rs`, `rfd`).
- Thanh tiêu đề (`shell.rs`) có chuông và ba nút cửa sổ; chưa có nút mở khung phải.

## Phạm vi

### A. Khung phải toàn app

1. Thanh tiêu đề có nút **Mở / Ẩn khung Files**, đặt trước chuông, hình bảng có dải bên phải như mẫu: khung đang mở thì dải tô đặc, đang ẩn thì chỉ có viền. Nút có tên truy cập và `aria-pressed`.
2. Khung Files nằm sát mép phải của vùng nội dung, bên dưới thanh tiêu đề, ở **mọi trang**: Workflow, tab của plugin, Trợ lý, Cài đặt và các trang con.
3. Rộng cố định **360 px**. Lần đầu chạy khung **đóng**.
4. Cửa sổ hẹp hơn **640 px**: khung phủ kín vùng nội dung (thanh tiêu đề và thanh bên vẫn thấy). Đóng bằng chính nút ở điều 1.
5. Đổi trang, đổi workflow, đổi plugin: khung giữ nguyên trạng thái mở, các tab và tab đang chọn.

### B. Tách khỏi Hoạt động module

6. Cột phải của canvas chỉ còn nội dung Hoạt động module. Bỏ hàng tab `Hoạt động module | Files`; tiêu đề "Hoạt động module" hiện như tiêu đề thường.
7. `view.json` cũ có `dock: files` hoặc `files_split` vẫn đọc được; hai trường đó không còn tác dụng.
8. Nút "Xem trong khung Files" ở tab trạng thái của module: mở khung Files nếu đang ẩn, rồi mở đúng file hoặc thư mục đó (file thì thành một tab file; thư mục thì tab Files mở cây tới đó). Module chưa có dữ liệu thì khung Files hiện dòng "Module này chưa có dữ liệu" như hiện nay.

### C. Hàng tab của khung Files

9. Hàng tab: `Files | <file> × | <file> × | +`. Tab **Files** luôn đứng đầu, có hình thư mục vàng, **không đóng được**. Mỗi tab file có huy hiệu loại file, tên file (cắt bằng dấu ba chấm khi dài) và nút × có tên "Đóng tab <tên file>".
10. Bấm một file trong cây: mở tab mới cho file đó và chuyển sang nó. File đã có tab thì chỉ chuyển sang tab đó. Một file được nhận ra bằng đường dẫn đầy đủ.
11. Đóng tab đang chọn: chuyển sang tab ngay bên trái.
12. Nhiều tab quá chiều rộng: hàng tab cuộn ngang, nút `+` luôn thấy.
13. Hai file trùng tên ở hai thư mục: `title` của tab là đường dẫn đầy đủ.
14. Bàn phím: hàng tab là một `tablist`, một điểm dừng Tab, mũi tên trái phải đổi tab, nút × tới được bằng Tab.

### D. Nội dung từng loại tab

15. **Tab Files:** thanh trên có đường dẫn gốc đang chọn (phần cuối in đậm), nút Làm mới, nút Chia đôi, ô chọn gốc. Bên dưới là cây thư mục. Cây giữ nguyên hành vi hiện có: mở tại chỗ, phím mũi tên, giới hạn 500 mục, dòng "còn N mục".
16. **Tab file:** thanh trên có đường dẫn file (tên file in đậm), nút Tải lại, nút thư mục vàng. Nút thư mục vàng chuyển về tab Files và mở cây tới thư mục chứa file đó. Bên dưới là phần xem nhanh với đúng các loại và giới hạn hiện có (chữ, JSON, bảng CSV, ảnh, "không xem nhanh được" kèm nút mở bằng ứng dụng mặc định).
17. **Chia đôi** bật: tab Files và tab file đều hiện cây bên trái, nội dung bên phải. Ở tab Files, bên phải là file của tab file dùng gần nhất, chưa có thì hiện "Chọn một file để xem nhanh." Cửa sổ hẹp thì cây ở trên, nội dung ở dưới như hiện nay.
18. Bỏ chế độ cũ "xem nhanh thay chỗ cây" và nút "Quay lại cây": tab file thay cho nó.
19. File của một tab bị xóa hoặc không đọc được nữa: tab hiện thẻ lỗi (như FL-14 hiện nay), không tự đóng khi app đang chạy.

### E. Nút `+`

20. Bấm `+` mở danh sách "Mở nhanh": tối đa **8** file mở gần đây nhất mà hiện không có tab, mới nhất ở trên, mỗi dòng có huy hiệu và đường dẫn tính từ gốc.
21. Chưa có file gần đây nào: liệt kê tối đa 8 file nằm ngay ở gốc đang chọn. Gốc đó cũng không có file: hiện "Chưa có file nào để mở nhanh."
22. Chọn một dòng thì mở tab như điều 10. Bấm ra ngoài hoặc phím Esc thì đóng danh sách.
23. App nhớ tối đa 20 file gần đây. File không còn trên đĩa thì không hiện trong danh sách.

### F. Gốc thư mục

24. Ô chọn gốc gồm, theo thứ tự:
    - **Dữ liệu app**: luôn có;
    - **Workflow: <tên>**: khi đang ở trang Workflow và có workflow đang mở;
    - **Plugin: <tên>**: khi đang ở một tab của plugin; là thư mục cài của plugin đó;
    - các **thư mục người dùng tự thêm**, hiện bằng tên thư mục, `title` là đường dẫn đầy đủ;
    - mục **Thêm thư mục…** ở cuối.
25. "Thêm thư mục…" mở hộp chọn thư mục của Windows. Chọn xong thì thư mục thành một gốc mới và được chọn ngay. Hủy hộp thoại thì không đổi gì. Thêm một thư mục đã có thì chỉ chọn nó, không thêm trùng.
26. Khi gốc đang chọn là thư mục tự thêm, cạnh ô chọn có nút **Bỏ gốc này**. Nút chỉ gỡ thư mục khỏi danh sách, không xóa gì trên đĩa. Bỏ xong: các tab file thuộc gốc đó đóng lại, gốc đang chọn về "Dữ liệu app".
27. Gốc Workflow và gốc Plugin đi theo trang đang xem. Đang chọn gốc Workflow mà chuyển sang workflow khác thì cây đổi sang workflow mới; rời trang Workflow thì gốc đang chọn về "Dữ liệu app". Gốc Plugin tương tự. Các tab file đã mở **không** đóng khi gốc của chúng rời danh sách: file vẫn đọc được.
28. Một gốc tự thêm không còn trên đĩa: vẫn nằm trong danh sách, chọn vào thì cây hiện dòng lỗi và vẫn bỏ được gốc đó.

### G. Chỉ đọc và giới hạn an toàn

29. Khung Files **chỉ đọc**: không có sửa, đổi tên, xóa, tạo, kéo thả file. Việc duy nhất ra ngoài app là "Mở bằng ứng dụng mặc định".
30. Giữ mọi giới hạn hiện có cho mọi gốc: liên kết trỏ ra ngoài gốc không mở được, đường dẫn chỉ gồm tên thường, 500 mục mỗi thư mục, xem nhanh 1 MiB, ảnh quá lớn không nạp.
31. Thêm một gốc **không** cho Trợ lý, Phòng AI, công cụ hay plugin thêm quyền đọc nào. Chỉ khung Files đọc thư mục đó, và chỉ khi người dùng mở.
32. Nội dung file không được ghi vào nhật ký, không gửi đi đâu.

### H. Nhớ trạng thái

33. App nhớ, chung cho cả app, trong thư mục dữ liệu app: khung mở hay đóng; danh sách tab file và tab đang chọn; Chia đôi; các gốc tự thêm; gốc đang chọn nếu là "Dữ liệu app" hoặc gốc tự thêm; danh sách 20 file gần đây.
34. Mở lại app: tab của file không còn trên đĩa được bỏ đi không báo lỗi. Tab đang chọn bị bỏ thì chọn tab Files.
35. File trạng thái hỏng hoặc không đọc được: app vẫn chạy, khung Files về mặc định (đóng, chỉ tab Files, không gốc tự thêm), và ghi một dòng cảnh báo vào log của app.

### I. Giao diện và trợ năng

36. Hình dáng theo mẫu và theo cd5d24a: thanh đường dẫn, nút biểu tượng 24 px, dòng cây có hình thư mục và huy hiệu. Màu huy hiệu **đúng mã màu của mẫu** (MD và `>_` xanh dương `#2563eb`, CSV xanh lá `#16a34a`, JS cam `#d97706`, DXF tím `#7c3aed`, thư mục vàng `#f59e0b`), chữ huy hiệu trắng. Mọi màu khác vẫn lấy từ biến theme.
37. Mọi nút mới có tên truy cập, tới được bằng bàn phím, có vòng focus. Hai theme tối và sáng. Kiểm ở 1400 x 850, 1000 x 640 và 375 x 700.
38. Mọi chữ mới nằm trong `strings.rs`, dùng chữ "module", không dùng "khối".

## Tiêu chí nghiệm thu

- N1. Ở trang Cài đặt, không mở workflow nào: bấm nút trên thanh tiêu đề, khung Files mở, gốc "Dữ liệu app", cây đọc được.
- N2. Ở trang Workflow: cột Hoạt động module không còn hàng tab và không còn Files bên trong. Khung Files mở cạnh nó.
- N3. Mở ba file: có ba tab, bấm lại file thứ nhất không sinh tab thứ tư. Đóng tab giữa: tab bên trái được chọn. Tab Files không có nút ×.
- N4. Chia đôi bật: cả tab Files và tab file đều hiện cây và nội dung.
- N5. Nút `+`: sau khi đóng hai tab, danh sách có đúng hai file đó, mới đóng ở trên; chọn một dòng thì mở lại tab.
- N6. Thêm một thư mục ngoài app làm gốc: cây đọc được, mở được file trong đó. Bỏ gốc: tab của nó đóng, thư mục trên đĩa còn nguyên.
- N7. Tắt và mở lại app: khung, các tab, tab đang chọn, Chia đôi, gốc tự thêm đều như trước. Xóa một file đang có tab rồi mở lại app: tab đó mất, không có lỗi.
- N8. "Xem trong khung Files" ở một module có dữ liệu: khung mở và có tab của file đó. Ở module chưa có dữ liệu: dòng "Module này chưa có dữ liệu".
- N9. Ở tab của một plugin: ô chọn gốc có "Plugin: <tên>", chọn vào thì thấy thư mục của plugin.
- N10. Cửa sổ 375 x 700: khung phủ vùng nội dung, mọi nút bấm được, không có thanh cuộn ngang của cả trang.
- N11. Không tìm thấy nút hay lệnh nào sửa, đổi tên, xóa file trong khung Files.
- N12. Liên kết trỏ ra ngoài một gốc tự thêm không mở được.
- N13. `cargo test --workspace`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `node tools/app-css/build.mjs --check` đều sạch.

## Test khóa bị đụng

Liệt kê từng test ở bước 7. Nhóm chắc chắn phải viết lại, vì hành vi chúng khóa đã đổi theo spec này:

| Nhóm | Đang khóa | Vì sao đổi |
|------|-----------|-----------|
| FL-11 (`fl11_view.rs`) | `View` có `dock` và `files_split` | **Không đổi**: plan giữ hai trường trong struct, app chỉ thôi dùng |
| FL-12 (`dock.rs`, 5 test) | Hàng tab `Hoạt động | Files` trong canvas | Điều 6: bỏ hàng tab |
| FL-13 | Không có workflow thì "Chưa mở workflow nào." | Điều 2: Files chạy không cần workflow |
| FL-15 | Danh sách control được phép | Thêm tab, `+`, chọn và bỏ gốc; vẫn cấm sửa, đổi tên, xóa |
| FL-17 | Nút "Xem trong khung Files" | Điều 8: mở khung toàn app |
| Test chia đôi và "Quay lại cây" | Xem nhanh thay chỗ cây | Điều 17, 18 |
| FL-19 | Thứ tự Tab trong khung | Thêm hàng tab |
| FL-20 | Cấm mọi mã màu cứng | Điều 36: cho đúng 5 mã màu của mẫu, cấm mã khác |

## Ngoài phạm vi

Màn Start khi đóng hết tab. Tab Terminal, Browser, Trợ lý trong khung. Tìm file theo tên. Xem Markdown định dạng và nút đổi chế độ Markdown / Mã nguồn. Số dòng ở phần xem code. Phóng to khung chiếm vùng giữa. Kéo đổi độ rộng. Đi vào trong thư mục kiểu mẫu (giữ cây mở tại chỗ). Sửa, đổi tên, xóa, tạo file. Ghim file vào nút `+`. Cho Trợ lý hoặc plugin đọc các gốc tự thêm.

## Câu hỏi cho PO (bước 2, đã chốt: lấy đề xuất ở cả 6 câu)

Mỗi câu đã có đề xuất; trả lời "đồng ý" là lấy đề xuất.

- **Q1. Cửa sổ vừa (640 đến 1279 px) ở trang Workflow.** Thanh bên, canvas, cột Hoạt động module và khung Files 360 px không đủ chỗ đứng cạnh nhau: ở 1000 px canvas chỉ còn khoảng 130 px. Đề xuất: từ 1280 px trở lên thì đứng cạnh nhau; từ 640 đến 1279 px khung Files **đè lên cột Hoạt động module** (cột đó bị che khi Files mở, canvas giữ nguyên); dưới 640 px phủ kín như điều 4.
- **Q2. Plugin yêu cầu "Xem trong Files".** Việc này cần thêm một lệnh vào giao thức plugin. Đề xuất: để đợt sau. Đợt này plugin dùng Files qua gốc "Plugin: <tên>" và các gốc tự thêm.
- **Q3. Tab của file thuộc workflow đã đóng** vẫn giữ và vẫn đọc được (điều 27). Đề xuất: đồng ý, vì đóng workflow không xóa file.
- **Q4. Phím tắt.** Mẫu ghi `Ctrl + P` cho "Workspace files" ở màn Start, mà màn Start ngoài phạm vi. Đề xuất: đợt này không thêm phím tắt mở khung, chỉ có nút trên thanh tiêu đề.
- **Q5. Chữ huy hiệu màu trắng trên nền cam `#d97706` và xanh lá `#16a34a`** có độ tương phản thấp hơn mức 4,5:1 cho chữ nhỏ. Đề xuất: vẫn theo đúng mẫu, vì huy hiệu chỉ để trang trí (`aria-hidden`), tên file bên cạnh mới là chữ để đọc.
- **Q6. Độ rộng 360 px** Cột Hoạt động module mặc định cũng 360 px và kéo đổi được (`Settings.inspector_width`). Đề xuất: khung Files cố định 360 px.

## Bổ sung ngày 15/12/2026 (PO yêu cầu trong chat sau khi xem mẫu)

PO chốt: **chia đôi xếp dọc** (cây trên, file dưới), thay cho "cây bên trái, nội dung bên phải" ở điều 17. PO yêu cầu thêm hai việc trước đây nằm ở "Ngoài phạm vi":

39. **Phóng to.** Cạnh nút `+` có nút Phóng to. Bấm thì khung Files chiếm trọn vùng nội dung, tới sát thanh điều hướng bên trái; thanh tiêu đề và thanh điều hướng vẫn thấy. Bấm lần nữa (Thu nhỏ) thì khung về độ rộng trước đó. Trang bị che không mất trạng thái.
40. **Kéo đổi độ rộng.** Mép trái của khung có thanh kéo. Kéo được từ 280 px tới sát thanh điều hướng bên trái. Thanh kéo dùng được bằng bàn phím (mũi tên trái, phải). Đang phóng to thì không có thanh kéo.
41. App nhớ độ rộng và trạng thái phóng to cùng chỗ với các trạng thái khác của khung (điều 33). Điều 3 đổi thành: rộng **mặc định** 360 px.

Tiêu chí thêm:
- N14. Bấm Phóng to: vùng nội dung ẩn, khung rộng tới thanh điều hướng. Bấm Thu nhỏ: về như cũ.
- N15. Kéo mép trái: khung rộng ra, hẹp lại; không hẹp hơn 280 px; tắt mở lại app thì độ rộng còn nguyên.
