# G29: so mã với spec

Ngày: 28/12/2026, sửa 29/12/2026 theo kiểu trang Cài đặt của Claude desktop. Mã: PR khung (đã gộp) và PR các trang của `ahworkflow`, PR sau gồm cả kiểu dáng mới của khung; ba PR `plugin.toml`.

| Mục spec | Chỗ làm | Chứng minh |
|---|---|---|
| 1 hộp nổi, cột 760px | `shell.rs`, `cai_dat.css` | `s02_*`; đo trong app: hộp 1024 x 800, cột 760; bấm ra ngoài đóng, kéo từ trong ra không đóng |
| 2, 3 nhóm menu, bánh răng, Bật/Tắt | `settings.rs::GROUPS`, `shell.rs::gear` | `g29_2_*`, `g29_3_*` |
| 4 thanh đầu chạy ngang, đứng yên, Esc | `SettingsFrame`, `KEYS_JS` | `g29_4_*`; cuộn thử 8 trang, Esc khi có hộp hỏi |
| 5 tìm | `settings_ui.rs::find`, `show_row` | `g29_5_*`; gõ "mui gio", "tenant", Ctrl+F |
| 6 lưu ngay, Hoàn tác | `settings_ui.rs::say`, hoàn tác ở từng trang | `g29_6_*` (Trợ lý, Tự nhận đơn, Model); bấm Hoàn tác từng trang và đọc lại tệp |
| 7 dưới 700px | `cai_dat.css`, `inside` | 375, 744, 958, 964, 1284px: 12 trang không cuộn ngang |
| 2a kiểu dáng | `cai_dat.css` | Đo trong app và trên ảnh chụp, bảng dưới |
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

## Đo so với mục 2a (nền tối, tỉ lệ 100%)

| Thành phần | Spec | App |
|---|---|---|
| Hộp, bo góc | 1024 x 800, 16 | 1024 x 800, 16 |
| Thanh đầu, vạch dưới | 44, `#3a3a3a` | 44, `#3a3a3a` |
| Menu, vạch phải | 220, `#303030` | 220, `#303030` |
| Dòng menu, khoảng cách, biểu tượng, cách chữ | 32, 1, 16, 14 | 32, 1, 16, 14 |
| Vạch nhóm: thụt, cách trên dưới | 12, 12 | 12, 12 |
| Hàng một dòng, hàng có mô tả | 53, 69 | 53, 69 (hàng cuối 52, 68 vì không có vạch) |
| Giữa hai phần | 40 | 40 |
| Nút, ô chọn, ô nhập | cao 28 | cao 28 |
| Công tắc | 36 x 20 | 36 x 20 |
| Chữ | 14, dòng 20 | 14, dòng 20 |

## Khác hoặc chưa đủ

- **Núm công tắc:** mẫu HTML đặt núm lệch xuống 1px; app đặt giữa, đúng như ảnh gốc.
- **Chữ đỏ trên nút ở nền tối** (Xóa, Gỡ) sáng hơn mẫu để đọc được trên nền xám.
- **Tên kỹ thuật, đường dẫn** giữ chữ 12 như mẫu, nên hàng có dòng này cao 65.

- **Tên hiện của ba plugin và cách chia phần** chỉ có khi cài bản plugin mới. Cài AHW trước, plugin sau: AHW bản cũ sẽ vẽ "Áp khối lượng tối thiểu" thành ô chữ, dễ điền ngược.
- **Nhật ký:** nút "Hoàn tác việc này" chỉ còn ở đúng dòng hoàn tác được. Trước đây dòng nào cũng có nút nhưng mờ.
- **Xóa model rồi hoàn tác:** model trở lại, khóa đã lưu thì không. Hộp hỏi có nói trước.
- **Trang Các kho** (G30, đã vào `main`) vẽ lại bằng cùng kiểu hàng; việc từng nút làm không đổi. Hỏi trước khi bỏ công ty nay là hộp hỏi chung, Esc đóng được.
- **G31** đã vào `main`: ô số lượt tối đa và phần Rút kinh nghiệm ở trang Trợ lý vẽ lại bằng cùng kiểu hàng, tìm được bằng ô Tìm kiếm.
- Chưa thử: tải và cài bản cập nhật thật, tìm người thật trên Teams, thử kết nối model bằng khóa thật.
