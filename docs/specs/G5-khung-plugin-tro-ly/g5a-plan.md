# G5a: Plan (bước 3)

Trạng thái: **bước 3 duyệt (PO, 2026-12-13): đồng ý cả hai đề xuất ở mục 9 (Q-plan-1 múi giờ theo máy với `chrono`, Q-plan-2 dọn vào Thùng rác)**; chờ checklist (bước 4). Làm theo `spec.md` mục G5a (phạm vi 1 đến 5, tiêu chí 1 đến 4 và 17) và các quyết định Q3, Q8, Q9, Q11, Q13 đã chốt. Đọc code tại `staging` b823b88 (2026-12-13).

## Nguyên tắc

- **Giao diện mỏng, logic ở `ahw-core`** (như G2 và G4): kho khóa, nhật ký thao tác, dọn dữ liệu, định dạng thời gian đều là code ở `ahw-core` có test bằng `cargo test`; `ahw-app` chỉ vẽ và gọi.
- **Không phá gì đã có:** test khóa của G1 đến G4 giữ xanh, không sửa. Chỗ nào phải đổi chữ ký hàm cũ thì giữ hàm cũ và thêm hàm mới (xem mục 5).
- **Không nút giả** (`CLAUDE.md` và G2c): trang "Trợ lý AI" chưa dựng ở G5a (Q11); ô chọn ngôn ngữ chưa có (Q9).
- **Khóa bí mật** không bao giờ ra file, nhật ký hay thông báo lỗi: mọi chữ đi ra ngoài qua `ai::provider::redact` như G4.

## 1. Cấu trúc mã

| Chỗ | Việc |
|---|---|
| `ahw-core/src/secrets.rs` (mới) | trait `SecretStore`, `WinStore`, `MemStore`, hàm `resolve_key` |
| `ahw-core/src/actions.rs` (mới) | `Actor`, `Action`, `ActionLog` (`actions.jsonl`) |
| `ahw-core/src/retention.rs` (mới) | `plan`, `execute` dọn dữ liệu |
| `ahw-core/src/format.rs` (mới) | `Display` (múi giờ, ngày, đơn vị), `fmt_clock`, `fmt_date`, `fmt_datetime`, `day_start` |
| `ahw-core/src/settings.rs` | thêm trường `Settings` (mục 2) |
| `ahw-core/src/command.rs` | `Editor` biết `Actor`, ghi `ActionLog`; lệnh khóa, lưu giữ, dọn |
| `ahw-core/src/ai/{mod,models}.rs` | lấy khóa qua `resolve_key` (env trước, kho sau) |
| `ahw-app/src/settings.rs` | thêm ba trang: Ngôn ngữ và định dạng, Lưu trữ và lưu giữ (viết lại trang Lưu trữ), Nhật ký thao tác |
| `ahw-app/src/models_page.rs` | điều khiển khóa trên thẻ model |
| `ahw-app/src/status.rs`, `bell.rs`, `approval.rs`, `model_cost.rs` | dùng `format::Display` thay `clock` UTC |
| `ahw-core/src/bin/ahw.rs` | lệnh `ahw key set|delete|status`, `ahw purge`, `ahw actions` (giao diện và dòng lệnh cùng lớp lệnh, như G4 tiêu chí 15) |

Thêm hai crate vào `ahw-core`: `keyring` (kho khóa Windows) và `chrono` (chỉ để đọc giờ lệch múi giờ của máy; Q-plan-1 bên dưới). Tuyệt đối không thêm crate chạy mạng.

## 2. Dữ liệu

`settings.json` (mọi trường mới có mặc định, đọc được file cũ):

```json
{ "utc_offset_min": null, "date_format": "dmy", "length_unit": "mm", "retention_days": null }
```

- `utc_offset_min`: `null` là theo múi giờ máy; số là lệch cố định (phút). `date_format`: `dmy` (DD/MM/YYYY) hoặc `ymd` (YYYY/MM/DD). `length_unit`: `mm` hoặc `in`. `retention_days`: `null` là vĩnh viễn (mặc định, Q8), hoặc 7, 30, 90.
- `length_unit` chỉ lưu ở G5a và **chưa dùng** ở đâu (chưa có số đo nào trên giao diện); ô này hiện ở trang để lưu thói quen, plugin Đơn hàng đọc sau. Vì không có tác dụng thấy được nên **không vẽ ô này** ở G5a, chỉ giữ trường trong cấu trúc dữ liệu; vẽ khi có chỗ dùng (tránh nút giả). Tiêu chí 4 của spec chỉ nói múi giờ và định dạng ngày, khớp cách làm này.
- `<data>/actions.jsonl`: mỗi dòng `{ "time_ms": u64, "by": "user"|"assistant", "command": "assign_all", "target": "workflow/tên", "summary": "…", "ok": true }`. Chỉ ghi thêm, không xóa. Không bao giờ chứa giá trị khóa.
- Khóa lưu trong Credential Manager: dịch vụ `AHWorkflow`, tên `model:<mã model>`. Không có file.

## 3. Kho khóa bí mật (phạm vi 2, Q3)

```rust
pub trait SecretStore: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, name: &str, value: &str) -> Result<(), SecretError>;
    fn delete(&self, name: &str) -> Result<bool, SecretError>;
}
```

- `WinStore` dùng crate `keyring` (mục Credential của Windows, đúng tài khoản Windows). `MemStore` là bản trong bộ nhớ cho test và cho máy không có Credential Manager (khi đó giao diện báo rõ "không lưu được khóa", không tự lưu ra file).
- Đăng ký dịch vụ `secrets` ở `Context` như `ai.models`; app và `ahw` đều đăng ký `secrets::default_store()`: `WinStore`, hoặc `MemStore` khi biến `AHW_SECRETS=memory` (chỉ để test chạy `ahw` không đụng Credential Manager thật). `remove_model` xóa luôn khóa đã lưu của model đó (bổ sung checklist); `undo_model` khôi phục model nhưng không khôi phục khóa.
- **Thứ tự lấy khóa** `resolve_key(def, env, store)`: nếu `def.key_env` có tên và biến đã đặt (không rỗng) thì dùng biến (giữ hành vi G4); nếu không thì `store.get("model:<id>")`; nếu cả hai không có thì lỗi `MissingKey` nêu **tên biến** như G4 (không lộ gì). Chỗ gọi hiện có: `ai/mod.rs` dòng 98 (closure `env`), `provider.rs::key`, `models.rs::test_connection`, `Ping`. Mỗi chỗ đổi một dòng thành gọi `resolve_key`; chữ ký công khai của `test_connection_with` giữ nguyên (nhận closure), thêm `test_connection_store` cho giao diện.
- **Che khóa:** `redact` đã có; mọi lỗi từ nhà cung cấp tiếp tục qua nó, và `resolve_key` trả khóa trong kiểu `Secret` (không `Debug`, không `Display`) để không thể in nhầm.
- **Giao diện** (thẻ model ở trang Model và API): trạng thái "Khóa: dùng biến `X`", "Khóa: đã lưu trong Windows", hoặc "Chưa có khóa"; nút **Nhập khóa** (hộp mật khẩu che chữ, Enter hoặc nút Lưu), **Hiện** (hiện 5 giây rồi che lại; cần xác nhận, ghi một dòng `actions.jsonl` "khóa đã được hiện" không kèm giá trị), **Xóa khóa** (hỏi xác nhận). Mọi thao tác đi qua lệnh `command::set_key`, `command::delete_key`; hoàn tác **không** áp dụng cho khóa (giá trị cũ không được giữ ở đâu).
- **CI** (chỗ chưa chắc của spec): test dùng `MemStore`; một test dùng `WinStore` thật đánh `#[ignore]`, chạy bằng `cargo test -- --ignored` ở máy thật (bước 9) và thử bật trong job `check` Windows; nếu runner không có Credential Manager thì giữ `#[ignore]`, không để CI đỏ.

## 4. Nhật ký thao tác (phạm vi 3, Q13)

- `Actor { User, Assistant }`. `Editor` có `actor: Actor` (mặc định `User`, `Editor::as_actor` để G5d đổi). `ActionLog::open(data_dir)` giữ đường dẫn, `record(&Action)` ghi một dòng bằng `OpenOptions::append` (một lần ghi, ngắn hơn trang nên không đứt dòng), `read(filter) -> Vec<Action>` đọc ngược từ cuối, tối đa 500 dòng mỗi lần, lọc `by` và khoảng ngày.
- **Lệnh được ghi** (5 loại trở lên, đúng tiêu chí 2): sửa luồng (`apply`, `apply_drag` gộp một dòng cho cả một lần kéo), hoàn tác và làm lại (`undo`, `redo`), gán model (`assign_model`, `assign_all`), sửa danh sách model (`add_model`, `update_model`, `remove_model`, `undo_model`), khóa (`set_key`, `delete_key`, `reveal_key`), lưu giữ và dọn (`set_retention`, `purge`). **Không ghi** các mục chỉ là thói quen hiển thị (sáng tối, màu nhấn, lưới, múi giờ, định dạng ngày, độ rộng Inspector): chúng không đổi dữ liệu của người dùng; ghi vào spec và test để không ai hiểu nhầm.
- **Hoàn tác từ nhật ký:** dòng của lệnh sửa luồng giữ `revision` trước và sau; trang Nhật ký có nút "Hoàn tác việc này" **chỉ khi việc đó là việc hoàn tác được mới nhất của đúng workflow** (dùng `History` hiện có). Hoàn tác tùy ý ở giữa lịch sử để G5d2 (bản nháp). Ghi rõ giới hạn này ở trang.
- Ghi lỗi không làm hỏng lệnh: nếu không ghi được `actions.jsonl` thì lệnh vẫn thành công, một cảnh báo hiện ở chuông (mất vết, không mất dữ liệu).
- Trang **Nhật ký thao tác** ở Cài đặt: bảng thời gian (theo `Display`), ai, lệnh, đối tượng, tóm tắt; lọc theo ai (tất cả, người dùng, trợ lý) và theo ngày; mới nhất trên cùng.

## 5. Múi giờ và định dạng ngày (phạm vi 1, tiêu chí 4)

- `format::Display { offset_min: i32, date: DateFormat }` dựng từ `Settings` và từ giờ lệch của máy khi `utc_offset_min` là `null` (qua `chrono::Local`; chỉ đọc lệch tại thời điểm cần hiển thị để có hiệu lực mùa giờ).
- `fmt_clock(time_ms, &Display)` ra `HH:MM:SS`; `fmt_date`; `fmt_datetime` ra `ngày giờ`. `day_start(time_ms, &Display)` trả 0 giờ của ngày theo múi giờ đó.
- **Giữ hàm cũ:** `status::clock` (UTC) giữ nguyên để test khóa `status.rs::v28_03` (`clock(3_723_000) == "01:02:03"`) xanh. Thêm `status::clock_in(time_ms, &Display)`; các chỗ gọi (`bell.rs`, `status.rs` nhật ký, `approval.rs`) đổi sang `clock_in`. Test mới kiểm hai hàm khác nhau ở múi giờ khác 0.
- **Chi phí "hôm nay":** `model_cost.rs` tính `since_ms` bằng `day_start` theo múi giờ hiển thị thay vì UTC; `cost_report` không đổi chữ ký (đã nhận `since_ms`). Test khóa A-23 giữ xanh vì mặc định giờ máy của test dùng `Display` cố định UTC (test đặt rõ).
- `Display` là một `Signal` toàn cục trong app, cập nhật ngay khi người dùng đổi ở trang: mọi chỗ hiển thị thời gian đọc nó, không cần khởi động lại.

## 6. Lưu giữ và dọn dữ liệu (phạm vi 4, Q8)

- **Một job là "còn sống"** nếu bất kỳ điều nào đúng: có tệp trong hàng đợi hay `inflight` của bất kỳ khối nào (kể cả khối tạm dừng và job chờ duyệt, vì chúng nằm trong hàng đợi); mã của nó là tiền tố của job con còn sống (`<job>.<n>`); hoặc sự kiện cuối của nó mới hơn ngưỡng. Mọi trường hợp khác (không nằm trong hàng đợi nào và sự kiện cuối cũ hơn `retention_days`) là **đã xong và quá hạn**.
- `retention::plan(data_dir, now_ms, days) -> Plan { jobs: Vec<{workflow, job, bytes, files}>, total_bytes }` quét `workflows/*/runs/<job>/` và `workspaces/<khối>/<job>/`, **không xóa gì**. `retention::execute(&Plan) -> Done { removed, failed }` chuyển vào **Thùng rác** bằng crate `trash` (đã có sẵn trong `ahw-core`), từng job một; job nào lỗi thì ghi lại và đi tiếp.
- **Nút Dọn ngay:** gọi `plan`, hiện "N job, X MB sẽ chuyển vào Thùng rác" và danh sách theo workflow, hỏi xác nhận; bấm xác nhận thì `execute`, hiện kết quả. Trước khi `execute` quét lại hàng đợi một lần nữa (đóng khoảng hở giữa lúc xem và lúc bấm).
- **Đầu ra không nối dây** của khối cuối (giữ lại theo `decisions.md`) nằm trong `workspaces/<khối>/<job>/` nên cũng bị dọn khi quá hạn; trang ghi rõ câu này bên cạnh ô thời gian giữ.
- **Không tự dọn nền** ở G5a (mặc định vĩnh viễn, và chưa có tiến trình nền ở app). Chỉ có "Dọn ngay". Việc "tự dọn theo lịch" nếu PO muốn thì là thẻ sau.
- Hai dạng gọi: giao diện và `ahw purge <ngày> [--yes]` (không có `--yes` thì chỉ in kế hoạch). Cùng `retention::plan` và `execute`.

## 7. Các trang Cài đặt (phạm vi 1 và 5)

Thanh trang (thứ tự): Giao diện, Ngôn ngữ và định dạng, Lưu trữ và lưu giữ, Model và API, Nhật ký thao tác. Mỗi trang là một component như `AppearancePage`; `Page::ALL` thêm ba mục; chuỗi vào `strings.rs`. Trang "Lưu trữ" cũ (chỉ hiện thư mục dữ liệu và nút mở) giữ nguyên nội dung và đổi tên thành "Lưu trữ và lưu giữ", thêm ô thời gian giữ và nút Dọn ngay. Các test khóa `s03`, `s09` và `narrow_window_stacks_the_page_bar_above_the_content` duyệt `Page::ALL` chứ không cứng tên trang, nên ba trang mới **tự chịu** các luật của chúng: có nút Quay lại có tên, không dùng `h-screen`, `w-screen`, `h-[`, `height:`, gốc có `flex-1 min-h-0`, xếp dọc dưới `sm`, không `w-56`. Viết trang theo đúng các luật đó ngay từ đầu.
Hoàn tác: các trang dùng `History` hiện có của trang (mỗi thay đổi một bước); trang Model và API dùng hoàn tác của danh sách model; khóa và dọn không hoàn tác (mục 3, 6). Mục nguy hiểm hỏi xác nhận: **đổi thư mục dữ liệu** chưa có ở G5a (hiện chỉ hiện đường dẫn), nên chỉ khóa và dọn hỏi.

## 8. Thứ tự làm và test

| # | Việc | Phụ thuộc | Test (mã tạm, khóa ở bước 7) |
|---|---|---|---|
| T1 | `format.rs`: `Display`, `fmt_*`, `day_start`; `Settings` thêm trường; `clock_in` | | E-01 đến E-04, E-28 |
| T2 | Trang "Ngôn ngữ và định dạng" và nối `Display` vào chuông, nhật ký, duyệt, chi phí "hôm nay" | T1 | E-05, E-06, E-29 |
| T3 | `secrets.rs`: trait, `WinStore`, `MemStore`, `resolve_key`; nối vào `ai/` | | E-07 đến E-10, E-30 |
| T4 | Điều khiển khóa ở thẻ model (nhập, hiện, xóa), lệnh `set_key`, `delete_key`, `reveal_key`, `key_status`, `ahw key` | T3 | E-11, E-12, E-27 |
| T5 | `actions.rs`: `Actor`, `ActionLog`; `Editor` ghi; lệnh khóa, model ghi | T4 | E-13 đến E-16 |
| T6 | Trang "Nhật ký thao tác" (lọc, hoàn tác việc mới nhất) | T5, T1 | E-17, E-18 |
| T7 | `retention.rs`: `plan`, `execute`, bảo vệ job còn sống; `ahw purge` | | E-19 đến E-21 (E-22 ở T8, E-23 ở T9) |
| T8 | Trang "Lưu trữ và lưu giữ": ô thời gian giữ, Dọn ngay, xác nhận | T7, T5 | E-22, E-24, E-25 |
| T9 | Bàn phím, tên truy cập, CSS, chuỗi, ảnh chụp thật, dòng lệnh | T2, T4, T6, T8 | E-26, E-23 |

Các việc T1, T3, T7 độc lập nhau nên robot hoặc máy 2 làm song song được; T9 làm cuối.

Test chính cần có, một dòng mỗi cái (bảng đầy đủ E-01 đến E-30 ở `g5a-tests.md`, bước 7; việc chi tiết ở `g5a-tasks.md`):
- Khóa lưu bằng `MemStore` rồi khối `ai` gọi model giả dùng đúng khóa; biến môi trường thắng kho; không biến và không kho thì lỗi nêu tên biến, không nêu giá trị; quét toàn thư mục dữ liệu (kể cả `actions.jsonl`) không thấy khóa (tiêu chí 1).
- Mỗi loại lệnh trong mục 4 sinh đúng một dòng `actions.jsonl` với `by` đúng; `apply_drag` một lần kéo một dòng; lệnh khóa không ghi giá trị; ghi lỗi không làm hỏng lệnh (tiêu chí 2).
- `purge` giữ 30 ngày: job xong cũ hơn bị chuyển đi; job nằm trong hàng đợi, job tạm dừng, job chờ duyệt, job con còn sống và job xong mới hơn ngưỡng thì còn nguyên; số job và dung lượng của `plan` khớp số thật; `plan` không xóa gì (tiêu chí 3).
- Đổi múi giờ từ +0 sang +9: `fmt_clock` đổi theo, `day_start` đổi, chi phí "hôm nay" đổi ranh giới; `clock` UTC cũ không đổi (tiêu chí 4).
- Trang: bốn trang hiện đúng thứ tự, mỗi điều khiển mới có tên truy cập và đúng thứ tự Tab (tiêu chí 17); không có ô ngôn ngữ, không có ô đơn vị đo.

## 9. Rủi ro và điều chưa chắc

- **Q-plan-1. Múi giờ của máy. Đã chốt: theo máy.** Std không đọc được múi giờ cục bộ; đề xuất thêm `chrono` (tính năng `clock`) chỉ cho việc này. Thay thế: bắt buộc người dùng chọn múi giờ cố định, không theo máy. Đề xuất: **theo máy làm mặc định**, vì người dùng đổi máy hoặc đi công tác không phải chỉnh.
- **Q-plan-2. Thùng rác hay xóa hẳn. Đã chốt: Thùng rác.** Đề xuất Thùng rác (khôi phục được) vì dọn dữ liệu là việc khó đảo ngược; nhược điểm là chưa giải phóng dung lượng cho tới khi người dùng đổ Thùng rác, nên trang ghi dòng nhắc. Nếu PO muốn xóa hẳn thì chuyển `trash` thành `remove_dir_all` sau xác nhận, ít code hơn nhưng không cứu được.
- **Keyring trên máy có chính sách chặn Credential Manager:** `WinStore::set` có thể lỗi; giao diện báo nguyên nhân và không lưu đâu khác (không có đường thoái ra file).
- **`actions.jsonl` lớn dần:** không xoay file ở G5a (`// shortcut:` ghi trong code); trang chỉ đọc 500 dòng cuối. Nâng cấp khi file vượt cỡ có vấn đề.
- **Hiển thị khóa:** nút "Hiện" lộ khóa trên màn hình; chấp nhận vì mẫu có và người dùng cần kiểm khóa đúng không; có xác nhận, tự che sau 5 giây, và không đi vào ảnh chụp tự động của test (ô khóa trong test luôn che).
- **Mặc định giờ trong test:** mọi test hiển thị đặt `Display` tường minh (UTC) để không phụ thuộc múi giờ máy chạy CI.
