# G29: so mã với spec

Ngày: 28/12/2026. Mã: PR khung và PR các trang của `ahworkflow`; ba PR `plugin.toml`.

| Mục spec | Chỗ làm | Chứng minh |
|---|---|---|
| 1 phủ khung, cột 720px | `shell.rs`, `cai_dat.css` | Ảnh chụp 1280px |
| 2, 3 nhóm menu, bánh răng, Bật/Tắt | `settings.rs::GROUPS`, `shell.rs::gear` | `g29_2_*`, `g29_3_*` |
| 4 đầu trang đứng yên, Esc | `SettingsFrame`, `KEYS_JS` | `g29_4_*`; cuộn thử 8 trang, Esc khi có hộp hỏi |
| 5 tìm | `settings_ui.rs::find`, `show_row` | `g29_5_*`; gõ "mui gio", "tenant", Ctrl+F |
| 6 lưu ngay, Hoàn tác | `settings_ui.rs::say`, hoàn tác ở từng trang | `g29_6_*` (Trợ lý, Tự nhận đơn, Model); bấm Hoàn tác từng trang và đọc lại tệp |
| 7 dưới 700px | `cai_dat.css`, `inside` | 375px: 11 trang không cuộn ngang |
| 8 tới 10 Chung | `AppearancePage`, `LanguagePage`, `UpdatePage` | `e05_*`, `u17_*`, `th0*`, `ac0*` |
| 11 tới 13 Tệp và lưu trữ | `storage_page.rs`, `files_open.rs` | `e24_*`, `fl_g10_*` |
| 14 Nhật ký | `actions_page.rs` | `e17_*`, `e18_*`, `issue_374_*` |
| 15 tới 18 Trợ lý | `assistant_page.rs::AssistantForm` | `as29_*`, `g29_an_old_file_*` |
| 19 tới 21 Model | `models_page.rs` | `g29_19_*`, `a20_*`, `a21_*`, `e27_*` |
| 22, 23 Skill và công cụ | `assistant_page.rs::SkillsForm`, `skill::description` | `as29_*`, `g29_the_description_*` |
| 24 Tự nhận đơn | `donai_settings.rs` | `g29_24_*`, `g19_*` |
| 25 Quản lý plugin | `plugins_page.rs::PluginsView` | `pl18_*` tới `pl20_*` |
| 26, 27 trang plugin | `plugin.rs::SettingView`, `parts` | `g29_27_*`; mở ba `plugin.toml` mới trong app |
| 28 bí mật | `SecretBox` | `pl21_*` |

## Khác hoặc chưa đủ

- **Tên hiện của ba plugin và cách chia phần** chỉ có khi cài bản plugin mới. Cài AHW trước, plugin sau: AHW bản cũ sẽ vẽ "Áp khối lượng tối thiểu" thành ô chữ, dễ điền ngược.
- **Nhật ký:** nút "Hoàn tác việc này" chỉ còn ở đúng dòng hoàn tác được. Trước đây dòng nào cũng có nút nhưng mờ.
- **Xóa model rồi hoàn tác:** model trở lại, khóa đã lưu thì không. Hộp hỏi có nói trước.
- **Trang Kho OHTA** còn ba ô kết nối cho tới khi G30 đưa trang Các kho vào.
- Chưa thử: tải và cài bản cập nhật thật, tìm người thật trên Teams, thử kết nối model bằng khóa thật.
