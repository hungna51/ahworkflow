# G9: Cài đè một plugin đã có, giữ cài đặt — plan (bước 3)

Trạng thái: **tech lead duyệt ngày 2026-12-16; bổ sung T2, T4, T8, T10 ở bước 4.** Làm theo `spec.md` (điều 1 đến 43, N1 đến N6, các mục đã chốt Q1 đến Q8). Đọc code tại `staging` `c0aa84a`.

## Ràng buộc từ test đã khóa và G8

- **Test đã khóa (N1):** `pl06_install.rs` (`pl06`, `pl07`, `pl09`), `pl08_zip.rs`, `pl10_remove.rs`, `pl25_cli.rs`, và `pl19` trong `ahw-app/src/plugins_page.rs` **không được sửa**.
  - `install_dir`, `install_zip`, `preview_dir`, `preview_zip` giữ nguyên chữ ký và hành vi từ chối `InstallError::Exists` khi trùng tên.
  - `Step::Install` / `InstallCard` vẫn dùng cho cài mới; thẻ cài đè đi qua biến thể mới `Step::Replace` / `ReplaceCard`.
- **Bốn tệp G8 đang sửa — không chạm:** `crates/ahw-app/src/plugin_tab.rs`, `crates/ahw-app/src/files_dock.rs`, `crates/ahw-app/src/files_model.rs`, `crates/ahw-core/src/plugin_tab.rs`. (Thanh tab bên trái đọc lại từ `PluginManager` mỗi lần `Rev` tăng trong `ahw-app/src/main.rs`, nên G9 không cần sửa `plugin_tab.rs`.)

## Quyết định kỹ thuật (có lý do)

- **T1. API cài đè tách riêng trên `PluginManager`, dùng chung lõi với cài mới.**
  - Thêm `preview_replace_dir`, `preview_replace_zip` → `ReplacePreview` và `replace_dir`, `replace_zip` (nhận `remover: &dyn Remover`, `keys: &dyn Keys`) → `ReplaceReport`.
  - Nếu thư mục `plugins/<id>` chưa tồn tại khi gọi cài đè, thực hiện như cài mới (điều 3; `old_version: None`, không cần bản cũ).
  - Lý do: tách hàm `replace_*` thay vì đổi chữ ký `install_dir`/`install_zip` giữ nguyên toàn bộ điểm gọi và test cũ.

- **T2. Kiểm trùng loại module/công cụ của bản mới khi bản cũ đang bật (điều 10, 11).**
  - Nạp thử bản mới vào một `Context` tạm chỉ đăng ký phần dựng sẵn (`builtins`, `approval`, `ai`) để kiểm `plugin.toml`, kiểm giới hạn `.zip` và kiểm trùng với loại dựng sẵn, mà **không** vướng chính bản cũ trong `self.ctx`.
  - Sau đó duyệt `self.lock().entries` bỏ qua `e.info.id == id`, và duyệt `registry::kinds(&self.ctx)` / `tool::list(&self.ctx)` bỏ qua những tên thuộc `old_info` của `id`: mọi tên trùng với plugin khác (kể cả đang tắt hoặc đang bật) trả `InstallError::Clash` (điều 10).
  - *Gợi ý đổi tên nguồn khi cài mới bị trùng (Q5, điều 42):* hiện nay khi plugin cũ **đang bật**, `plugin::load_info` báo `PluginError::Block(DuplicateKind)` hoặc `PluginError::Tool` chứ chưa có tên plugin sở hữu như khi đang tắt (`InstallError::Clash`). Vì vậy trong `try_load` (khi không cài đè), nếu `load_info` lỗi trùng tên hoặc sau khi quét `inner.entries`, tra xem mọi loại trùng thuộc về plugin nào trong `inner.entries`: nếu thuộc về **đúng một** plugin `p` (không phải loại dựng sẵn), trả `InstallError::Clash` (hoặc kèm câu gợi ý đổi tên nguồn thành `<p>` để cài đè ở cuối thông báo, giữ nguyên `contains(name)` và `contains(plugin)` cho các test cũ `pl07`, `pl19`).

- **T3. Phát hiện workflow đang chạy trước khi sửa đĩa (điều 27, 34, Q3).**
  - Hàm `running_workflows(&self, id: &str) -> Vec<String>` trên `PluginManager` kiểm:
    1. `PluginLimits::listening(id)` nếu có dịch vụ `plugin.limits` trong `self.ctx` (các workflow đang có tiến trình nghe của `id` chạy).
    2. Mọi workflow trong `self.usage(id).workflows` (kể cả khi `id` đang ở `failed` thì quét `workflows/*/workflow.json`? Với `failed` chưa có `blocks` trong `entries`, lấy danh sách loại module từ `plugin.toml` bản mới chưa đủ nếu bản cũ từng có loại khác; xem mục "Lệch / điểm lưu ý"): kiểm `EngineLock::running_here(&wf_dir)` hoặc nếu có `state/engine.lock` thì thử `EngineLock::acquire(&wf_dir)` — nếu `StoreError::Locked(_)` nghĩa là một engine (trong ứng dụng hoặc `ahw run`) đang chạy workflow đó.
  - Nếu danh sách khác rỗng, cả `preview_replace_*` và `replace_*` đều trả `InstallError::Busy { workflows }` (nêu tên từng workflow và yêu cầu dừng trước), không hiện thẻ xác nhận (điều 34) và không đụng đĩa.

- **T4. Đổi thư mục nguyên tử bằng bản sao tạm trong `plugins.tmp/` (điều 5, 8, 9, 12, N3, N4).**
  - Chuẩn bị bản mới trong `plugins.tmp/<id>` (`tmp`):
    - Xóa bất kỳ `settings.json` nào có sẵn trong gói bản mới (điều 5).
    - Nếu `plugins/<id>/settings.json` tồn tại, chép sang `tmp/settings.json` (tệp gốc tại `plugins/<id>/settings.json` vẫn giữ nguyên tới khi đổi tên thành công).
  - Thực hiện hoán đổi thư mục theo đúng thứ tự an toàn (điều 12, 41, N3):
    1. Đổi tên `plugins/<id>` → `plugins.tmp/old/<id>` (`backup`). Nếu bước này lỗi (ví dụ tiến trình khác giữ khóa thư mục): xóa `tmp`, trả lỗi, bản cũ và cài đặt còn nguyên 100% tại `plugins/<id>`.
    2. Đổi tên `tmp` → `plugins/<id>` (`dest`). Nếu bước này lỗi: đổi tên `backup` → `dest` lại ngay để khôi phục bản cũ, xóa `tmp`, trả lỗi.
    3. Nếu bản cũ đang ở trạng thái bật (hoặc `failed` nhưng không có trong `plugins.json` `disabled`): tạm bỏ đăng ký cũ trong `entries` rồi nạp `plugin::load_info(&self.ctx, &dest)`. Nếu nạp thất bại: khôi phục `dest` ← `backup`, nạp lại bản cũ (nếu có), trả lỗi.
    4. Đưa `backup` cho `remover.remove(&backup)` (Q2 — vào Thùng rác). Nếu `remover.remove` lỗi: bỏ đăng ký bản mới (nếu có), hoàn tác `dest` → `tmp` và `backup` → `dest`, nạp lại bản cũ (nếu có), xóa `tmp`, trả lỗi.
    5. **Cuối cùng** mới chạy đối chiếu cài đặt `plugin_settings::reconcile` trên `dest/settings.json` và `keys` (T5). Nhờ vậy mọi lỗi ở bước 1–4 đều giữ nguyên `settings.json` và kho khóa như trước lúc cài đè.
  - Luôn dọn sạch `plugins.tmp/` trước khi trả về (N4).

- **T5. Đối chiếu cài đặt và khóa bí mật khi đổi khai báo `[[setting]]` (điều 16 đến 23, Q4, Q8).**
  - Thêm hàm `plugin_settings::reconcile(plugin_dir, id, old_decls, new_decls, keys)` trả về `(reset_settings, removed_secrets)`:
    - Không bao giờ chạm khóa `CEILING_KEY` (`ahw.max_in_flight`, điều 23).
    - Không bao giờ **đọc giá trị** khóa bí mật (N2).
    - Xóa khóa bí mật cũ khỏi `keys` khi: khóa có `kind == Secret` trong `old_decls` và không còn trong `new_decls` (điều 19) hoặc đổi sang kiểu khác trong `new_decls` (điều 22). Ghi tên khóa vào `removed_secrets`.
    - Với từng khóa trong `settings.json` (trừ `CEILING_KEY`):
      - Nếu `new_decls` khai là `Secret` (đổi từ thường sang `Secret`, điều 21): xóa khóa đó khỏi `settings.json`, ghi tên vào `reset_settings`.
      - Nếu `new_decls` khai kiểu thường và `!check(decl, val)` (đổi kiểu, `choice` không còn trong `choices`, `number` ngoài `min`/`max`, điều 20): xóa khóa đó khỏi `settings.json` (để `load_values` trả về mặc định mới), ghi tên vào `reset_settings`.
      - Khóa thường không còn trong `new_decls`: giữ nguyên trong `settings.json` (hay xóa đều không tới tiến trình vì `load_values` lọc theo `new_decls` - điều 18).
    - Ghi lại `settings.json` bằng `write_atomic` chỉ khi có thay đổi.
  - Ở `preview_replace_*`: tính trước `reset_settings` và `removed_secrets` ở dạng chỉ đọc (`dry-run`, không sửa đĩa hay kho khóa) để hiện lên `ReplaceCard` và `ahw plugin install --replace` (điều 32).

- **T6. Tính tương thích với `workflow.json` và cảnh báo loại module bị bỏ (điều 24 đến 26, Q7).**
  - Thêm `PluginManager::usage_of_kinds(&self, kinds: &[String]) -> Usage` (dùng chung cho `usage` và tính riêng cho `removed_blocks = old.blocks - new.blocks`).
  - Không sửa bất kỳ `workflow.json` nào (điều 24). Nếu `removed_blocks` có trong workflow, trả trong `ReplacePreview` / `ReplaceReport` để UI hiện cảnh báo trên `ReplaceCard` và CLI đòi `--yes` (Q7).
  - Vì `Engine` đọc lại `registry::get(&self.ctx, kind)` ở mỗi lần chạy module (`execute_with_retry`) và `Host` đọc `PluginManager` / `registry` từ `Context` chung, các workflow đang mở (kể cả job đang đứng chờ ở `state/parked` hay `state/waiting`, điều 29) sẽ tự chạy bằng bản mới ở lượt chạy tiếp theo mà không cần mở lại workflow hay khởi động lại app (điều 25, 29).

- **T7. Plugin đang lỗi (`Status::Error`) và trạng thái bật/tắt (điều 13, 28).**
  - Khi bản cũ nằm ở `inner.failed`, `old_info` là `None`: `preview_replace` vẫn chạy bình thường (`old_version: None`, `removed_blocks: []`, `removed_secrets: []`); `replace` giữ nguyên `settings.json` và trạng thái `disabled` trong `plugins.json`, xóa mục cũ khỏi `inner.failed` và thêm vào `inner.entries` nếu bản mới nạp được (hoặc giữ tắt nếu tên nằm trong `plugins.json`).

- **T8. Dòng lệnh `ahw plugin install <src> --replace [--yes]` (điều 2, 15, Q1, Q7).**
  - Mở rộng nhánh `("install", rest)` trong `crates/ahw-core/src/bin/ahw.rs`: nhận `<src>` kèm tùy chọn `--replace` và `--yes` ở bất kỳ vị trí nào (không cờ vẫn chạy `install_plugin_as` cũ; truyền `--yes` khi không có `--replace` hoặc cờ lạ trả về `None` để in cách dùng, mã thoát 2 - điều 40).
  - Nếu có `--replace`:
    - Nếu plugin chưa có: cài như mới qua `replace_plugin_as` (trả kết quả tương tự `installed ...`).
    - Nếu đã có: gọi `preview_replace_*` trước. Nếu có module đang dùng thuộc loại bị bỏ (`removed_usage.blocks > 0`) và chưa có `--yes`, in cảnh báo số module + tên các workflow bị ảnh hưởng và nhắc thêm `--yes`, thoát 0 không sửa gì (giống `ahw plugin remove`). Ngược lại gọi `replace_plugin_as`, in `replaced <id>` (phiên bản cũ → mới), `runs ...`, danh sách loại module/công cụ bị bỏ, cài đặt đặt lại, khóa bí mật đã xóa.

- **T9. Trang Plugin trong `ahw-app` (điều 30 đến 36).**
  - `Plugins::begin_install` (`crates/ahw-app/src/plugins_page.rs`): khi `preview_dir` / `preview_zip` trả `Err(InstallError::Exists(_))`, tự động gọi `preview_replace_dir` / `preview_replace_zip`.
    - Lỗi (workflow đang chạy theo điều 27/34, bản mới hỏng theo điều 11/35) → hiện ở `plugins-error`, giữ `Step::Idle`.
    - Thành công → chuyển sang `Step::Replace { from, preview }`.
  - `ReplaceCard`: dùng `ConfirmCard` (tiêu đề "Cài đè plugin", nút "Cài đè" / "Hủy", chuẩn bàn phím, `aria-*`, responsive 375 px, theme sáng/tối, dùng chữ "module"), hiện đủ các mục ở điều 31 và 32.
  - `Plugins::answer(true)` với `Step::Replace`: gọi `replace_plugin_as`, cập nhật `notice` ("Đã cài đè plugin `<id>`"), xóa `path`, bump `Rev` để danh sách plugin, bảng module, trang cài đặt plugin và thanh tab trái cập nhật ngay.

- **T10. Nhật ký thao tác và Trợ lý AI (điều 37, 38).**
  - `crates/ahw-core/src/command.rs`: thêm `replace_plugin_as`, ghi dòng nhật ký `("replace_plugin", "plugin/<id>", "cài đè plugin")` (dù thành công hay lỗi, không chứa giá trị cài đặt).
  - `crates/ahw-core/src/assistant/tools.rs`: cập nhật công cụ `install_plugin` (`Level::Ask`) trong `TABLE` thành `&["path:string", "replace:boolean?"]`. Khi `replace = true`, `describe_install` mô tả rõ thao tác cài đè (phiên bản cũ → mới, cảnh báo module bị bỏ / giữ cài đặt) và khi người dùng duyệt thì gọi `replace_plugin_as`. Khi `replace` vắng hoặc `false`, giữ nguyên hành vi cài mới.

## 1. Cấu trúc mã dự kiến

| Tệp | Thay đổi |
|---|---|
| `crates/ahw-core/src/plugin_settings.rs` | Thêm `SettingsChanges`, `preview_reconcile`, `reconcile` (không sửa `CEILING_KEY`, không đọc giá trị bí mật) |
| `crates/ahw-core/src/plugins.rs` | Thêm `ReplacePreview`, `ReplaceReport`, `InstallError::Busy`, `preview_replace_dir/zip`, `replace_dir/zip`, `running_workflows`, `usage_of_kinds`; thêm gợi ý cài đè ở lỗi `Clash` |
| `crates/ahw-core/src/command.rs` | Thêm `replace_plugin_as` ghi nhật ký `replace_plugin` |
| `crates/ahw-core/src/bin/ahw.rs` | Hỗ trợ `--replace` và `--yes` cho `ahw plugin install` |
| `crates/ahw-core/src/assistant/tools.rs` | Thêm tham số tùy chọn `replace: boolean` cho `install_plugin` (`Level::Ask`) |
| `crates/ahw-app/src/plugins_page.rs`, `crates/ahw-app/src/strings.rs` | Thêm `Step::Replace`, `ReplaceCard`, gọi `replace_plugin_as` và chuỗi giao diện tiếng Việt (dùng "module") |
| `crates/ahw-core/tests/` (`pl28_replace.rs`, ...) | Test tích hợp cho phần lõi và CLI |
| `crates/ahw-app/src/a11y.rs`, `crates/ahw-app/src/plugins_page.rs` | Test thẻ `ReplaceCard`, bàn phím, tên truy cập, 375 px |

*(Không chạm: `crates/ahw-app/src/plugin_tab.rs`, `files_dock.rs`, `files_model.rs`, `crates/ahw-core/src/plugin_tab.rs`.)*

## 2. Thứ tự làm và cỡ PR

Mỗi PR dưới 1500 dòng, vào `staging`, tự xanh (`fmt`, `clippy`, `cargo test --workspace -j 4`, thêm `app-css` ở PR giao diện):

| PR | Nội dung | Spec |
|---|---|---|
| 1 | Lõi cài đặt & `PluginManager`: `plugin_settings::reconcile`/`preview_reconcile`, `ReplacePreview`/`ReplaceReport`, `preview_replace_*`, `replace_*`, `running_workflows`, gợi ý ở `Clash`, `command::replace_plugin_as` | điều 1, 3 đến 29, 37, N1 đến N6 |
| 2 | Dòng lệnh & Trợ lý AI: `ahw plugin install --replace [--yes]`, cập nhật `install_plugin` ở `assistant/tools.rs` | điều 2, 15, 26, 37, 38, Q1, Q7 |
| 3 | Giao diện Trang Plugin: `Step::Replace`, `ReplaceCard`, chuỗi tiếng Việt, test `a11y` và `plugins_page` | điều 30 đến 36 |
| 4 | Bước 9 Converge: bấm thử app ở 2 theme và cửa sổ 375 px, `converge.md` | toàn bộ |

## 3. Lệch hoặc điểm lưu ý với spec

- **Điều 13 + điều 27 khi bản cũ đang ở trạng thái lỗi (`Status::Error`):** vì bản cũ không nạp được `plugin.toml`, `PluginManager` không biết danh sách `blocks` cũ của nó; chỉ có thể kiểm các loại module theo `plugin.toml` bản mới và `PluginLimits::listening`. Khả năng workflow đang chạy module của một plugin vốn đã hỏng là gần như bằng 0 (vì không đăng ký loại nào), nên chấp nhận kiểm theo `PluginLimits::listening` trong trường hợp `Status::Error`.
- **Điều 27 với `ahw plugin install --replace` (Q6):** dòng lệnh dùng chung cơ chế `EngineLock` trên đĩa (`state/engine.lock`), nên nếu workflow đang chạy (dù do app hay `ahw run` mở) thì vẫn phát hiện và từ chối được; chỉ không phát hiện được `PluginLimits::listening` nếu engine không ghi `state/engine.lock` (thực tế `Engine` luôn giữ `EngineLock` suốt khi chạy).

## 4. Rủi ro và cách xử lý

| Rủi ro | Cách xử lý |
|---|---|
| Thư mục `plugins/<id>` bị khóa trên Windows lúc hoán đổi | Đổi `plugins/<id>` sang `plugins.tmp/<id>.old` trước khi đụng tệp; nếu lỗi, bản cũ nguyên vẹn tại `plugins/<id>`. |
| `remover.remove` đưa `plugins.tmp/<id>.old` vào Thùng rác thất bại | Hoàn tác `plugins/<id>` ← `plugins.tmp/<id>.old` (nếu có thể) trước khi trả lỗi, và luôn dọn `plugins.tmp/`. |
| Bản mới lỗi lúc `load_info` ở đích sau khi đổi tên | Hoàn tác `plugins/<id>` ← `plugins.tmp/<id>.old` và nạp lại bản cũ trước khi trả lỗi. |
| Tiết lộ giá trị bí mật trong `ReplaceReport`, lỗi hoặc log | `reconcile` chỉ làm việc trên tên khóa (`key`), tuyệt đối không gọi `store.get(...)` cho khóa bí mật. |
| G8 sửa 4 tệp song song | Không đụng 4 tệp G8; `plugins_page.rs` bump `Rev` để thanh tab tự vẽ lại. |

## 5. Điều chưa biết, sẽ kiểm khi làm

- `trash::delete` trên Windows nhận tên thư mục trong `plugins.tmp/<id>.old`: kiểm xem khi đưa vào Thùng rác có cần đổi tên tạm `<id>` trong một thư mục con `plugins.tmp/old/<id>` để trong Thùng rác hiện đúng tên `<id>` thay vì `<id>.old` hay không (dùng `plugins.tmp/old/<id>` cho sạch!).
- Nếu người dùng đang mở tab cài đặt của plugin đó (`PluginSettingsPage`) đúng lúc cài đè, `Rev` tăng có vẽ lại đủ các ô nhập mới của `PluginSettingsView` (khóa theo `epoch`) không.
