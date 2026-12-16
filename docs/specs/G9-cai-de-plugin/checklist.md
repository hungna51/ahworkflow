# Checklist G9 (bước 4)

Soát `spec.md` và `plan.md` đủ và rõ chưa. Soát bởi AI ngày 2026-12-16; PO/QA duyệt ngày 2026-12-16. Mục ghi "thiếu, đã chốt" là chỗ soát ra và đã bổ sung vào `spec.md` mục F (điều 39 đến 43) và cập nhật `plan.md` (T2, T4, T8, T10).

- [x] Làm gì nói rõ được: cài đè bản mới lên bản cũ từ thư mục hoặc `.zip`, ở Trang Plugin, CLI (`--replace`), và Trợ lý AI (`replace: boolean?`); giữ `settings.json`, khóa bí mật, trần `ahw.max_in_flight` và trạng thái bật/tắt; giữ nguyên `workflow.json`.
- [x] Tám câu hỏi của spec đều đã chốt với PO ngày 2026-12-16 (Q1 đến Q8) và có chỗ xử lý rõ trong `plan.md`.
- [x] Các ràng buộc từ test đã khóa (`pl06`, `pl07`, `pl09`, `pl08`, `pl10`, `pl19`, `pl25`) được bảo toàn (N1): API cài mới không đổi chữ ký và vẫn từ chối `InstallError::Exists` khi không nói rõ cài đè.
- [x] Ràng buộc G8 được tôn trọng: không chạm 4 tệp G8 (`ahw-app/src/plugin_tab.rs`, `files_dock.rs`, `files_model.rs`, `ahw-core/src/plugin_tab.rs`).
- [x] Không có phần giả: mọi hạng mục ngoài phạm vi (tải mạng, tự cập nhật, nút rollback, chuyển đổi giá trị cài đặt, tự sửa workflow, `id` trong `plugin.toml`, cài đè khi đang chạy, CLI dò app đang mở, cài đè hàng loạt) đều ghi rõ ở "Ngoài phạm vi".
- [x] Mỗi điều đo được: mã plugin, `Status`, nội dung `settings.json`, khóa trong `SecretStore` giả, thư mục trong `Remover` giả, `plugins.tmp` rỗng, kết quả `ReplacePreview` / `ReplaceReport`, dòng stdout CLI, dòng nhật ký `replace_plugin`, HTML/a11y của `ReplaceCard`.
- [x] Bí mật không lộ (N2): `reconcile` và `preview_reconcile` chỉ xét tên khóa, tuyệt đối không gọi `store.get(...)`; không ghi bí mật ra tệp, thông báo lỗi, thẻ xác nhận, stdout/stderr hoặc nhật ký.
- [x] Nguyên tử khi lỗi (điều 12, N3, N4): đối chiếu `settings.json` và xóa khóa bí mật chạy cuối cùng sau khi hoán đổi thư mục và gọi `Remover` xong; mọi lỗi trước đó đều giữ hoặc khôi phục nguyên bản cũ và xóa sạch `plugins.tmp`.
- [x] **Thiếu, đã bổ sung (điều 39):** bản cũ đang ở trạng thái lỗi (`Status::Error`) thì không có `PluginInfo` cũ (`old_version` trống, `removed_blocks`/`removed_secrets` rỗng), nhưng vẫn kiểm cài đặt thường trong `settings.json` và giữ nguyên trạng thái tắt trong `plugins.json` nếu có.
- [x] **Thiếu, đã bổ sung (điều 40):** thứ tự cờ ở CLI (`--replace`, `--yes`), từ chối `--yes` khi thiếu `--replace` (mã 2), và trường hợp `--replace` trên plugin chưa cài (`installed <id>`, không cần `--yes`).
- [x] **Thiếu, đã bổ sung (điều 41):** dời `reconcile` xuống cuối (sau `remover.remove`) để nếu `Remover` lỗi và hoàn tác thì không mất cài đặt hay khóa bí mật.
- [x] **Thiếu, đã bổ sung (điều 42):** kiểm thực tế cho thấy `try_load` khi plugin cũ **đang bật** trả `PluginError` chứ chưa trả `InstallError::Clash { name, plugin }`; plan T2 bổ sung tra cứu `entries` để gợi ý đổi tên nguồn (Q5) hoạt động với cả plugin đang bật lẫn đang tắt.
- [x] **Thiếu, đã bổ sung (điều 43):** ghi rõ dạng tham số `&["path:string", "replace:boolean?"]` và hành vi thẻ xác nhận của trợ lý AI cho `install_plugin`.
- [ ] **Chưa kiểm được trước khi làm:** hai điểm ở mục 5 của `plan.md` (tên thư mục vào Thùng rác khi đưa từ `plugins.tmp/old/<id>`, và `PluginSettingsPage` tự vẽ lại ngay khi `Rev` tăng).
- [ ] **Lưu ý câu chữ bước 7:** test giao diện sẽ khóa câu chữ trên `ReplaceCard`, đảm bảo dùng "module" (không dùng "khối") và vừa màn hình 375 px ở cả 2 theme.

## Lệch giữa spec và plan sau khi soát

Không còn. Toàn bộ điều 1 đến 43 và N1 đến N6 đã gắn vào từng PR ở mục 2 của `plan.md`.
