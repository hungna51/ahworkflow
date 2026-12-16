# Tasks G9 (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc là một issue, một nhánh, một PR vào `staging`, dưới 1500 dòng. Test của từng việc ở `tests.md`; viết test trước, thấy đỏ, rồi mới viết code. Không chạm bốn tệp G8 (`crates/ahw-app/src/plugin_tab.rs`, `files_dock.rs`, `files_model.rs`, `crates/ahw-core/src/plugin_tab.rs`). Chạy `cargo` với `-j 4`.

## Lõi

- **B1. Lõi cài đè, giữ & đối chiếu cài đặt, nhật ký thao tác.**
  - `plugin_settings.rs`: `SettingsChanges`, `preview_reconcile`, `reconcile` (giữ `ahw.max_in_flight`, bỏ qua `settings.json` trong gói mới, xóa khóa bí mật không còn khai hoặc đổi kiểu sang thường mà không đọc giá trị, xóa giá trị thường hết hợp lệ hoặc đổi sang `secret` khỏi `settings.json` - T5).
  - `plugins.rs`: `ReplacePreview`, `ReplaceReport`, `InstallError::Busy`, `preview_replace_dir/zip`, `replace_dir/zip`, `running_workflows` (kiểm `PluginLimits::listening` + `EngineLock`), `usage_of_kinds`; hoán đổi nguyên tử qua `plugins.tmp/<id>` và `plugins.tmp/old/<id>` trước khi gọi `Remover` rồi mới `reconcile` (T1, T3, T4, T6, T7); gợi ý đổi tên trong lỗi `Clash` khi trùng đúng một plugin đang bật hoặc tắt (T2).
  - `command.rs`: `replace_plugin_as` ghi nhật ký `replace_plugin` (T10).
  - Test `PL28-01` đến `PL28-20`.

## Dòng lệnh & Trợ lý AI

- **B2. Lệnh `ahw plugin install --replace [--yes]` và công cụ trợ lý `install_plugin`.**
  - `crates/ahw-core/src/bin/ahw.rs`: hỗ trợ `--replace` và `--yes` ở mọi vị trí quanh `<src>`, từ chối `--yes` khi thiếu `--replace` (mã 2), cài mới khi plugin chưa có, đòi `--yes` khi bỏ loại module đang dùng, in phiên bản cũ → mới và tóm tắt thay đổi (T8).
  - `crates/ahw-core/src/assistant/tools.rs`: cập nhật `install_plugin` (`Level::Ask`, `&["path:string", "replace:boolean?"]`), `describe_install` mô tả thẻ xác nhận cài đè khi `replace = true`, gọi `replace_plugin_as` (T10).
  - Test `PL28-21` đến `PL28-28`.

## Giao diện

- **B3. Trang Plugin: thẻ xác nhận cài đè và cập nhật ngay.**
  - `crates/ahw-app/src/plugins_page.rs`: `Step::Replace`, `ReplaceCard` (dùng `ConfirmCard`, đủ tên, phiên bản cũ/mới, số module/công cụ/tab, danh sách lệnh, dòng giữ cài đặt/bí mật, cảnh báo module bị bỏ kèm số lượng & workflow, cài đặt đặt lại, khóa bí mật xóa); `begin_install` rơi sang `preview_replace_*` khi gặp `InstallError::Exists`; `answer` gọi `replace_plugin_as` và tăng `Rev` để danh sách plugin, bảng module, trang cài đặt và thanh tab tự cập nhật mà không chạm `plugin_tab.rs` (T9).
  - `crates/ahw-app/src/strings.rs`: thêm các chuỗi tiếng Việt mới (chỉ dùng "module", không dùng "khối").
  - Test `PL28-29` đến `PL28-36` (`plugins_page.rs`, `a11y.rs`).

## Hoàn tất (bước 9)

- **B4. Converge & kiểm thử thực tế trên ứng dụng.**
  - Cài đè plugin thật (và `plugins-mau/nghe-mau`) trên ứng dụng ở theme sáng, theme tối, cửa sổ 375 px; kiểm `TrashRemover` thật vào Thùng rác (`PL28-M1` đến `PL28-M3`).
  - Viết `docs/specs/G9-cai-de-plugin/converge.md`.

## Thứ tự

```text
B1 → B2
B1 → B3
(B2, B3) → B4
```

B2 và B3 đều phụ thuộc vào API lõi của B1 nhưng chạm các tệp độc lập (`ahw.rs`/`assistant/tools.rs` so với `plugins_page.rs`/`strings.rs`), có thể làm tuần tự B1 → B2 → B3 → B4 (mỗi việc một PR vào `staging`).

## Bước 6: Analyze

Soát lệch giữa `spec.md` (điều 1 đến 43, N1 đến N6), `plan.md` và `tasks.md`. Soát bởi AI ngày 2026-12-16.

| # | Mục soát | Kết quả |
|---|---|---|
| 1 | Điều 25 và 29 (workflow đang mở chạy ngay với bản mới; job đứng chờ tiếp tục chạy bằng bản mới) không có mã sửa trong `engine.rs` hay `editor.rs` | Khớp: `Engine` và `Host` đọc `registry` và `listen` động từ `Context`, đọc `settings.json` động qua `PluginEnv`. B1 có test `PL28-14`, `PL28-16` chứng minh điều này chạy đúng |
| 2 | Điều 10 + 42 (gợi ý đổi tên khi trùng với đúng một plugin đang bật hoặc đang tắt) cần khớp test cũ `pl07` và `pl19` | Khớp: thông báo lỗi giữ nguyên tên loại trùng và tên plugin (`contains(name)` và `contains(plugin)`), chỉ thêm câu gợi ý đổi tên nguồn phía sau; kiểm trực tiếp ở `PL28-06` và chạy toàn bộ test cũ (N1) |
| 3 | Điều 33 (bảng module và thanh tab tự cập nhật không cần khởi động lại) và ràng buộc không chạm 4 tệp G8 (`plugin_tab.rs`) | Khớp: `main.rs` đọc lại `nav_items(&plugins)` và `palette.rs` đọc lại `registry` khi `Rev` tăng; `plugins_page.rs` tăng `Rev` ở `answer(true)` (B3, test `PL28-33`) |
| 4 | Điều 27 + 34 (từ chối khi workflow đang chạy hoặc tiến trình nghe đang sống) | Khớp: `running_workflows` kiểm cả `PluginLimits::listening` lẫn `EngineLock` trên `usage(id).workflows` trong B1 (`PL28-15`), `Plugins::begin_install` gọi `preview_replace_*` nên từ chối trước khi hiện `ReplaceCard` trong B3 (`PL28-32`) |
| 5 | Điều 12 + 41 + N3 (lỗi ở `Remover` hoặc `load_info` sau đổi tên không được làm mất `settings.json` hay khóa bí mật) | Khớp: `reconcile` chạy sau `Remover` trong B1 (`PL28-07`, `PL28-08`, `PL28-09`) |

Mọi điều từ 1 đến 43 và N1 đến N6 đều đã gán việc và không còn lệch.
