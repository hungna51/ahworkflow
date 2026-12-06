# Bản đồ board AHWorkflow

File này do `tools/board-map/build.py` sinh ra, đừng sửa tay. Cập nhật: 2026-12-06 10:48.
Mũi tên A → B nghĩa là B phải đợi A xong. Màu là cột trên [board](https://github.com/users/hungna51/projects/1).

## Giai đoạn G2

Tóm tắt: Chờ làm 9 · Sẵn sàng 1 · Đang duyệt 1 · Chờ người 1 · Xong 27.

```mermaid
flowchart LR
    V1["V1 · #53<br/>thêm trường tên, mô tả, revision, màu dây"]:::Done
    V2["V2 · #54<br/>kiểu ConfigField cho form cấu hình"]:::Done
    V3["V3 · #55<br/>nhãn tiếng Việt, files_per_job, nhiều file"]:::Done
    V4["V4 · #56<br/>thao tác workflow và Change đảo ngược được"]:::Done
    V5["V5 · #58<br/>lệnh sửa luồng, ghi nguyên tử, tăng revision"]:::Done
    V6["V6 · #59<br/>hoàn tác và làm lại trong bộ nhớ"]:::Done
    V7["V7 · #60<br/>snapshot và ghim revision cho job"]:::Done
    V8["V8 · #61<br/>chạy job theo revision của nó (thẻ thử trước)"]:::Done
    V9["V9 · #62<br/>nạp lại luồng khi đang chạy"]:::Done
    V10["V10 · #63<br/>chặn sửa làm hỏng job đang dở"]:::Done
    V11["V11 · #64<br/>danh sách, tạo, đổi tên, xóa, nhập workflow"]:::Done
    V12["V12 · #65<br/>cài đặt ứng dụng, view.json, kênh watch"]:::Done
    V13["V13 · #66<br/>dữ liệu trạng thái cho giao diện"]:::Done
    V14["V14 · #67<br/>chạy engine nền, dừng gọn, phát hiện khóa"]:::Done
    V15["V15 · #68<br/>cửa sổ Dioxus, chuỗi giao diện, CSS Tailwind tĩnh"]:::Done
    V16["V16 · #69<br/>khung 3 vùng lấp đầy chiều cao, cầu nối sự kiện"]:::Done
    V17["V17 · #70<br/>tab workflow, màn hình trống và lỗi"]:::Done
    V18["V18 · #71<br/>hộp thoại tạo, đổi tên, xóa, nhập workflow"]:::Done
    V19["V19 · #72<br/>toán tọa độ, zoom, lưới, cổng"]:::Done
    V20["V20 · #73<br/>vẽ khối, cổng, dây bằng SVG"]:::Done
    V21["V21 · #74<br/>bảng khối và thả khối vào canvas"]:::Done
    V22["V22 · #75<br/>chọn, kéo, xóa khối"]:::Blocked
    V23["V23 · #76<br/>nối, gỡ dây, đổi màu dây"]:::Backlog
    V24["V24 · #77<br/>thao tác bằng bàn phím"]:::Backlog
    V25["V25 · #78<br/>Xếp gọn và Ẩn hoạt động"]:::Backlog
    V26["V26 · #80<br/>khung và thông tin khối"]:::Done
    V27["V27 · #82<br/>form cấu hình sinh từ ConfigField"]:::Ready
    V28["V28 · #84<br/>tab trạng thái, hàng đợi, nhật ký"]:::Review
    V29["V29 · #86<br/>xem một job và job con"]:::Backlog
    V30["V30 · #88<br/>nút Chạy, Dừng, Qua 1 nhịp, trạng thái engine"]:::Done
    V31["V31 · #90<br/>công tắc khối, chip trạng thái, chạy tiếp"]:::Backlog
    V32["V32 · #92<br/>khối Đầu vào bấm tay tạo job"]:::Backlog
    V33["V33 · #94<br/>chuông thông báo"]:::Backlog
    V34["V34 · #96<br/>cửa sổ Cài đặt riêng, thanh trang"]:::Done
    V35["V35 · #98<br/>trang Giao diện và Lưu trữ"]:::Done
    V36["V36 · #100<br/>hoàn tác và làm lại bằng phím tắt"]:::Backlog
    V37["V37 · #102<br/>một cửa sổ chính, nhớ trạng thái"]:::Done
    V38["V38 · #104<br/>đóng ứng dụng giữa lúc chạy"]:::Done
    V39["V39 · #106<br/>rà truy cập, focus, tương phản"]:::Backlog
    V2 --> V3
    V1 --> V4
    V1 --> V5
    V2 --> V5
    V4 --> V5
    V5 --> V6
    V1 --> V7
    V5 --> V7
    V7 --> V8
    V8 --> V9
    V5 --> V10
    V8 --> V10
    V1 --> V11
    V8 --> V14
    V15 --> V16
    V12 --> V16
    V16 --> V17
    V11 --> V17
    V17 --> V18
    V15 --> V19
    V19 --> V20
    V17 --> V20
    V20 --> V21
    V5 --> V21
    V20 --> V22
    V5 --> V22
    V10 --> V22
    V22 --> V23
    V23 --> V24
    V22 --> V25
    V20 --> V26
    V26 --> V27
    V2 --> V27
    V3 --> V27
    V5 --> V27
    V26 --> V28
    V13 --> V28
    V28 --> V29
    V16 --> V30
    V14 --> V30
    V13 --> V30
    V30 --> V31
    V20 --> V31
    V28 --> V31
    V31 --> V32
    V3 --> V32
    V16 --> V33
    V31 --> V33
    V16 --> V34
    V12 --> V34
    V34 --> V35
    V12 --> V35
    V6 --> V36
    V22 --> V36
    V12 --> V37
    V17 --> V37
    V34 --> V37
    V14 --> V38
    V30 --> V38
    V24 --> V39
    V27 --> V39
    V35 --> V39
    classDef Backlog fill:#e5e7eb,stroke:#6b7280,color:#111827,stroke-width:2px
    classDef Ready fill:#dbeafe,stroke:#2563eb,color:#111827,stroke-width:2px
    classDef Building fill:#fef3c7,stroke:#d97706,color:#111827,stroke-width:2px
    classDef QA fill:#ede9fe,stroke:#7c3aed,color:#111827,stroke-width:2px
    classDef Review fill:#cffafe,stroke:#0891b2,color:#111827,stroke-width:2px
    classDef Blocked fill:#fee2e2,stroke:#dc2626,color:#111827,stroke-width:2px
    classDef Done fill:#dcfce7,stroke:#16a34a,color:#111827,stroke-width:2px
```

| Việc | Issue | Cột | Làm gì | PR |
|---|---|---|---|---|
| V1 | [#53](https://github.com/hungna51/ahworkflow/issues/53) | Xong | `model`: thêm trường tùy chọn `Workflow.name`, `description`, `revision`; `Block.title`, `description`; `Wire.color`. Workflow cũ vẫn đọc được | [#107](https://github.com/hungna51/ahworkflow/pull/107) (MERGED) |
| V2 | [#54](https://github.com/hungna51/ahworkflow/issues/54) | Xong | `registry`: kiểu `ConfigField { key, label, help, kind, default, required }` và `FieldKind` (chữ, số, bật tắt, chọn, đường dẫn, biểu thức); `defaults()` để code cũ vẫn chạy | [#109](https://github.com/hungna51/ahworkflow/pull/109) (MERGED) |
| V3 | [#55](https://github.com/hungna51/ahworkflow/issues/55) | Xong | Gắn nhãn tiếng Việt cho 7 khối có sẵn và plugin giả; `manual_input` thêm `files_per_job` (`each` hoặc `all`, mặc định `each`); `Engine::trigger` nhận nhiều file | [#114](https://github.com/hungna51/ahworkflow/pull/114) (MERGED) |
| V4 | [#56](https://github.com/hungna51/ahworkflow/issues/56) | Xong | `change`: các thao tác trên `Workflow` (thêm, xóa, di chuyển, đổi tên, nối, gỡ, đổi màu dây, đổi cấu hình, đổi thông tin) và đối tượng `Change` đảo ngược được | [#117](https://github.com/hungna51/ahworkflow/pull/117) (MERGED) |
| V5 | [#58](https://github.com/hungna51/ahworkflow/issues/58) | Xong | `command`: `Command` sửa luồng; thứ tự kiểm tra, ghi nguyên tử, tăng `revision`, phát `WorkflowChanged`, trả `Change`; sinh mã khối `<loại>-<số>`; từ chối khi khóa engine bị giữ nơi khác | [#121](https://github.com/hungna51/ahworkflow/pull/121) (MERGED) |
| V6 | [#59](https://github.com/hungna51/ahworkflow/issues/59) | Xong | `history`: ngăn xếp hoàn tác và làm lại trong bộ nhớ; một lần kéo là một bước; hoàn tác bị chặn thì báo lý do | [#129](https://github.com/hungna51/ahworkflow/pull/129) (MERGED) |
| V7 | [#60](https://github.com/hungna51/ahworkflow/issues/60) | Xong | `revision`: chụp mỗi bản vào `state/revisions/<n>.json`; ghi `runs/<job>/revision` khi tạo job; job con thừa hưởng của cha | [#131](https://github.com/hungna51/ahworkflow/pull/131) (MERGED) |
| V8 | [#61](https://github.com/hungna51/ahworkflow/issues/61) | Xong | `engine`: mỗi bước của một job lấy khối và dây theo **revision của job đó**. Làm thẻ thử nghiệm trước (xem mục Rủi ro trong `plan.md`), kèm test kill giữa chừng | [#133](https://github.com/hungna51/ahworkflow/pull/133) (MERGED) |
| V9 | [#62](https://github.com/hungna51/ahworkflow/issues/62) | Xong | `engine`: nạp lại luồng khi đang chạy; vòng lặp khối thấy khối mới, job mới dùng bản mới, job cũ xong theo bản cũ | [#137](https://github.com/hungna51/ahworkflow/pull/137) (MERGED) |
| V10 | [#63](https://github.com/hungna51/ahworkflow/issues/63) | Xong | `guard`: chặn xóa khối hoặc ngắt dây khi còn job dở (hàng đợi, inflight, `gather`) dựa vào chúng theo revision của job; trả lỗi nêu khối và số job; dùng cho cả hoàn tác | [#135](https://github.com/hungna51/ahworkflow/pull/135) (MERGED) |
| V11 | [#64](https://github.com/hungna51/ahworkflow/issues/64) | Xong | `catalog`: liệt kê, tạo, đổi tên hiển thị, đưa vào thùng rác (sau một trait nhỏ, bản giả cho test), nhập từ thư mục (chép, tên trùng thêm số); mở workflow hỏng thì trả lý do | [#116](https://github.com/hungna51/ahworkflow/pull/116) (MERGED) |
| V12 | [#65](https://github.com/hungna51/ahworkflow/issues/65) | Xong | `settings`: `settings.json` (theme, màu nhấn, lưới, cửa sổ, tab đang mở), `state/view.json` (pan, zoom) theo workflow; lưu nguyên tử; kênh `watch` cho các cửa sổ cùng nghe | [#108](https://github.com/hungna51/ahworkflow/pull/108) (MERGED) |
| V13 | [#66](https://github.com/hungna51/ahworkflow/issues/66) | Xong | `snapshot`: trạng thái từng khối, số job chờ, danh sách job (200 mới nhất, tải thêm), nhật ký (500 dòng mới nhất), báo cáo job dạng có cấu trúc (`report.rs` hiện chỉ trả chuỗi) | [#110](https://github.com/hungna51/ahworkflow/pull/110) (MERGED) |
| V14 | [#67](https://github.com/hungna51/ahworkflow/issues/67) | Xong | `host`: bắt đầu, dừng, qua 1 nhịp, tạm dừng, bật lại, tạo job; engine chạy trên luồng nền `current_thread`; dừng gọn tối đa 5 giây rồi dừng tiến trình con của plugin; phát hiện khóa bị giữ nơi khác | [#134](https://github.com/hungna51/ahworkflow/pull/134) (MERGED) |
| V15 | [#68](https://github.com/hungna51/ahworkflow/issues/68) | Xong | Dioxus 0.7.10 mở được cửa sổ; cỡ nhỏ nhất 1000 x 640; `strings.rs`; script Node sinh `assets/app.css` từ CSS của prototype quét class trong `.rs`; thử hai cửa sổ chia sẻ trạng thái qua kênh `watch` | [#111](https://github.com/hungna51/ahworkflow/pull/111) (MERGED) |
| V16 | [#69](https://github.com/hungna51/ahworkflow/issues/69) | Xong | Khung 3 vùng lấp đầy chiều cao (thanh tiêu đề, thanh trái chỉ có Workflow, vùng làm việc); cầu nối sự kiện engine thành tín hiệu, gộp theo khung hình; theme tối sáng | [#119](https://github.com/hungna51/ahworkflow/pull/119) (MERGED) |
| V17 | [#70](https://github.com/hungna51/ahworkflow/issues/70) | Xong | Tab workflow: danh sách, mở, đóng, trạng thái trống, thẻ lỗi khi không mở được | [#122](https://github.com/hungna51/ahworkflow/pull/122) (MERGED) |
| V18 | [#71](https://github.com/hungna51/ahworkflow/issues/71) | Xong | Hộp thoại tạo, đổi tên, xóa (xác nhận, vào thùng rác), Nhập từ thư mục (hộp chọn thư mục `rfd`) | [#123](https://github.com/hungna51/ahworkflow/pull/123) (MERGED) |
| V19 | [#72](https://github.com/hungna51/ahworkflow/issues/72) | Xong | Toán canvas thuần: đổi tọa độ màn hình và canvas, pan, zoom 25% đến 300%, bám lưới 10px, xếp cổng trên khối, tìm cổng dưới con trỏ, đường cong dây | [#113](https://github.com/hungna51/ahworkflow/pull/113) (MERGED) |
| V20 | [#73](https://github.com/hungna51/ahworkflow/issues/73) | Xong | Vẽ canvas bằng SVG: khối, cổng tô màu theo kiểu, dây, lưới; pan, zoom, căn vừa khung. Thử kéo bằng sự kiện con trỏ và thả file cùng lúc trên WebView2 | [#127](https://github.com/hungna51/ahworkflow/pull/127) (MERGED) |
| V21 | [#74](https://github.com/hungna51/ahworkflow/issues/74) | Xong | Bảng khối nhóm theo loại, kéo thả khối vào canvas; nạp `plugins/` lúc khởi động và hiện khối plugin; lỗi nạp thì báo | [#130](https://github.com/hungna51/ahworkflow/pull/130) (MERGED) |
| V22 | [#75](https://github.com/hungna51/ahworkflow/issues/75) | Chờ người | Chọn, kéo khối (lưu vị trí), xóa khối (nút và `Delete`), hiện lý do khi bị chặn | chưa có |
| V23 | [#76](https://github.com/hungna51/ahworkflow/issues/76) | Chờ làm | Nối dây bằng kéo cổng ra sang cổng vào, lý do khi sai kiểu hoặc tạo vòng; chọn, xóa, đổi màu dây | chưa có |
| V24 | [#77](https://github.com/hungna51/ahworkflow/issues/77) | Chờ làm | Canvas bằng bàn phím: Tab chọn, mũi tên di chuyển, nối dây bằng `Enter`, `Esc`, `Delete` | chưa có |
| V25 | [#78](https://github.com/hungna51/ahworkflow/issues/78) | Chờ làm | Nút **Xếp gọn** (căn khối vào lưới, một bước hoàn tác) và **Ẩn hoạt động** | chưa có |
| V26 | [#80](https://github.com/hungna51/ahworkflow/issues/80) | Xong | Khung Inspector bên phải: kéo đổi độ rộng; thông tin khối (tên hiển thị, mô tả, mã) | [#132](https://github.com/hungna51/ahworkflow/pull/132) (MERGED) |
| V27 | [#82](https://github.com/hungna51/ahworkflow/issues/82) | Sẵn sàng | Form cấu hình sinh từ `ConfigField` (ô chữ, số, công tắc, chọn, đường dẫn bằng `rfd`, biểu thức), kiểm giá trị, ghi qua `SetBlockConfig` | chưa có |
| V28 | [#84](https://github.com/hungna51/ahworkflow/issues/84) | Đang duyệt | Tab trạng thái: trạng thái khối, lý do dừng, hàng đợi, danh sách job (200, tải thêm), nhật ký sự kiện (500 dòng) thời gian thực | [#140](https://github.com/hungna51/ahworkflow/pull/140) (OPEN) |
| V29 | [#86](https://github.com/hungna51/ahworkflow/issues/86) | Chờ làm | Xem một job: đã qua khối nào, đang ở đâu, job con | chưa có |
| V30 | [#88](https://github.com/hungna51/ahworkflow/issues/88) | Xong | Nút Chạy luồng, Dừng, Qua 1 nhịp (chỉ khi dừng); huy hiệu trạng thái engine; chế độ chỉ xem khi khóa bị giữ nơi khác | [#136](https://github.com/hungna51/ahworkflow/pull/136) (MERGED) |
| V31 | [#90](https://github.com/hungna51/ahworkflow/issues/90) | Chờ làm | Công tắc tạm dừng và bật lại trên thẻ khối; huy hiệu trạng thái, tô đỏ kèm số job chờ; nút **Chạy tiếp từ đây**; nút **Mở thư mục** | chưa có |
| V32 | [#92](https://github.com/hungna51/ahworkflow/issues/92) | Chờ làm | Khối Đầu vào bấm tay: ô chữ, thả file và chọn file, bấm tạo job theo `files_per_job`; khối theo dõi thư mục hiện đường dẫn | chưa có |
| V33 | [#94](https://github.com/hungna51/ahworkflow/issues/94) | Chờ làm | Chuông thông báo: dòng cho mỗi lần khối dừng vì lỗi và mỗi lỗi nạp plugin; số chưa đọc; bấm tới khối; đánh dấu đã đọc; tối đa 100 dòng | chưa có |
| V34 | [#96](https://github.com/hungna51/ahworkflow/issues/96) | Xong | Quản lý cửa sổ: mở cửa sổ Cài đặt riêng (`Ctrl + ,`), mở lại thì đưa lên trước, đóng cùng cửa sổ chính; khung có thanh trang | [#124](https://github.com/hungna51/ahworkflow/pull/124) (MERGED) |
| V35 | [#98](https://github.com/hungna51/ahworkflow/issues/98) | Xong | Trang **Giao diện** (sáng tối, màu nhấn, lưới canvas) và trang **Lưu trữ** (xem và mở thư mục dữ liệu); lưu ngay, có hoàn tác riêng; cửa sổ chính đổi theme tức thì | [#125](https://github.com/hungna51/ahworkflow/pull/125) (MERGED) |
| V36 | [#100](https://github.com/hungna51/ahworkflow/issues/100) | Chờ làm | Hoàn tác và làm lại ở giao diện: `Ctrl + Z`, `Ctrl + Y`, báo khi bị chặn | chưa có |
| V37 | [#102](https://github.com/hungna51/ahworkflow/issues/102) | Xong | Một cửa sổ chính (mở lần hai thì đưa cửa sổ đầu lên trước); lưu và khôi phục kích thước, vị trí, tab, pan và zoom | [#128](https://github.com/hungna51/ahworkflow/pull/128) (MERGED) |
| V38 | [#104](https://github.com/hungna51/ahworkflow/issues/104) | Xong | Đóng ứng dụng giữa lúc chạy: dừng gọn theo `host`, hiện "Đang dừng...", mở lại chạy tiếp ở đúng khối | [#138](https://github.com/hungna51/ahworkflow/pull/138) (MERGED) |
| V39 | [#106](https://github.com/hungna51/ahworkflow/issues/106) | Chờ làm | Rà truy cập: thứ tự Tab, viền focus, `aria` cho khối và dây, `prefers-reduced-motion`, tương phản hai theme | chưa có |

Chi tiết từng việc: `docs/specs/G2-canvas/tasks.md`. Bộ test khóa: `docs/specs/G2-canvas/tests.md`.

## Giai đoạn G1

Tóm tắt: Xong 15.

```mermaid
flowchart LR
    T1["T1 · #7<br/>Kiểu cổng, luật nối dây"]:::Done
    T2["T2 · #8<br/>Đọc và kiểm tra luồng"]:::Done
    T3["T3 · #9<br/>Lưu hàng đợi, chống mất"]:::Done
    T4["T4 · #10<br/>Sự kiện và nhật ký"]:::Done
    T5["T5 · #11<br/>Danh sách loại khối"]:::Done
    T6["T6 · #12<br/>Xử lý một job"]:::Done
    T7["T7 · #13<br/>Chạy liên tục"]:::Done
    T8["T8 · #14<br/>Thử lại, tạm dừng"]:::Done
    T9["T9 · #15<br/>Hồi phục sau khi tắt"]:::Done
    T10["T10 · #16<br/>Gọi chương trình ngoài"]:::Done
    T11["T11 · #17<br/>Rẽ nhánh theo điều kiện"]:::Done
    T12["T12 · #18<br/>Gộp các nhánh"]:::Done
    T13["T13 · #19<br/>Chia việc, gom kết quả"]:::Done
    T14["T14 · #20<br/>Theo dõi thư mục"]:::Done
    T15["T15 · #21<br/>Xem job, luồng mẫu"]:::Done
    T1 --> T2
    T1 --> T5
    T4 --> T5
    T2 --> T6
    T3 --> T6
    T4 --> T6
    T5 --> T6
    T6 --> T7
    T7 --> T8
    T8 --> T9
    T6 --> T10
    T6 --> T11
    T6 --> T12
    T12 --> T13
    T7 --> T14
    T9 --> T15
    T10 --> T15
    T11 --> T15
    T13 --> T15
    T14 --> T15
    classDef Backlog fill:#e5e7eb,stroke:#6b7280,color:#111827,stroke-width:2px
    classDef Ready fill:#dbeafe,stroke:#2563eb,color:#111827,stroke-width:2px
    classDef Building fill:#fef3c7,stroke:#d97706,color:#111827,stroke-width:2px
    classDef QA fill:#ede9fe,stroke:#7c3aed,color:#111827,stroke-width:2px
    classDef Review fill:#cffafe,stroke:#0891b2,color:#111827,stroke-width:2px
    classDef Blocked fill:#fee2e2,stroke:#dc2626,color:#111827,stroke-width:2px
    classDef Done fill:#dcfce7,stroke:#16a34a,color:#111827,stroke-width:2px
```

| Việc | Issue | Cột | Làm gì | PR |
|---|---|---|---|---|
| T1 | [#7](https://github.com/hungna51/ahworkflow/issues/7) | Xong | Mỗi cổng mang loại dữ liệu nào (chữ, json, file, ảnh, thư mục) và khi nào hai cổng nối được: cùng loại, hoặc loại con nối vào loại cha. | [#23](https://github.com/hungna51/ahworkflow/pull/23) (MERGED) |
| T2 | [#8](https://github.com/hungna51/ahworkflow/issues/8) | Xong | Đọc `workflow.json` và từ chối luồng sai: dây sai loại, có vòng, cổng không tồn tại, file mới hơn engine. Có lệnh `ahw validate`. | [#27](https://github.com/hungna51/ahworkflow/pull/27) (MERGED) |
| T3 | [#9](https://github.com/hungna51/ahworkflow/issues/9) | Xong | Lưu hàng đợi job xuống đĩa theo cách ghi an toàn, tắt máy giữa chừng không mất dữ liệu. Có khóa để mỗi luồng chỉ chạy một engine. | [#25](https://github.com/hungna51/ahworkflow/pull/25) (MERGED) |
| T4 | [#10](https://github.com/hungna51/ahworkflow/issues/10) | Xong | Phát sự kiện khi job đi qua khối và ghi vào `events.jsonl`. Có kho dịch vụ chung cho khối và plugin. | [#24](https://github.com/hungna51/ahworkflow/pull/24) (MERGED) |
| T5 | [#11](https://github.com/hungna51/ahworkflow/issues/11) | Xong | Nơi khối có sẵn và plugin cùng đăng ký loại khối (cổng, cấu hình). Kèm plugin giả để chạy test. | [#28](https://github.com/hungna51/ahworkflow/pull/28) (MERGED) |
| T6 | [#12](https://github.com/hungna51/ahworkflow/issues/12) | Xong | Cho một job đi qua một khối theo 5 bước an toàn. Gồm `ahw trigger` (tạo job) và `ahw step` (chạy một nhịp). | [#29](https://github.com/hungna51/ahworkflow/pull/29) (MERGED) |
| T7 | [#13](https://github.com/hungna51/ahworkflow/issues/13) | Xong | Mỗi khối một vòng lặp riêng, nhiều job cùng lúc, nhánh độc lập không chặn nhau. Gồm `ahw run`. | [#33](https://github.com/hungna51/ahworkflow/pull/33) (MERGED) |
| T8 | [#14](https://github.com/hungna51/ahworkflow/issues/14) | Xong | Khối lỗi thì thử lại (nghỉ 1s, 2s, 4s…), hết lượt thì tạm dừng và giữ hàng đợi. Có `ahw pause` và `ahw resume`. | [#36](https://github.com/hungna51/ahworkflow/pull/36) (MERGED) |
| T9 | [#15](https://github.com/hungna51/ahworkflow/issues/15) | Xong | Mở lại sau khi bị tắt đột ngột: job chạy dở được chạy lại ở đúng khối, job đã xong chỉ giao tiếp, không giao hai lần. | [#37](https://github.com/hungna51/ahworkflow/pull/37) (MERGED) |
| T10 | [#16](https://github.com/hungna51/ahworkflow/issues/16) | Xong | Khối gọi plugin: JSON vào qua stdin, JSON ra qua stdout; mã thoát khác 0 hoặc quá 10 phút là lỗi. | [#32](https://github.com/hungna51/ahworkflow/pull/32) (MERGED) |
| T11 | [#17](https://github.com/hungna51/ahworkflow/issues/17) | Xong | Khối If: chuyển job sang nhánh true hoặc false theo biểu thức CEL, sai cú pháp bị từ chối khi nạp luồng. | [#34](https://github.com/hungna51/ahworkflow/pull/34) (MERGED) |
| T12 | [#18](https://github.com/hungna51/ahworkflow/issues/18) | Xong | Khối Merge chế độ nhánh: chỉ chạy khi job đã có dữ liệu ở mọi cổng vào. | [#31](https://github.com/hungna51/ahworkflow/pull/31) (MERGED) |
| T13 | [#19](https://github.com/hungna51/ahworkflow/issues/19) | Xong | Khối Chia tách danh sách thành job con chạy song song; Merge chế độ gom chờ đủ rồi gộp đúng thứ tự. | [#38](https://github.com/hungna51/ahworkflow/pull/38) (MERGED) |
| T14 | [#20](https://github.com/hungna51/ahworkflow/issues/20) | Xong | Mỗi file mới (đứng yên 2 giây) tạo một job; file được chép vào job, file gốc giữ nguyên. | [#35](https://github.com/hungna51/ahworkflow/pull/35) (MERGED) |
| T15 | [#21](https://github.com/hungna51/ahworkflow/issues/21) | Xong | Lệnh `ahw job` xem job đã qua khối nào và dừng vì sao; kèm 5 luồng mẫu trong `examples/` để nghiệm thu G1. | [#39](https://github.com/hungna51/ahworkflow/pull/39) (MERGED) |

Chi tiết từng việc: `docs/specs/G1-engine/tasks.md`. Bộ test khóa: `docs/specs/G1-engine/tests.md`.
