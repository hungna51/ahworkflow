# G2: Canvas, kéo thả khối, chạy từng nhịp

Trạng thái: **bước 4 xong** (spec duyệt 2026-12-05; plan và checklist A1 đến A14 duyệt 2026-12-05). Tiếp theo: `tasks.md` (bước 5, 6), `tests.md` (bước 7).
Nguồn: `docs/decisions.md` (mục Cài đặt, Trợ lý nổi), `docs/spec/AHWorkflow_Spec.md` mục 1 và 2, `docs/prototype/ohta_teams_rust_preview.html` (view workflow), `docs/specs/G1-engine/`. Tài liệu này nói G2 **làm gì**, không nói làm thế nào.

## Mục tiêu

Sau G2, mở ứng dụng, thấy các workflow, dựng một dây chuyền bằng chuột (thêm khối, kéo dây, chỉnh cấu hình), bấm chạy hoặc qua một nhịp, và nhìn thấy job đi qua từng khối, khối nào dừng vì sao, rồi bật lại. Mọi thứ bằng giao diện đẹp như bản prototype. Engine G1 giữ nguyên hành vi; G2 thêm lớp lệnh chung để giao diện (và sau này Trợ lý) điều khiển nó.

## Ngoài phạm vi G2

Khối Cron và Duyệt tay (G3). Phòng AI, tab Model và Chi phí (G4). Khung Files, Plugin cài từ kho, Đơn hàng, Trợ lý nổi, bản nháp và gộp tự động, tự dọn dữ liệu cũ (G5). Tab Quản lý của workflow. Tiếng Nhật. Nhiều người dùng.

## Phụ thuộc đã chốt từ buổi hỏi đáp 2026-12-05

Những việc sau thuộc về G2 vì giao diện và Trợ lý (G5) cùng dựa vào chúng:
- **Lớp lệnh chung** trong `ahw-core`: mọi thao tác (sửa luồng, chạy, tạm dừng, bật lại, cài đặt) đi qua đây; giao diện gọi lớp này.
- **Đối tượng thay đổi** đảo ngược được cho mỗi lệnh sửa luồng, và **số phiên bản** cho luồng, để hoàn tác và để gộp ở G5.
- **Engine nạp lại luồng giữa hai job**: job mới dùng bản mới, job đang chạy xong theo bản cũ. Thay đổi làm hỏng cấu trúc (ví dụ xóa khối đang có job chờ) bị chặn.
- **Khung nhiều cửa sổ**, với cửa sổ Cài đặt riêng.

## Câu chuyện người dùng

1. **Mở ứng dụng.** Thấy khung 3 vùng: thanh tiêu đề (logo, chuông thông báo), thanh trái, vùng làm việc. Khung Files bên phải để G5. Có chế độ tối (mặc định) và sáng; cả hai đủ tương phản. Thanh trái chỉ có mục **Workflow**; Đơn hàng và Plugin hiện khi giai đoạn của chúng xong.
2. **Nhiều workflow, mỗi cái một tab.** Mở, tạo mới, đổi tên, xóa workflow trong thư mục dữ liệu `%USERPROFILE%\AHWorkflow\workflows\`. Xóa hỏi xác nhận rồi chuyển cả thư mục workflow (hàng đợi, dữ liệu job) vào Thùng rác Windows, không xóa hẳn. Đổi tên là đổi **tên hiển thị** (`name`); tên thư mục không đổi, vì đổi sẽ làm lệch hàng đợi và dữ liệu đang có.
3. **Xem sơ đồ.** Canvas hiện khối, cổng, dây và vị trí đọc từ `workflow.json`. Kéo nền để pan, phóng to thu nhỏ, căn vừa khung, lưới 10px để căn khối. Có nút **Xếp gọn** (căn mọi khối vào lưới, một bước hoàn tác) và **Ẩn hoạt động** (ẩn Inspector). Nút của prototype chưa làm trong G2 (mức kiểm tra M1 đến M5, tab Model và Chi phí, tab Quản lý) không hiện, không có nút giả.
4. **Thêm khối.** Kéo khối từ bảng khối thả vào canvas. Bảng khối liệt kê các loại đã đăng ký ở G1, nhóm theo Đầu vào, Chạy Tool, Điều phối, Đầu ra, mỗi nhóm một màu nhận diện của prototype. Khối của plugin có sẵn trong `plugins/` cũng hiện ở đây (nhóm Chạy Tool): ứng dụng nạp `plugins/` lúc khởi động bằng bộ nạp của G1; plugin nạp lỗi thì báo ở chuông, không chặn ứng dụng. Chưa có màn cài hay gỡ plugin (G5).
5. **Di chuyển khối.** Kéo khối đi nơi khác; vị trí được lưu.
6. **Nối và gỡ dây.** Kéo từ cổng ra sang cổng vào. Cổng tô màu theo kiểu. Chỉ nối được khi hợp luật kiểu của G1; nối sai thì hiện lý do (ví dụ "file không nối được vào ảnh"), không nối. Nối tạo vòng thì bị từ chối kèm các khối trong vòng. Chọn một dây để xóa hoặc đổi màu.
7. **Cấu hình khối.** Bấm một khối để mở Inspector bên phải: sửa tên hiển thị (`title`), mô tả, các mục cấu hình của loại khối đó. Mã khối (`id`) do ứng dụng sinh dạng `<loại>-<số>` và không đổi, vì nó là khóa của hàng đợi và dây. Form của Inspector **sinh từ mô tả cấu hình trong bộ đăng ký**, không cứng theo từng loại khối. Bộ đăng ký ở `ahw-core` được mở rộng: mỗi mục cấu hình có nhãn tiếng Việt, mô tả ngắn, kiểu (chữ, số, bật tắt, chọn, đường dẫn, biểu thức) và giá trị mặc định, để form có ô chọn thư mục, công tắc, kiểm tra giá trị như bản web. Plugin sau này dùng cùng mô tả này. Cổng do loại khối quy định, người dùng không thêm hay xóa cổng.
8. **Bật và tắt khối.** Công tắc ngay trên thẻ khối. Tắt = **tạm dừng, giữ hàng đợi** (như `ahw pause`), không phải bỏ qua khối. Bật lại = xử lý tiếp hàng đợi theo thứ tự.
9. **Chạy.** Nút **Chạy luồng** chạy engine liên tục, **Dừng** dừng gọn, **Qua 1 nhịp** như `ahw step`, chỉ bấm được khi engine **dừng** (`Engine::step` tự giữ khóa engine; khi đang chạy nút mờ kèm chú thích). Khối tạm dừng bị nhịp bỏ qua, giữ nguyên hàng đợi. Trạng thái engine (đang chạy, đã dừng, đang chạy ở nơi khác) luôn nhìn thấy. **Engine chạy ngay trong ứng dụng.** **Dừng gọn** (cả nút Dừng lẫn đóng ứng dụng): đặt cờ dừng, không nhận job mới, hiện "Đang dừng...", chờ job đang chạy tối đa 5 giây; hết hạn thì dừng tiến trình con của plugin và thoát. Job ở lại inflight, hàng đợi còn nguyên, mở lại chạy tiếp ở đúng khối (hành vi G1). Nếu `ahw run` ngoài ứng dụng đang giữ khóa của luồng đó, ứng dụng báo "đang chạy ở nơi khác" và chỉ cho xem, không bấm chạy được.
10. **Cho dữ liệu vào.** Khối Đầu vào bấm tay có ô nhập chữ và chỗ thả file, bấm là tạo job mới (như `ahw trigger`). Thả nhiều file thì tạo bao nhiêu job do **một mục cấu hình của chính khối** quyết định: mỗi file một job, hoặc tất cả file cùng một job. Mặc định mỗi file một job (như khối theo dõi thư mục). Khối theo dõi thư mục hiện đường dẫn đang theo dõi.
11. **Xem tiến trình.** Mỗi khối hiện số job chờ và trạng thái: đang chạy, chờ, tạm dừng vì lỗi, tạm dừng do bạn tắt. Khối tạm dừng vì lỗi tô đỏ kèm số job chờ, và có thông báo ở chuông. Mỗi lần khối tạm dừng vì lỗi (và mỗi lỗi nạp plugin) thêm một dòng ở chuông: workflow, khối, lý do, giờ. Số chưa đọc hiện trên chuông; bấm dòng thì tới khối; có nút Đánh dấu đã đọc. Danh sách chỉ trong bộ nhớ, tối đa 100 dòng, mất khi đóng; trạng thái lỗi thật nằm ở khối và còn khi mở lại.
12. **Khi khối lỗi.** Inspector hiện lý do dừng, job nằm đầu hàng đợi, nhật ký sự kiện của khối theo thời gian thực, và nút **Mở thư mục** (File Explorer) tới workspace của khối. Xem nội dung file ngay trong ứng dụng để khung Files (G5). Có nút **Chạy tiếp từ đây** (như `ahw resume`) sau khi bạn sửa.
13. **Xem một job.** Chọn một job để thấy nó đã qua khối nào, đang ở đâu, các job con (như `ahw job`).
14. **Hoàn tác và làm lại** mọi thay đổi trên workflow (`Ctrl + Z`, `Ctrl + Y`): thêm, xóa, di chuyển, đổi tên, nối, gỡ, đổi màu dây, đổi cấu hình. **Không** gồm chạy, dừng, công tắc khối, tạo job. Một lần kéo là một bước. Hoàn tác bị chặn (ví dụ hoàn tác "thêm khối" khi khối đã có job) thì báo lý do và giữ nguyên. Cài đặt có hoàn tác riêng trong cửa sổ Cài đặt. Lịch sử hoàn tác chỉ trong bộ nhớ.
15. **Sửa khi đang chạy.** Đổi workflow lúc engine đang chạy: job mới dùng bản mới, job đang chạy xong theo bản cũ. Thay đổi làm hỏng cấu trúc (xóa khối đang có job chờ) **bị chặn hẳn**, nêu lý do cùng khối và số job (ví dụ "Khối c còn 3 job chờ"), không có nút bỏ qua; muốn xóa thì chờ job chạy xong. Lệnh hủy job nằm ngoài G2 (giới hạn đã biết: khối giữ job kẹt không xóa được).
16. **Cài đặt là cửa sổ riêng.** `Ctrl + ,` mở cửa sổ Cài đặt chạy song song với cửa sổ chính; mở lần nữa thì đưa cửa sổ cũ lên trước. Có thanh trang bên trái. Đổi là có hiệu lực ngay và có nút hoàn tác. G2 có hai trang: **Giao diện** (sáng tối, màu nhấn, lưới canvas) và **Lưu trữ** (xem và mở thư mục dữ liệu; chưa cho đổi vì đổi phải chuyển dữ liệu, làm ở G5). Các trang khác thêm khi giai đoạn của chúng xong.
17. **Không mất gì khi đóng.** Đóng ứng dụng giữa lúc chạy: hàng đợi, trạng thái tạm dừng và dữ liệu còn nguyên, mở lại chạy tiếp (đúng hành vi G1).
18. **Dùng được bằng bàn phím.** Mọi điều khiển tới được bằng Tab, có viền focus; cửa sổ chính nhỏ nhất là **1000 x 640**; thu tới cỡ đó vẫn không vỡ bố cục. Canvas dùng được bằng bàn phím: Tab chọn khối; mũi tên di chuyển 10px (Shift là 50px); nối dây: chọn cổng ra, `Enter`, mũi tên hoặc Tab sang cổng vào hợp lệ, `Enter` để nối, `Esc` hủy; `Delete` xóa khối hoặc dây đang chọn.
19. **Xóa khối.** Chọn khối rồi bấm `Delete` hoặc nút Xóa ở Inspector; các dây vào và ra khối bị gỡ cùng. **Không xóa** workspace và nhật ký của khối (G1 không tự xóa). Hoàn tác được. Bị chặn theo câu chuyện 15 nếu còn job dở.
20. **Mở lại như cũ.** Chỉ một cửa sổ chính: mở ứng dụng lần hai thì đưa cửa sổ đầu lên trước rồi thoát. Kích thước, vị trí cửa sổ và các tab đang mở lưu trong `settings.json` của ứng dụng; pan và zoom của từng canvas lưu ở `state/view.json` trong workflow (không đưa vào `workflow.json`, để không tạo revision). Mở lại khôi phục.
21. **Màn hình trống và màn hình lỗi.** Chưa có workflow: hiện nút Tạo workflow và Nhập từ thư mục. Canvas trống: gợi ý kéo khối từ bảng khối. Workflow không mở được (hỏng, `schema_version` mới hơn engine, không qua `validate`): tab hiện thẻ lỗi nêu lý do và đường dẫn, kèm nút Mở thư mục; không sửa, không chạy.
22. **Nhập workflow từ thư mục.** Lệnh Nhập từ thư mục: chọn một thư mục có `workflow.json`, ứng dụng **chép** nó vào `workflows/` (không dùng tại chỗ, để `state/` và `workspaces/` không ghi vào repo). Tên trùng thì thêm số. Đây là cách đưa 5 mẫu trong `examples/` vào ứng dụng.

## Tiêu chí nghiệm thu

- Mở được 5 workflow mẫu trong `examples/` bằng ứng dụng, bấm chạy, thấy kết quả đúng với `expected/`, khối lỗi của mẫu `5-broken` tô đỏ và Inspector nêu lý do.
- Dựng lại từ đầu mẫu `1-chain` bằng chuột (thêm khối, nối dây, cấu hình) và chạy ra cùng kết quả.
- Nối sai kiểu và nối tạo vòng bị từ chối với lý do rõ.
- Hoàn tác và làm lại đúng cho mọi loại thay đổi.
- Sửa workflow lúc đang chạy: job mới thấy bản mới, job cũ không bị ngắt (test tự động trong `ahw-core`).
- Lớp lệnh chung có test tự động; giao diện chỉ gọi lớp này, không gọi thẳng engine.
- Cửa sổ Cài đặt mở riêng, mở lại thì đưa lên trước.
- **Bố cục lấp đầy chiều cao cửa sổ.** Canvas và Inspector kéo giãn tới đáy vùng làm việc ở mọi cỡ cửa sổ từ 1000 x 640 trở lên; không để vùng trống lớn bên dưới như prototype hiện tại (chủ dự án góp ý 2026-12-05). Phần có nội dung dài (nhật ký, danh sách job) cuộn bên trong khung của nó, không đẩy trang.
- Chạy thử ở cả hai theme (tối, sáng) và cửa sổ 1000 x 640, theo `AGENTS.md` bước 9.
- **Giới hạn.** Kéo mượt (từ 30 khung hình/giây) với 100 khối và 200 dây. Danh sách job hiện 200 job mới nhất, có nút tải thêm. Nhật ký hiện 500 dòng mới nhất. Zoom từ 25% đến 300%.
- Hai tiêu chí (dựng lại `1-chain` bằng chuột; nối sai kiểu bị từ chối) kiểm bằng tay ở bước 9 và ghi bằng chứng (ảnh chụp, log) vào `converge.md`; phần lệnh, kiểu, vòng bên dưới có test tự động ở `ahw-core`.
- CI xanh.

## Câu hỏi đã chốt (bước 2, 2026-12-05)

| # | Câu hỏi | Chốt |
|---|---------|------|
| 1 | Engine chạy ở đâu, đóng ứng dụng thì sao | Trong ứng dụng; đóng thì dừng gọn. Không chạy nền, không khay hệ thống. `ahw run` ngoài ứng dụng giữ khóa thì ứng dụng chỉ xem |
| 2 | Thanh trái hiện mục nào | Chỉ Workflow |
| 3 | Inspector cho xem gì về job | Trạng thái, hàng đợi, lý do dừng, nhật ký, danh sách job, nút mở thư mục. Chưa xem nội dung file trong app |
| 4 | Trang Cài đặt trong G2 | Giao diện và Lưu trữ (Lưu trữ chỉ xem, chưa đổi được) |
| 5 | Thả nhiều file vào khối Đầu vào bấm tay | Do mục cấu hình của khối quyết định. Mặc định mỗi file một job (mặc định này do robot đặt, chưa hỏi) |
| 6 | Xóa workflow | Hỏi xác nhận rồi chuyển vào Thùng rác Windows |
| 7 | Form cấu hình khối | Có nhãn tiếng Việt và kiểu ô nhập đúng; mở rộng bộ đăng ký ở `ahw-core` |
| 8 | Cửa sổ chính nhỏ nhất | 1000 x 640 |

Chưa hỏi, robot đặt theo quyết định đã có (sửa nếu sai): sửa workflow được **lưu ngay**, không có nút Lưu (giống Cài đặt); hoàn tác và làm lại thay cho nút Lưu.

## Chốt ở bước 4 (checklist A1 đến A14, duyệt 2026-12-05)

Cả 14 đề xuất được đồng ý và đã ghi vào các câu chuyện bên trên:

| # | Chốt | Ở đâu |
|---|------|-------|
| A1 | Xóa khối, không xóa dữ liệu của khối | Câu chuyện 19 |
| A2 | Thay đổi làm hỏng cấu trúc: chặn hẳn, không hỏi | Câu chuyện 15 |
| A3 | Màn hình trống và lỗi | Câu chuyện 21 |
| A4 | Nhập workflow từ thư mục (chép) | Câu chuyện 22 |
| A5 | Dừng gọn: chờ tối đa 5 giây | Câu chuyện 9 |
| A6 | Phạm vi hoàn tác | Câu chuyện 14 |
| A7 | Thao tác canvas bằng bàn phím | Câu chuyện 18 |
| A8 | Giới hạn và hiệu năng | Tiêu chí nghiệm thu |
| A9 | Khối của plugin đã cài hiện ở bảng khối | Câu chuyện 4 |
| A10 | Một cửa sổ chính, nhớ trạng thái | Câu chuyện 20 |
| A11 | Chuông thông báo | Câu chuyện 11 |
| A12 | Mã khối cố định, đổi tên hiển thị | Câu chuyện 2 và 7 |
| A13 | Qua 1 nhịp chỉ khi engine dừng | Câu chuyện 9 |
| A14 | Xếp gọn và Ẩn hoạt động vào G2; phần còn lại của prototype ra ngoài | Câu chuyện 3 |
