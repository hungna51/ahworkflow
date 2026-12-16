# G9: So code với spec (bước 9 — Converge)

Ngày 2026-12-16, cập nhật ở nhánh `fix/issue-458-g9-loi` (sửa các lỗi soát Issue #458 trên `staging`).

## Kết quả kiểm tra tự động

- `cargo fmt --all --check`: qua.
- `cargo clippy --workspace --all-targets -j 4 -- -D warnings`: qua.
- `node tools/app-css/build.mjs --check`: qua (`app.css is up to date`).
- `cargo test --workspace -j 4`: qua toàn bộ (gồm `pl28_replace.rs` 24/24, `pl29_replace_cli.rs` 10/10, `ahw-app` unit test gồm `g9_tests` 9/9 và `pl28_35`, cùng các bộ test cũ giữ nguyên).
- Bằng chứng `TrashRemover` thật ở dòng lệnh (`PL28-M3` phần CLI): chạy `ahw.exe plugin install <src_v2> --replace` không đặt `AHW_TRASH_DIR` trên hồ sơ tạm (`id = g9_m3_probe_af932e6a`); kết quả `exit=0`, `plugins.tmp` không còn tồn tại (`tmp_exists=False`), `settings.json` giữ nguyên `{"ahw.max_in_flight":4}`, kiểm tra `Shell.Application NameSpace(10)` thấy 1 mục trong Thùng rác Windows (`g9_m3_probe_af932e6a (isFolder=True)`).

## Đối chiếu từng điều của spec

| Điều | Kết quả | Mã nguồn & Test chứng minh |
|---|---|---|
| 1 (cài mới trùng tên vẫn từ chối) | Đạt | `plugins.rs` (`install_dir`, `install_zip`, `preview_dir`, `preview_zip`); `pl06_install.rs`, `PL28-01`, `PL28-21` |
| 2, 40 (`--replace`, `--yes`, vị trí cờ) | Đạt | `bin/ahw.rs` (`parse_install_args`, `plugin install`); `PL28-22`, `PL28-23` |
| 3 (chưa có thì cài như mới) | Đạt | `plugins.rs` (`replace_from` nhánh `!dest.exists()`), `bin/ahw.rs`; `PL28-02`, `PL28-22` |
| 4, N5 (thư mục & `.zip`, giới hạn an toàn) | Đạt | `plugins.rs` (`preview_replace_zip`, `replace_zip`, `with_unpacked`, `remove_empty_tmp_root`); `PL28-03`, `pl08_zip.rs` |
| 5, 14, 23 (giữ `settings.json`, bỏ gói mới, mọi phiên bản) | Đạt | `plugins.rs`, `plugin_settings.rs` (`CEILING_KEY` không đụng); `PL28-04`, `PL28-19` |
| 6, N2 (giữ khóa bí mật, không lộ giá trị) | Đạt | `plugin_settings.rs` (`reconcile` chỉ xóa khóa không còn/đổi sang thường, không đọc giá trị); `PL28-04`, `PL28-11`, `PL28-12`, `PL28-17`, `PL28-27`, `PL28-30`, `a1_reconcile_...` |
| 7, 28 (giữ trạng thái bật/tắt & `disabled_owner`) | Đạt | `plugins.rs` (`State` / `plugins.json`, `disabled_owner`); `PL28-05`, `PL28-09` |
| 8, 9 (thay tệp, bản cũ vào Thùng rác) | Đạt | `plugins.rs` (`replace_from` hoán đổi + `remover.remove`); `PL28-04`, bằng chứng `ahw.exe` với `TrashRemover` thật ở trên |
| 10, 42 (trùng chính bản cũ vs plugin khác bật/tắt + gợi ý) | Đạt | `plugins.rs` (`try_load_checked`, `Clash.rename_hint`); `PL28-06` |
| 11, N4 (bản mới hỏng giữ nguyên bản cũ, sạch `plugins.tmp`) | Đạt | `plugins.rs` (`try_load_checked`, `ReplaceGuard`, `remove_empty_tmp_root`); `PL28-03`, `PL28-07`, `PL28-28`, `PL28-34` |
| 12, 41, N3 (hoán đổi nguyên tử, cô lập sao lưu, khôi phục sau tắt máy, giữ sao lưu nếu hoàn tác lỗi, đăng ký bản mới trước `reconcile`) | Đạt | `plugins.rs` (`ReplaceGuard`, `plugins.tmp/<id>.staging` ↔ `plugins.tmp/<id>.backup`, `recover_pending_backups`, `rollback_after_swap`, `reconcile` sau `entries.push`, `pending_secret_deletes`); `PL28-08`, `a1_*`, `a2_*`, `b1_*`, `b2_*` |
| 13, 39 (cài đè plugin đang `Status::Error`) | Đạt | `plugins.rs` (`failed`, `old_version: None`), `plugins_page.rs` (`plugins.replace_old_unknown`); `PL28-09`, `PL28-36` |
| 15 (kết quả cài đè đủ thông tin & cảnh báo dọn dở) | Đạt | `plugins.rs` (`ReplacePreview`, `ReplaceReport` gồm `warnings`), `bin/ahw.rs`, `assistant/tools.rs`, `plugins_page.rs`; `PL28-10`, `PL28-23`, `PL28-29`, `a1_*` |
| 16, 17, 18 (giữ/mặc định/bỏ cài đặt thường) | Đạt | `plugin_settings.rs` (`reconcile`), `process_env`; `PL28-10`, `PL28-20` |
| 19, 20, 21, 22 (xóa bí mật bỏ/đổi kiểu, đặt lại giá trị thường không hợp lệ) | Đạt | `plugin_settings.rs` (`preview_reconcile`, `reconcile` + `pending_secret_deletes`); `PL28-11`, `PL28-12`, `PL28-20`, `a1_*` |
| 24, 26 (không sửa `workflow.json`, đếm module bỏ & workflow dùng) | Đạt | `plugins.rs` (`usage_of_kinds`, `removed_blocks`); `PL28-13`, `PL28-24`, `PL28-30` |
| 25, 29 (workflow đang mở / job đỗ dùng ngay bản mới) | Đạt | `Host`, `Engine`, `PluginEnv` đọc động theo `Context` + `Rev`; `PL28-14`, `PL28-16`, `PL28-33` |
| 27, 34 (chặn khi workflow chạy hoặc listener sống) | Đạt | `plugins.rs` (`running_workflows`, `InstallError::Busy`); `PL28-15`, `PL28-25`, `PL28-32` |
| 30, 31, 32 (Trang Plugin: `Step::Replace`, `ReplaceCard`, cảnh báo & giữ bí mật) | Đạt | `plugins_page.rs` (`Step::Replace`, `ReplaceCard`), `strings.rs`; `PL28-29`, `PL28-30` |
| 33 (Hủy/Xác nhận cài đè, tăng `Rev`, xóa trống `path`) | Đạt | `plugins_page.rs` (`Plugins::answer`, `PluginsPage` `changed(yes)` -> `Rev::bump`); `PL28-31`, `PL28-33`, `pl28_33_plugins_page_click_ok_bumps_rev_and_refreshes_settings_page` (dựng `PluginsPage` thật trên `VirtualDom`) |
| 35 (lỗi lúc preview hoặc confirm hiện trên `plugins-error`, xóa thẻ cũ) | Đạt | `plugins_page.rs` (`begin_install` đặt lại `Step::Idle`, `answer`); `PL28-34`, `b5_*` |
| 36 (a11y, bàn phím, theme, 375 px, chữ "module") | **Chưa kiểm trên app thật** (đã qua kiểm tự động) | Kiểm tự động: `a11y.rs` (`pl28_35`), `plugins_page.rs` (`break-words`, `break-all`), `strings.rs` (`g6a_01`), `v39_03`, `v39_04`. **Chưa bấm thử cửa sổ app desktop** ở theme sáng/tối/375 px và chưa có ảnh trong `docs/specs/G9-cai-de-plugin/shots/` |
| 37 (nhật ký `replace_plugin`) | Đạt ở lõi, CLI, trợ lý; UI chỉ ghi sau bước xác nhận | `command.rs` (`replace_plugin_as`, `record_replace_error`, `replace_target` luôn gán `plugin/<id>` kể cả khi lỗi); `PL28-17`, `PL28-23`, `PL28-27`, `b4_cli_preview_failure_logs_replace_plugin_with_target`. Trên UI, lỗi ở `begin_install` trước khi người dùng xác nhận `ReplaceCard` chưa ghi nhật ký (cùng cách `InstallCard`) |
| 38, 43 (trợ lý AI `install_plugin` với `replace`) | Đạt | `assistant/tools.rs` (`Level::Ask`, `describe_install`, `replace_plugin_as`); `PL28-26`, `PL28-27`, `PL28-28` |
| N1 (không sửa test đã khóa) | Đạt | Không sửa `pl06_install.rs`, `pl08_zip.rs`, `pl10_remove.rs`, `pl25_cli.rs`, `pl19` |
| N6 (plugin khác chạy y như trước) | Đạt | `PL28-18` và toàn bộ bộ test plugin cũ xanh |

## Kiểm tay (bảng Tay của tests.md)

- **PL28-M1 (chưa kiểm trực tiếp trên cửa sổ app desktop):** môi trường dòng lệnh không điều khiển cửa sổ desktop native nên chưa chụp ảnh vào `docs/specs/G9-cai-de-plugin/shots/`; đã kiểm qua HTML/ARIA/bàn phím (`pl28_35`), class xuống dòng (`break-words`, `break-all`), biến theme và CSS (`v15_02`, `v39_03`, `v39_04`).
- **PL28-M2 (chưa kiểm trực tiếp trên cửa sổ app desktop):** đã kiểm lõi (`PL28-14`, `PL28-15`, `PL28-16`) và DOM tương tác `PluginsPage` + `Rev` + `PluginSettingsPage` (`PL28-33`). Cần PO bấm thử thực tế với `plugins-mau/nghe-mau` trên app.
- **PL28-M3 (đạt phần CLI với bằng chứng Thùng rác Windows; chưa bấm phần UI trên cửa sổ thật):** `ahw.exe plugin install <src_v2> --replace` tạo bản ghi trong Thùng rác Windows (`Shell.Application NameSpace(10)` tìm thấy `g9_m3_probe_af932e6a`, `isFolder=True`), `plugins.tmp` sạch, `settings.json` giữ nguyên.

## Các lỗi đã sửa ở Issue #458

- **A1:** Sau khi `remover.remove(&backup)` thành công, `replace_from` đăng ký ngay bản mới vào `entries` trước khi `reconcile`; mọi lỗi xóa khóa bí mật hay ghi `settings.json` chuyển thành cảnh báo trên `ReplaceReport.warnings` và lưu tên khóa xóa dở vào `pending_secret_deletes` trong `plugins.json` để lần cài đè/gỡ sau thử xóa lại.
- **A2:** `rollback_after_swap` không bao giờ xóa `backup` khi bước đổi tên hoàn tác lỗi, và nêu rõ đường dẫn `backup` còn lại trong thông báo lỗi.
- **B1, B2:** Cô lập thư mục tạm/sao lưu theo từng id (`plugins.tmp/<id>.staging`, `plugins.tmp/<id>.backup`), khóa độc quyền theo id (`ReplaceGuard` + `plugins.tmp/<id>.lock`), và tự khôi phục bản sao lưu mồ côi khi `PluginManager::reload` hoặc trước lần cài đè tiếp theo (`recover_pending_backups`).
- **B3:** `cli_remover` bỏ nhánh `remove_dir_all` khi `rename` lỗi và giới hạn `AHW_TRASH_DIR` chỉ bật khi `cfg(debug_assertions)`.
- **B4:** `ahw.rs` ghi nhật ký `replace_plugin` qua `record_replace_error` khi lỗi bước xem trước; `command.rs` chuẩn hóa `target = "plugin/<id>"` cả khi thành công lẫn thất bại.
- **B5:** `Plugins::begin_install` (và `begin_remove`) đặt `step = Step::Idle` ngay từ đầu để thẻ cài đè cũ không còn kẹt sau khi nhập nguồn lỗi.
- **C, D:** Siết chặt các assertion ở `pl28_replace.rs`, `pl29_replace_cli.rs`, `plugins_page.rs`, và sửa `converge.md` đúng thực tế mã nguồn và phạm vi đã kiểm.

## Ràng buộc

- Bốn tệp của G8 (`crates/ahw-app/src/plugin_tab.rs`, `files_dock.rs`, `files_model.rs`, `crates/ahw-core/src/plugin_tab.rs`): **không chạm**.
- `docs/folder-map.json`: giữ nguyên để cập nhật trên `main` sau khi gộp theo `AGENTS.md`.
