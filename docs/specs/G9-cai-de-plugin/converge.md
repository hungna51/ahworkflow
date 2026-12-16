# G9: So code với spec (bước 9 — Converge)

Ngày 2026-12-16, nhánh `feat/g9-b4-converge` (xếp chồng trên PR #450, #453, #455; tài liệu spec/plan/checklist/tasks/tests ở PR #446).

## Kết quả kiểm tra tự động

- `cargo fmt --all --check`: qua.
- `cargo clippy --workspace --all-targets -j 4 -- -D warnings`: qua.
- `node tools/app-css/build.mjs --check`: qua (`app.css is up to date`).
- `cargo test --workspace -j 4`: qua toàn bộ (489 unit test `ahw-app`, 3 test `v15_shell`, 1 test `v37_single_instance`, toàn bộ bộ test `ahw-core` gồm `pl28_replace.rs` 20/20, `pl29_replace_cli.rs` 8/8, và các bộ test cũ giữ nguyên).
- Dòng lệnh thực tế (`ahw.exe plugin install --replace` với `TrashRemover` thật và `AHW_SECRETS=memory`): cài đè thành công `1.0.0 -> 2.0.0`, `plugins.tmp` rỗng, `settings.json` giữ `{"ahw.max_in_flight":4}`, `ahw actions user` có dòng `replace_plugin`.

## Đối chiếu từng điều của spec

| Điều | Kết quả | Mã nguồn & Test chứng minh |
|---|---|---|
| 1 (cài mới trùng tên vẫn từ chối) | Đạt | `plugins.rs` (`install_dir`, `install_zip`, `preview_dir`, `preview_zip`); `pl06_install.rs`, `PL28-01`, `PL28-21` |
| 2, 40 (`--replace`, `--yes`, vị trí cờ) | Đạt | `bin/ahw.rs` (`parse_install_args`, `plugin install`); `PL28-22`, `PL28-23` |
| 3 (chưa có thì cài như mới) | Đạt | `plugins.rs` (`replace_from` nhánh `!already_installed`), `bin/ahw.rs`; `PL28-02`, `PL28-22` |
| 4, N5 (thư mục & `.zip`, giới hạn an toàn) | Đạt | `plugins.rs` (`preview_replace_zip`, `replace_zip`, `with_unpacked`); `PL28-03`, `pl08_zip.rs` |
| 5, 14, 23 (giữ `settings.json`, bỏ gói mới, mọi phiên bản) | Đạt | `plugins.rs`, `plugin_settings.rs` (`CEILING_KEY` không đụng); `PL28-04`, `PL28-19` |
| 6, N2 (giữ khóa bí mật, không lộ giá trị) | Đạt | `plugin_settings.rs` (`reconcile` chỉ xóa khóa không còn/đổi sang thường, không đọc giá trị); `PL28-04`, `PL28-11`, `PL28-12`, `PL28-17`, `PL28-27`, `PL28-30` |
| 7, 28 (giữ trạng thái bật/tắt & `disabled_owner`) | Đạt | `plugins.rs` (`State` / `plugins.json`, `disabled_owner`); `PL28-05`, `PL28-09` |
| 8, 9 (thay tệp, bản cũ vào Thùng rác) | Đạt | `plugins.rs` (`replace_from` hoán đổi + `remover.remove`); `PL28-04`, thử nghiệm CLI `TrashRemover` thật (`PL28-M3`) |
| 10, 42 (trùng chính bản cũ vs plugin khác bật/tắt + gợi ý) | Đạt | `plugins.rs` (`install_check_excluding`, `Clash.rename_hint`); `PL28-06` |
| 11, N4 (bản mới hỏng giữ nguyên bản cũ, sạch `plugins.tmp`) | Đạt | `plugins.rs` (`TmpGuard`, dọn `plugins.tmp`); `PL28-03`, `PL28-07`, `PL28-28`, `PL28-34` |
| 12, 41, N3 (hoán đổi nguyên tử, rollback khi `Remover` lỗi, `reconcile` chạy sau cùng) | Đạt | `plugins.rs` (`plugins.tmp/<id>` ↔ `plugins.tmp/old/<id>`, `reconcile` sau `remover.remove`); `PL28-08` |
| 13, 39 (cài đè plugin đang `Status::Error`) | Đạt | `plugins.rs` (`failed`, `old_version: None`), `plugins_page.rs` (`plugins.replace_old_unknown`); `PL28-09`, `PL28-36` |
| 15 (kết quả cài đè đủ thông tin) | Đạt | `plugins.rs` (`ReplacePreview`, `ReplaceReport`), `bin/ahw.rs`, `plugins_page.rs`; `PL28-10`, `PL28-23`, `PL28-29` |
| 16, 17, 18 (giữ/mặc định/bỏ cài đặt thường) | Đạt | `plugin_settings.rs` (`reconcile`), `process_env`; `PL28-10`, `PL28-20` |
| 19, 20, 21, 22 (xóa bí mật bỏ/đổi kiểu, đặt lại giá trị thường không hợp lệ) | Đạt | `plugin_settings.rs` (`preview_reconcile`, `reconcile`); `PL28-11`, `PL28-12`, `PL28-20` |
| 24, 26 (không sửa `workflow.json`, đếm module bỏ & workflow dùng) | Đạt | `plugins.rs` (`usage_of_kinds`, `removed_blocks`); `PL28-13`, `PL28-24`, `PL28-30` |
| 25, 29 (workflow đang mở / job đỗ dùng ngay bản mới) | Đạt | `Host`, `Engine`, `PluginEnv` đọc động theo `Context` + `Rev`; `PL28-14`, `PL28-16`, `PL28-33` |
| 27, 34 (chặn khi workflow chạy hoặc listener sống) | Đạt | `plugins.rs` (`running_workflows`, `InstallError::Busy`); `PL28-15`, `PL28-25`, `PL28-32` |
| 30, 31, 32 (Trang Plugin: `Step::Replace`, `ReplaceCard`, cảnh báo & giữ bí mật) | Đạt | `plugins_page.rs` (`Step::Replace`, `ReplaceCard`), `strings.rs`; `PL28-29`, `PL28-30` |
| 33 (Hủy/Xác nhận cài đè, tăng `Rev`, xóa trống `path`) | Đạt | `plugins_page.rs` (`Plugins::answer`, `PluginsPage` `changed(yes)` -> `Rev::bump`); `PL28-31`, `PL28-33` |
| 35 (lỗi lúc preview hoặc confirm hiện trên `plugins-error`) | Đạt | `plugins_page.rs` (`begin_install`, `answer`); `PL28-34` |
| 36 (a11y, bàn phím, theme, 375 px, chữ "module") | Đạt (tự động), **chưa mở cửa sổ desktop** | `a11y.rs` (`pl28_35`), `plugins_page.rs` (`break-words`, `break-all`, biến theme CSS), `strings.rs` (`g6a_01`); `PL28-35`, `v39_03`, `v39_04` |
| 37 (nhật ký `replace_plugin`) | Đạt | `command.rs` (`replace_plugin_as`); `PL28-17`, `PL28-23`, `PL28-27` |
| 38, 43 (trợ lý AI `install_plugin` với `replace`) | Đạt | `assistant/tools.rs` (`Level::Ask`, `describe_install`, `replace_plugin_as`); `PL28-26`, `PL28-27`, `PL28-28` |
| N1 (không sửa test đã khóa) | Đạt | Không sửa `pl06_install.rs`, `pl08_zip.rs`, `pl10_remove.rs`, `pl25_cli.rs`, `pl19` |
| N6 (plugin khác chạy y như trước) | Đạt | `PL28-18` và toàn bộ bộ test plugin cũ xanh |

## Kiểm tay (bảng Tay của tests.md)

- **PL28-M1 (chưa kiểm trực tiếp trên cửa sổ app desktop):** môi trường chạy tự động không có điều khiển cửa sổ desktop native; đã kiểm phần cấu trúc HTML/ARIA/bàn phím (`pl28_35`), class xuống dòng (`break-words`, `break-all`), biến theme và CSS (`v15_02`, `v39_03`, `v39_04`). Cần PO kiểm trực quan nhanh thẻ `ReplaceCard` ở theme sáng/tối và độ rộng 375 px trên bản app.
- **PL28-M2 (chưa kiểm trực tiếp trên cửa sổ app desktop):** đã kiểm từng phần ở lõi (`PL28-14`, `PL28-15`, `PL28-16`) và render `PluginSettingsPage` sau cài đè (`PL28-33`), cùng `Rev::bump` tới `main.rs`, `palette.rs`, `inspector.rs`, `plugin_tab.rs`, `settings.rs`. Cần PO bấm thử thực tế với `plugins-mau/nghe-mau` trên app.
- **PL28-M3 (đạt phần CLI, chưa bấm phần UI trên cửa sổ thật):** đã chạy `ahw.exe plugin install --replace` trực tiếp với `TrashRemover` thật trên thư mục dữ liệu tạm; bản cũ vào Thùng rác thành công, `plugins.tmp` rỗng (`tmp_items=0`), `settings.json` còn nguyên, `ActionLog` ghi `replace_plugin`.

## Ràng buộc & Ghi chú

- Bốn tệp của G8 (`crates/ahw-app/src/plugin_tab.rs`, `files_dock.rs`, `files_model.rs`, `crates/ahw-core/src/plugin_tab.rs`): **không chạm** (đã đối chiếu qua `git diff --name-only origin/staging..HEAD`).
- Thứ tự PR vào `staging` (không tự gộp, chờ PO duyệt/gộp):
  1. PR #446 (`docs/g9-cai-de-plugin` — tài liệu bước 1 đến 7)
  2. PR #450 (`feat/g9-b1-loi-cai-de` — B1 Lõi, Closes #447)
  3. PR #453 (`feat/g9-b2-cli-tro-ly` — B2 CLI & Trợ lý AI, Closes #451)
  4. PR #455 (`feat/g9-b3-giao-dien` — B3 Giao diện Trang Plugin, Closes #454)
  5. PR B4 (`feat/g9-b4-converge` — Bước 9 `converge.md`, Closes #456, #435)
- `docs/folder-map.json` giữ nguyên để cập nhật trên `main` sau khi gộp theo `AGENTS.md`.
