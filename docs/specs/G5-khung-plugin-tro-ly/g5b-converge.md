# G5b: Plugin, converge (bước 9)

Trạng thái: **bản nháp, còn việc chạy tay có khóa thật và Thùng rác thật** (xem "Còn thiếu"). Đối chiếu code với `spec.md` mục G5b và `g5b-tests.md` làm sau khi P8 (#295) vào `staging`. P1 đến P7 đã vào `staging` (P7 là #354).

## Đối chiếu

| Mục | Chứng minh | Còn thiếu |
|---|---|---|
| Manifest `[plugin]`, `[[setting]]`, `[[tab]]` (PL-01, PL-02) | `ahw-core/tests/pl01_manifest.rs` | |
| `PluginManager`: liệt kê, bật tắt nóng, khối của plugin tắt (PL-03 đến PL-05) | `pl03_manager.rs`, `pl05_disabled_block.rs` | |
| Cài từ thư mục và `.zip`, gỡ vào Thùng rác (PL-06 đến PL-10) | `pl06_install.rs`, `pl08_zip.rs`, `pl10_remove.rs` (bộ xóa giả) | Gỡ vào **Thùng rác Windows thật** chưa chạy tay |
| Cài đặt của plugin, khóa bí mật chỉ ở kho (PL-11 đến PL-14, PL-21) | `pl11_settings.rs`, `pl13_env.rs`, `plugins_page.rs` (test) | Mục `plugin:don-mau:*` trong **Credential Manager thật** chưa kiểm tay |
| Tab của plugin: lệnh, ba kiểu hiển thị, cắt cỡ (PL-15 đến PL-17, PL-23) | `pl15_tab.rs`, `ahw-app/src/plugin_tab.rs` (test) | |
| Trang Plugin: danh sách, cài, gỡ, xác nhận có danh sách lệnh (PL-18 đến PL-20) | `plugins_page.rs` (test) | |
| Mục thanh trái, vùng tab, làm mới nóng, Inspector khối plugin tắt (PL-22 đến PL-24) | `shell.rs`, `plugin_tab.rs`, `inspector.rs`, `palette.rs` (test); #354 | |
| `ahw plugin list`, `install`, `remove`, `enable`, `disable` dùng chung lớp lệnh (PL-25) | `pl25_cli.rs`; `ahw.rs::plugin` | `remove --yes` chỉ chạy qua lớp lệnh với bộ xóa giả (`pl28_actions`), không qua dòng lệnh (sẽ đụng Thùng rác thật) |
| Bàn phím và tên truy cập của mọi điều khiển mới (PL-26, tiêu chí 17) | `a11y.rs::pl26_01` đến `pl26_03` | |
| Plugin mẫu `plugins-mau/don-mau/` (PL-27) | `pl27_sample.rs`: nạp, khối chạy qua `ahw`, công cụ gọi bởi khối `ai` với model giả, hai mục cài đặt, tab trả bảng; thư mục mẫu không đổi | Nơi có `python` chạy thẳng `don_mau.py`; **máy không có Python thì chạy bản chép với `ahw-test-plugin`**, nên script mẫu chỉ được kiểm bởi job `check` trên Windows |
| Mọi lệnh plugin ghi `actions.jsonl`, không dòng nào chứa khóa (PL-28) | `pl28_actions.rs`; trang Plugin gọi `*_plugin_*_as` | |

## Chạy tay trên app thật (2026-12-14, Windows 11, dữ liệu tạm, `AHW_SECRETS=memory`)

Ảnh trong `shots/`.

- Plugin mẫu cài sẵn trong thư mục dữ liệu: thanh trái có mục "Đơn hàng"; trang Plugin liệt kê "Đơn mẫu v0.1.0, 1 khối, 1 công cụ, 1 tab" (`p8-plugin-list-dark-1000.png`); trang "Plugin: Đơn mẫu" vẽ hai mục (số và chọn) với mô tả (`p8-plugin-settings-dark-1000.png`).
- Tắt plugin ở trang Plugin: mục "Đơn hàng" biến khỏi thanh trái ngay, không dựng lại cửa sổ; Nhật ký thao tác có dòng `set_plugin_enabled`, "tắt plugin", người dùng (`p8-plugin-off-log-dark-1000.png`).
- Tab của plugin (bảng, văn bản, thẻ lỗi, hai theme, 375 px): ảnh `p7-*` của #354.

## Còn thiếu

- Cài từ `.zip` qua trang Plugin, gỡ và kiểm Thùng rác, khóa bí mật trong Credential Manager: PO chạy tay một lần.
- Chạy `don_mau.py` thật trên máy có Python (CI Windows đã có).
- Ảnh Inspector của khối plugin đã tắt trong app thật (chỉ có test `pl24_...`).
