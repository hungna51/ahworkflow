# G2: Kế hoạch (bước 3)

Trạng thái: **bước 3 xong, tech lead đã chốt cả 4 điểm ở mục 8 (2026-12-05)**. Tiếp theo: `checklist.md` (bước 4, QA duyệt).
Cách làm cho `spec.md` (đã duyệt 2026-12-05). Số phiên bản thư viện tra trên crates.io ngày 2026-12-05.

## 1. Nguyên tắc

- **Giao diện mỏng, logic ở `ahw-core`.** Mọi thao tác lên workflow và engine đi qua một lớp lệnh trong `ahw-core`. `ahw-app` chỉ gọi lớp lệnh và vẽ kết quả. Nhờ vậy test được bằng `cargo test`, và Trợ lý (G5) dùng lại đúng lớp này.
- **Không đổi hành vi G1.** Các thay đổi ở engine chỉ thêm khả năng nạp lại luồng; 100 test hiện có (55 khóa) vẫn phải qua.
- **Thêm trường tùy chọn, không đổi `schema_version`.** `model.rs` không dùng `deny_unknown_fields`, nên workflow cũ vẫn đọc được và bản engine cũ bỏ qua trường mới.

## 2. Công nghệ

| Việc | Chọn | Ghi chú |
|---|---|---|
| Giao diện | `dioxus` **0.7.10** (bản ổn định mới nhất, 2026-07-30) với `desktop` | Bản 0.8.0-alpha.4 (2026-11-27) còn là alpha, không dùng |
| Nhiều cửa sổ | `DesktopService::new_window`, `set_min_inner_size`, `set_focus` (đã kiểm có trong tài liệu 0.7.10) | Cửa sổ Cài đặt là một `VirtualDom` riêng |
| Hộp chọn file, thư mục | `rfd` 0.18 | Cho ô chọn đường dẫn và nút chọn file ở khối Đầu vào |
| Thùng rác Windows | `trash` 5.4 trong `ahw-core` | Xóa workflow; bọc sau một trait nhỏ để test không đụng thùng rác thật |
| Kiểu dáng | Tailwind v3 tĩnh dùng lại từ prototype, chép ra `crates/ahw-app/assets/app.css` | Xem điểm cần chốt 3 |
| Chạy engine | `tokio` đã có (`rt`, `time`); engine chạy trên một luồng nền riêng | `Engine::run(Arc<Self>, Arc<AtomicBool>)` đã nhận cờ dừng |
| Test hiển thị | `dioxus-ssr` (dev) | In component ra HTML để kiểm cấu trúc và thuộc tính truy cập |

## 3. Thay đổi trong `ahw-core`

Hiện trạng đã đọc: `Engine` giữ một `Workflow` bất biến từ lúc mở (`engine.rs`), `BlockType.config` chỉ có giá trị mặc định (`registry.rs`), `Workflow`, `Block`, `Wire` chưa có tên, mô tả hay màu dây (`model.rs`).

| Module | Việc |
|---|---|
| `model` | Thêm trường tùy chọn: `Workflow.name`, `description`, `revision`; `Block.title`, `description`; `Wire.color`. Mặc định rỗng. `revision` nằm ở đây vì mọi lệnh sửa luồng đều tăng nó |
| `registry` | Thay `config: Map` bằng danh sách `ConfigField { key, label, help, kind, default, required }`. `kind`: chữ, số, bật tắt, chọn (kèm các lựa chọn), đường dẫn (file hoặc thư mục), biểu thức. Có hàm `defaults()` để code cũ vẫn dùng. Gắn nhãn tiếng Việt cho 7 khối có sẵn và plugin giả. Khối `manual_input` thêm mục `files_per_job` (`each` hoặc `all`, mặc định `each`) |
| `command` (mới) | `enum Command`: `AddBlock`, `RemoveBlock`, `MoveBlock`, `RenameBlock`, `SetBlockConfig`, `Connect`, `Disconnect`, `SetWireColor`, `SetWorkflowInfo`. Lệnh chạy (`Start`, `Stop`, `Step`, `Pause`, `Resume`, `Trigger`) nằm ở module `host` bên dưới. Lệnh sửa luồng đi theo thứ tự: kiểm tra (`validate`, `can_connect`, chặn vòng) rồi ghi nguyên tử rồi tăng `revision` rồi phát sự kiện `WorkflowChanged` rồi trả một `Change` |
| `change` (mới) | `Change { forward, inverse, revision }`. Hoàn tác = áp `inverse`, tạo một revision mới (số không lùi). Lịch sử hoàn tác giữ trong bộ nhớ theo từng workflow đang mở |
| `revision` (mới) | `workflow.json` có thêm `revision: u64`. Mỗi bản đã áp được chụp vào `state/revisions/<n>.json`. Mỗi job ghi revision của nó khi tạo (`runs/<job>/revision`); job con thừa hưởng của job cha |
| `engine` | Nạp lại giữa hai job: `wf` thành `RwLock<Arc<Revisions>>`. Mỗi bước của một job lấy định nghĩa khối và dây theo **revision của job đó**, nên job đang chạy xong theo bản cũ, job mới dùng bản mới. Trigger nhận nhiều file (cho `files_per_job = all`) |
| `guard` (trong `command`) | Chặn lệnh làm hỏng cấu trúc: xóa khối, hoặc ngắt dây mà một job còn dở (trong hàng đợi, inflight, `gather`) dựa vào theo revision của nó. Trả lỗi nêu số job và khối |
| `host` (mới) | Chạy engine trên luồng nền `current_thread`: bắt đầu, dừng, qua 1 nhịp, tạm dừng, bật lại, tạo job. Dừng gọn chờ tối đa 5 giây rồi dừng tiến trình con của plugin. Phát hiện khóa engine bị giữ nơi khác |
| `catalog` (mới) | Liệt kê, tạo, đổi tên, đưa vào thùng rác các workflow trong `workflows/`. Xem một workflow đọc được dù khóa bị giữ nơi khác; **sửa và chạy thì từ chối khi `EngineLock` đang bị tiến trình khác giữ** |
| `snapshot` (mới) | Dữ liệu cho giao diện: trạng thái từng khối (`BlockState`), số job chờ, danh sách job, báo cáo job dạng có cấu trúc. `report::render` hiện chỉ trả chuỗi nên cần thêm bản có cấu trúc |
| `settings` (mới) | `settings.json` của ứng dụng: theme, màu nhấn, lưới canvas. Lưu nguyên tử; có kênh `watch` để các cửa sổ cùng nghe |

## 4. Cấu trúc `ahw-app`

```
crates/ahw-app/
  assets/app.css             Tailwind tĩnh + biến màu của prototype
  src/main.rs                mở cửa sổ chính, engine nền, dọn khi đóng
  src/windows.rs             cửa sổ chính, cửa sổ Cài đặt, mở lại thì đưa lên trước
  src/state.rs               tín hiệu (signal) nhận sự kiện từ engine, gộp theo khung hình
  src/strings.rs             mọi chuỗi giao diện một chỗ (để thêm tiếng Nhật sau)
  src/canvas/                tọa độ, lưới 10px, pan, zoom, vẽ khối, cổng, dây
  src/inspector/             form sinh từ ConfigField, tab trạng thái, hàng đợi, nhật ký
  src/palette.rs             bảng khối, nhóm theo loại
  src/settings/              khung cửa sổ, thanh trang, trang Giao diện, Lưu trữ
```

- **Sự kiện.** Một lớp nghe `Context::listen` đẩy sự kiện vào kênh; cầu nối gom lại theo khung hình rồi cập nhật tín hiệu. Số job chờ lấy từ `snapshot` khi có sự kiện và mỗi 500 ms khi engine chạy.
- **Kéo thả bằng sự kiện con trỏ, không dùng HTML5 drag and drop.** Dioxus mở bộ xử lý thả file của hệ điều hành để lấy đường dẫn file (khối Đầu vào cần); trên Windows nó có thể chặn kéo thả HTML5 trong trang. Kéo khối, kéo dây, kéo từ bảng khối đều dùng sự kiện con trỏ nên không phụ thuộc điều đó. Có `with_disable_drag_drop_handler` nếu cần đổi.
- **Cửa sổ chính** đặt `set_min_inner_size(1000 x 640)`. Đóng cửa sổ chính thì đóng cả Cài đặt và dừng engine gọn: đặt cờ dừng, chờ `run` kết thúc, tối đa vài giây, rồi thoát.
- **Cài đặt** đổi là ghi ngay và phát qua kênh `watch`; cửa sổ chính đổi theme tức thì.
- **Chuông thông báo** giữ trong bộ nhớ. Trạng thái "tạm dừng vì lỗi" lấy lại từ `BlockState` trên đĩa khi mở lại ứng dụng, nên không mất khối đang lỗi.
- **Bố cục lấp đầy chiều cao** (góp ý của chủ dự án về prototype, còn trống nhiều ở dưới canvas). Khung ứng dụng là cột flex cao đúng bằng cửa sổ; vùng làm việc `flex: 1` với `min-height: 0`; canvas giãn hết phần còn lại, Inspector cao bằng canvas. Chỉ có hai vùng cuộn: bên trong Inspector và bên trong bảng khối, không cuộn cả trang. Không đặt chiều cao cố định bằng pixel cho canvas. Kiểm ở 1000 x 640 và cửa sổ lớn (1920 x 1080) khi làm bước 9.
- **Bàn phím.** `Ctrl+Z`, `Ctrl+Y`, `Ctrl+,`, Tab theo thứ tự hợp lý, viền focus nhìn thấy, tôn trọng `prefers-reduced-motion`.

## 5. Cách kiểm (bước 7 sẽ khóa)

- **`ahw-core` (phần chính).** Mỗi `Command` áp rồi áp `inverse` thì `workflow.json` về đúng như cũ (kiểm bằng nhiều trường hợp). Mỗi lệnh bị từ chối khi sai kiểu, tạo vòng, khối không tồn tại. `revision` tăng đơn điệu và ghi nguyên tử. Nạp lại giữa job: job tạo trước khi sửa vẫn chạy theo bản cũ, job sau thấy bản mới, job con theo cha; chặn xóa khối đang có job chờ. `catalog`: tạo, đổi tên, thùng rác (bằng trait giả). Mỗi `ConfigField` của khối có sẵn có nhãn. `trigger` nhiều file theo `files_per_job`. `snapshot` đúng với trạng thái engine.
- **`ahw-app`, phần không cần cửa sổ.** Đổi tọa độ màn hình và canvas, bám lưới, tìm cổng dưới con trỏ, xếp cổng trên khối, bộ giảm sự kiện thành trạng thái, khóa phím tắt. Component in ra HTML bằng `dioxus-ssr` để kiểm cấu trúc, thuộc tính truy cập và chuỗi.
- **Bước 9, từ G2 có giao diện** (theo `AGENTS.md`): robot chạy ứng dụng thật, bấm đủ các điều khiển ở hai theme và cửa sổ 1000 x 640, dựng lại mẫu `1-chain` bằng chuột, mở 5 mẫu và chạy. Cần xin quyền điều khiển màn hình lúc đó.
- CI vẫn chạy `fmt`, `clippy`, `test` trên Windows. Dioxus làm thời gian build tăng; dựa vào cache của `rust-cache`.

## 6. Thứ tự làm (gợi ý, chi tiết ở `tasks.md`)

Mỗi việc là một PR dưới 400 dòng đổi, nên G2 sẽ có nhiều thẻ hơn G1.

| Nhóm | Nội dung | Phụ thuộc |
|---|---|---|
| A. Lõi | Trường mới cho model; `ConfigField`; `command` và `change`; `revision` và nạp lại engine; `guard`; `catalog`; `snapshot`; `settings` | A đi trước, nhiều việc song song được |
| B. Khung ứng dụng | Cửa sổ chính, theme, CSS, thanh trái, tab workflow, danh sách và tạo workflow | một phần A (`catalog`, `settings`) |
| C. Canvas | Vẽ khối, cổng, dây; pan, zoom, lưới; kéo khối; bảng khối; nối, gỡ dây | B, `command` |
| D. Inspector | Form sinh từ `ConfigField`; tab trạng thái, hàng đợi, nhật ký; xem job | C, `snapshot` |
| E. Chạy | Chạy luồng, dừng, qua 1 nhịp; công tắc khối; nhập dữ liệu cho khối Đầu vào; trạng thái và chuông | D, nạp lại engine |
| F. Cài đặt | Cửa sổ riêng, thanh trang, hai trang | B, `settings` |
| G. Hoàn thiện | Hoàn tác, làm lại; phím tắt; kiểm truy cập; dọn lỗi | C, D, E |

## 7. Rủi ro và điều chưa biết

1. **Nạp lại luồng giữa job là phần khó nhất.** Ghim revision theo job đụng nhiều chỗ trong `engine.rs` (636 dòng). Làm một thẻ thử nghiệm trước, kèm test kill giữa chừng, rồi mới làm tiếp.
2. **Kéo thả và thả file trên WebView2** chưa thử. Làm một thẻ thử nghiệm nhỏ trong nhóm B để xác nhận kéo bằng con trỏ và thả file cùng hoạt động.
3. **Chia sẻ trạng thái giữa hai cửa sổ** của Dioxus: mỗi cửa sổ một `VirtualDom`; dùng kênh `watch` và `Arc` thay vì tín hiệu chung. Chưa thử.
4. **Thời gian build CI** có thể tăng nhiều khi thêm Dioxus. Chưa đo.
5. **Robot chỉ kiểm giao diện thật được bằng điều khiển màn hình** ở bước 9, nên phần lớn logic phải nằm ở nơi test được (mục 5).
6. **Lịch sử hoàn tác chỉ trong bộ nhớ**: đóng workflow hoặc ứng dụng thì mất. Spec không đòi giữ, nhưng cần tech lead xác nhận.

## 8. Điểm tech lead đã chốt (2026-12-05)

| # | Điểm | Chốt |
|---|------|------|
| 1 | Bản Dioxus | 0.7.10 ổn định |
| 2 | Lịch sử hoàn tác | Trong bộ nhớ, mất khi đóng workflow hoặc ứng dụng |
| 3 | Kiểu dáng | Dùng lại Tailwind tĩnh của prototype (đã xem prototype dạng artifact). Script Node chỉ chạy lúc phát triển để quét class trong file `.rs`; `assets/app.css` sinh ra được commit; lúc chạy ứng dụng thuần Rust |
| 4 | Runtime của engine | Một luồng nền `current_thread`, như `ahw run` (`ahw.rs`); việc chạy khối đã đi qua `spawn_blocking` |
