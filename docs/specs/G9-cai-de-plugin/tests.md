# Tests G9, Cài đè plugin đã có và giữ cài đặt (bước 7)

Trạng thái: **đã duyệt và khóa (PO, 2026-12-16).** Sau khi khóa: viết test từ bảng này trước, thấy đỏ, rồi mới viết code; **không sửa bảng này và không sửa test đã khóa để cho code qua**. Mọi test cũ (`pl06_install.rs`, `pl08_zip.rs`, `pl10_remove.rs`, `pl25_cli.rs`, `pl19` trong `plugins_page.rs`) giữ nguyên không sửa (N1).

Quy ước chung:

- Thư mục dữ liệu tạm, thư mục nguồn tạm, kho khóa bộ nhớ (`MemStore` / `AHW_SECRETS=memory`) và `Remover` giả trong bộ nhớ (để không chạm Thùng rác thật và kho khóa Windows thật; Thùng rác thật kiểm ở `PL28-M3`).
- Cột "Điều" là số điều trong `spec.md` (1 đến 43) hoặc N1 đến N6.
- Test lõi ở `crates/ahw-core/tests/pl28_replace.rs` (và `pl25_cli.rs` giữ nguyên không sửa; test CLI mới thêm vào `pl28_replace.rs` hoặc `pl29_replace_cli.rs`). Test giao diện là test đơn vị trong `crates/ahw-app/src/plugins_page.rs` và `crates/ahw-app/src/a11y.rs`.

## B1: Lõi cài đè, giữ & đối chiếu cài đặt, nhật ký thao tác

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| PL28-01 | 1, N1 | `pl28_replace.rs` | Gọi `install_dir`, `install_zip`, `preview_dir`, `preview_zip` khi thư mục đích đã tồn tại vẫn trả `InstallError::Exists`, bản cũ nguyên vẹn. |
| PL28-02 | 3 | `pl28_replace.rs` | Gọi `replace_dir` / `replace_zip` khi plugin chưa tồn tại: cài như mới, trả `old_version: None`, `plugins.tmp` rỗng. |
| PL28-03 | 4, N5 | `pl28_replace.rs` | Cài đè bằng `.zip` (gốc hoặc 1 thư mục con): nhận đúng; `.zip` có `../`, liên kết, quá `MAX_ZIP_ENTRIES`, quá `MAX_ZIP_BYTES`, thiếu `plugin.toml`, hoặc tên thư mục không hợp lệ (`BadName`): từ chối, bản cũ nguyên vẹn, `plugins.tmp` rỗng. |
| PL28-04 | 5, 6, 8, 9, 14, 23 | `pl28_replace.rs` | Bản mới có phiên bản cao hơn, bằng, và thấp hơn bản cũ (kèm tệp `settings.json` giả trong gói mới và tệp cũ không còn ở bản mới): `settings.json` cũ (gồm `ahw.max_in_flight` dù bản mới bỏ `[listen]`) giữ nguyên; tệp `settings.json` trong gói mới bị bỏ qua; tệp cũ thừa không còn trong thư mục đích; bản cũ nằm trong `Remover`; bí mật trong `MemStore` giữ nguyên và không đọc ra đâu. |
| PL28-05 | 7, 28 | `pl28_replace.rs` | Cài đè plugin đang bật: sau cài đè vẫn bật, đăng ký mới có hiệu lực. Cài đè plugin đang tắt (`plugins.json`): sau cài đè vẫn tắt, `registry` không có loại của nó, `disabled_owner` trả đúng tên plugin ("plugin đã tắt"). |
| PL28-06 | 10, 42 | `pl28_replace.rs` | Bản mới giữ lại đúng tên module và công cụ của bản cũ: cài đè thành công. Bản mới trùng tên với phần dựng sẵn, hoặc trùng với plugin khác (kể cả đang tắt hoặc đang bật): từ chối với tên trùng, bản cũ nguyên vẹn. Khi cài mới (`install_dir`) bị trùng loại với **đúng một** plugin khác (đang bật và đang tắt), lỗi gợi ý đổi tên nguồn thành tên plugin đó để cài đè; trùng với 2 plugin khác nhau thì không gợi ý một tên duy nhất. |
| PL28-07 | 11, N3, N4 | `pl28_replace.rs` | Bản mới hỏng (`plugin.toml` sai, thiếu `plugin.toml`, trùng plugin khác): `preview_replace_*` và `replace_*` từ chối kèm lý do; bản cũ nguyên vẹn từng tệp, vẫn đăng ký và chạy được; `settings.json`, khóa bí mật, và `Remover` không bị đụng tới; `plugins.tmp` rỗng. |
| PL28-08 | 12, 41, N3, N4 | `pl28_replace.rs` | (a) Khi bước đổi tên `plugins/<id>` lỗi (ví dụ khóa thư mục đang làm `cwd` hoặc quyền): bản cũ còn nguyên tại `plugins/<id>`, `settings.json` và khóa bí mật nguyên vẹn, `plugins.tmp` rỗng. (b) Khi `Remover::remove` trả lỗi: hoàn tác về bản cũ nguyên vẹn, đăng ký bản cũ còn nguyên, `settings.json` và khóa bí mật chưa bị sửa/xóa, `plugins.tmp` rỗng. |
| PL28-09 | 13, 28, 39 | `pl28_replace.rs` | Plugin hỏng ban đầu (`Status::Error` do `plugin.toml` lỗi): `preview_replace_dir` có `old_version: None`, `removed_blocks` và `removed_secrets` rỗng; `replace_dir` với bản mới hợp lệ sửa hết lỗi, giữ `settings.json` (và giữ `Disabled` nếu nằm trong `plugins.json`), bỏ khỏi `failed`. |
| PL28-10 | 15, 16, 17, 18 | `pl28_replace.rs` | Đổi `[[setting]]`: cài đặt giữ nguyên cùng kiểu hợp lệ giữ giá trị cũ; cài đặt mới thêm dùng mặc định mới; cài đặt thường bỏ khai không xuất hiện ở `load_values` và `process_env`. `ReplaceReport` trả đủ mã plugin, phiên bản cũ/mới, danh sách lệnh mới, loại module/công cụ bị bỏ, cài đặt đặt lại, khóa bí mật đã xóa. |
| PL28-11 | 19, 22, N2 | `pl28_replace.rs` | Khóa bí mật bị bỏ khỏi `[[setting]]` hoặc đổi từ `secret` sang `text`: bị xóa khỏi `MemStore`, tên khóa nằm trong `removed_secrets` của `ReplacePreview` và `ReplaceReport`, giá trị bí mật **không** nằm trong `settings.json`, không nằm trong `ReplaceReport`/lỗi/log. |
| PL28-12 | 20, 21, N2 | `pl28_replace.rs` | Cài đặt thường đổi sang `choice` mà giá trị cũ hết hợp lệ, đổi `number` mà giá trị cũ ngoài `[min, max]`, đổi `text` sang `number`, hoặc đổi thường sang `secret`: giá trị cũ bị xóa khỏi `settings.json`, cài đặt thường về mặc định mới, tên nằm trong `reset_settings`; đổi sang `secret` không tạo khóa bí mật từ giá trị cũ. |
| PL28-13 | 24, 26 | `pl28_replace.rs` | Workflow dùng `k_old` và `k_keep`. Bản mới bỏ `k_old`, giữ `k_keep`: `workflow.json` không đổi từng byte; `preview_replace` và `ReplaceReport` nêu `removed_blocks = ["k_old"]`, đúng số module và tên workflow đang dùng; sau cài đè workflow vẫn mở được, chạy tới `k_old` báo lỗi không có loại module, job không mất. |
| PL28-14 | 25 | `pl28_replace.rs` | `Host` giữ workflow đang mở (chưa khởi động lại): cài đè bản mới đổi lệnh thực thi của module `k_keep` (từ in `"v1"` sang in `"v2"`) và giữ nguyên `config` của module trong `workflow.json`; chạy ngay job mới trả `"v2"`. |
| PL28-15 | 27, Q3 | `pl28_replace.rs` | Hai trường hợp: (a) workflow dùng module của plugin đang giữ `EngineLock` (`Host::start`); (b) tiến trình nghe của plugin đang chạy (`PluginLimits::set_listening`). `preview_replace_*` và `replace_*` đều trả `InstallError::Busy` nêu tên workflow đó, yêu cầu dừng trước, bản cũ không đổi. Dừng workflow xong thì cài đè thành công. |
| PL28-16 | 29 | `pl28_replace.rs` | Workflow có một job đang đỗ ở module chờ (`wait = true`) hoặc `approval`: dừng engine, cài đè plugin lên bản mới (đổi thông điệp/lệnh sau module chờ), khởi chạy lại engine và cho job chạy tiếp: job không mất và chạy qua bản mới thành công. |
| PL28-17 | 37, N2 | `pl28_replace.rs` | `replace_plugin_as` thành công và thất bại đều ghi một dòng vào `ActionLog` với command `replace_plugin` (khác `install_plugin`), mục tiêu `plugin/<id>`, không chứa giá trị bí mật hay giá trị cài đặt. |
| PL28-18 | N6 | `pl28_replace.rs` | Có hai plugin `alpha` và `beta`: cài đè `alpha` xong, `beta` giữ nguyên trạng thái, cài đặt, khóa bí mật và chạy y như trước. |
| PL28-19 | 5, 16, 41 | `pl28_replace.rs` | Chạy `preview_replace_dir` nhiều lần liên tiếp: chỉ đọc (`settings.json` và `MemStore` không thay đổi bất kỳ byte/khóa nào). |
| PL28-20 | 18, 20 | `pl28_replace.rs` | `process_env` sau khi cài đè: khóa thường bị bỏ không sinh biến `AHW_SETTING_*`; khóa bị đặt lại dùng mặc định mới; bí mật bị xóa không còn trong `vars`/`secrets`. |

## B2: Dòng lệnh & Trợ lý AI

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| PL28-21 | 1, N1 | `pl29_replace_cli.rs` | `ahw plugin install <src>` khi đã cài plugin cùng tên (không có `--replace`): thất bại, in lỗi trùng tên, bản cũ giữ nguyên. |
| PL28-22 | 2, 3, 40 | `pl29_replace_cli.rs` | `ahw plugin install <src> --replace` khi chưa cài: cài như mới (`installed <id>` + `runs ...`). Cờ `--replace` đứng trước hoặc sau `<src>` đều được. `ahw plugin install <src> --yes` thiếu `--replace`: thoát mã 2 (usage). |
| PL28-23 | 2, 15, 37 | `pl29_replace_cli.rs` | `ahw plugin install <src> --replace` khi đã cài và không bỏ loại module đang dùng: in `replaced <id>`, phiên bản cũ → mới, `runs ...`, các khóa đặt lại/bí mật xóa (không lộ giá trị), nhật ký `ahw actions user` có `replace_plugin`. |
| PL28-24 | 26, Q7 | `pl29_replace_cli.rs` | `ahw plugin install <src> --replace` khi bản mới bỏ loại module mà workflow đang dùng: lần đầu in số module và tên workflow bị ảnh hưởng, nhắc `--yes`, thoát 0 và **chưa** cài đè; chạy lại kèm `--yes` thì cài đè thành công. |
| PL28-25 | 27 | `pl29_replace_cli.rs` | Một workflow dùng plugin đang giữ `EngineLock`: `ahw plugin install <src> --replace` thất bại, stderr nêu tên workflow đang chạy, bản cũ nguyên vẹn. |
| PL28-26 | 38 | `pl29_replace_cli.rs` | Công cụ `install_plugin` của trợ lý AI (`ahw-core::assistant::tools`): mặc định (không `replace` hoặc `replace = false`) vẫn là `Level::Ask` và từ chối khi trùng tên. |
| PL28-27 | 38, N2 | `pl29_replace_cli.rs` | Công cụ `install_plugin` với `replace = true`: `Level::Ask`; `describe_install` (thẻ xác nhận) nêu cài đè, phiên bản cũ → mới, cảnh báo module bị bỏ (nếu có), không lộ giá trị bí mật; thực thi gọi `replace_plugin_as` ghi nhật ký với actor `Assistant` và giữ `settings.json`/bí mật. |
| PL28-28 | 11, 38 | `pl29_replace_cli.rs` | Công cụ `install_plugin` với `replace = true` trên nguồn hỏng hoặc khi workflow đang chạy: thẻ/kết quả báo lỗi rõ, bản cũ giữ nguyên. |

## B3: Giao diện Trang Plugin

| Mã | Điều | Ở đâu | Cho thấy |
|---|---|---|---|
| PL28-29 | 30, 31 | `plugins_page.rs` | Nhập đường dẫn nguồn trùng tên vào Trang Plugin rồi bấm Cài: chuyển sang `Step::Replace`, hiện thẻ `ReplaceCard` (`data-role="plugin-replace-confirm"`) với tên plugin, phiên bản cũ → mới, số module/công cụ/tab, danh sách lệnh, dòng giữ cài đặt & khóa bí mật; chưa có gì đổi trên đĩa. |
| PL28-30 | 32, N2 | `plugins_page.rs` | Khi bản mới bỏ loại module đang dùng, đặt lại cài đặt, hoặc xóa khóa bí mật: `ReplaceCard` hiện đủ loại bỏ + số module + tên workflow, tên cài đặt đặt lại, tên khóa bí mật sẽ xóa (tuyệt đối không có giá trị bí mật). |
| PL28-31 | 33 | `plugins_page.rs` | Trên `ReplaceCard`, bấm Hủy: `Step::Idle`, bản cũ giữ nguyên. |
| PL28-32 | 27, 34 | `plugins_page.rs` | Khi workflow dùng plugin đang chạy (hoặc `PluginLimits::listening` có workflow): bấm Cài hiện lỗi tại `plugins-error` nêu tên workflow đang chạy, `step` vẫn `Step::Idle` (không hiện `ReplaceCard`). |
| PL28-33 | 25, 33 | `plugins_page.rs` | Bấm xác nhận trên `ReplaceCard`: gọi `replace_plugin_as`, `notice` báo đã cài đè, danh sách hiện phiên bản mới, `Rev` tăng (nên `palette` và `PluginSettingsPage` thấy bản mới ngay không cần khởi động lại), `path` xóa trống. |
| PL28-34 | 35 | `plugins_page.rs` | Cài đè hỏng lúc preview (ví dụ `plugin.toml` lỗi) hoặc lúc xác nhận (ví dụ `Remover` lỗi): hiện lỗi ở `plugins-error`, danh sách vẫn giữ bản cũ. |
| PL28-35 | 36 | `a11y.rs`, `plugins_page.rs` | `ReplaceCard`: `assert_controls_named` qua, nút xác nhận/Hủy dùng được bằng bàn phím, các chuỗi UI mới trong `strings.rs` đều bằng tiếng Việt và không chứa chữ "khối" (dùng "module"). |
| PL28-36 | 39 | `plugins_page.rs` | Cài đè qua Trang Plugin lên một plugin đang ở `Status::Error`: `ReplaceCard` hiện bình thường không có phiên bản cũ, bấm xác nhận thì danh sách hết lỗi và chuyển sang bản mới. |

## Tay (bước 9)

| Mã | Điều | Việc | Thì |
|---|---|---|---|
| PL28-M1 | 36 | Mở Trang Plugin, mở thẻ `ReplaceCard` (có cả cảnh báo dài) ở theme sáng, theme tối và cửa sổ rộng 375 px | Đủ chữ, không tràn ngang, tương phản và focus rõ, bàn phím chọn Hủy/Cài đè được |
| PL28-M2 | 25, 29, 33 | Mở một workflow dùng `nghe-mau` hoặc plugin thật, thử cài đè lúc đang chạy → bị chặn; dừng workflow → cài đè qua UI → chạy lại workflow và mở tab/cài đặt của plugin | Bị chặn khi đang chạy; cài xong tab, palette, trang cài đặt đổi sang bản mới ngay không cần khởi động lại; cài đặt & bí mật còn nguyên |
| PL28-M3 | 9, Q2 | Cài đè một plugin thật (cả UI và `ahw plugin install --replace`) với `TrashRemover` thật | Thư mục bản cũ vào Thùng rác Windows, `plugins.tmp` rỗng |

## Đối chiếu điều với test

| Điều | Test |
|---|---|
| 1, 2, 3, 4 | PL28-01, PL28-21; PL28-02, PL28-22, PL28-23; PL28-03 |
| 5, 6, 7, 8, 9 | PL28-04, PL28-05, PL28-M3 |
| 10, 11, 12, 13, 14 | PL28-06, PL28-07, PL28-08, PL28-09, PL28-04 |
| 15, 16, 17, 18 | PL28-10, PL28-19, PL28-20, PL28-23 |
| 19, 20, 21, 22, 23 | PL28-11, PL28-12, PL28-04, PL28-20 |
| 24, 25, 26, 27, 28, 29 | PL28-13, PL28-14, PL28-15, PL28-16, PL28-05, PL28-24, PL28-25, PL28-M2 |
| 30, 31, 32, 33, 34, 35, 36 | PL28-29 đến PL28-36, PL28-M1, PL28-M2 |
| 37, 38 | PL28-17, PL28-23, PL28-26, PL28-27, PL28-28 |
| 39, 40, 41, 42, 43 | PL28-09, PL28-36; PL28-22; PL28-08, PL28-19; PL28-06; PL28-27 |
| N1 đến N6 | PL28-01 (và toàn bộ bộ test cũ); PL28-04, PL28-11, PL28-12, PL28-17, PL28-27, PL28-30; PL28-07, PL28-08; PL28-03; PL28-18 |
