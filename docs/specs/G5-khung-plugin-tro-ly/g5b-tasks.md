# Tasks G5b (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc một nhánh, một PR vào `staging`. Test mã `PL-..` ở `g5b-tests.md`. Viết test trước, rồi mới viết code; không sửa test khóa. Cần G5a đã vào `staging` ở các chỗ ghi phụ thuộc.

## Lõi
- **P1.** `plugin.rs`: `Manifest` thêm `[plugin]`, `[[setting]]`, `[[tab]]` (mặc định rỗng); `load_info`; gom lỗi từng plugin (hàm `load_dir` cũ giữ nguyên). Test PL-01, PL-02.
- **P2.** `plugins.rs`: `PluginManager` (`list`, `set_enabled`, `reload`, `plugins.json`), câu chữ lỗi "plugin `x` đã tắt" ở engine. Test PL-03, PL-04, PL-05.
- **P3.** Cài từ thư mục và zip (crate `zip`, thử rồi giữ, zip-slip, giới hạn, tên đích), `remove` vào Thùng rác qua `Remover`. Đo thời gian biên dịch trước và sau khi thêm `zip`. Test PL-06 đến PL-10.
- **P4.** `plugin_settings.rs`: kiểu, lưu, kiểm, biến môi trường, khóa bí mật qua kho (sau G5a T3). Test PL-11 đến PL-14.
- **P5.** `plugin_tab.rs`: chạy lệnh tab, ba kiểu, cắt cỡ, action. Test PL-15 đến PL-17.

## Giao diện
- **P6.** Trang Plugin và "Plugin: tên" (danh sách, công tắc, cài, gỡ, thẻ xác nhận, trang cài đặt tự vẽ). Cần G5a T4 (ô khóa bí mật). Test PL-18 đến PL-21.
- **P7.** Mục thanh trái và vùng tab của plugin, làm mới nóng, Inspector và ngăn Thêm khối với plugin tắt. Test PL-22 đến PL-24.

## Hoàn thiện
- **P8.** `ahw plugin ...`, plugin mẫu `examples/plugins/don-mau/`, ghi `actions.jsonl` (sau G5a T5), bàn phím, CSS (`node tools/app-css/build.mjs`), chuỗi, hai theme, 1000 x 640 và 375 x 700, ảnh chụp app thật vào `converge.md`; bước 9 chạy tay theo `g5b-tests.md`. Test PL-25 đến PL-28.

## Chia việc hai máy
Phụ thuộc: P2 ← P1; P3 ← P2; P4 ← P1 và G5a T3; P5 ← P1; P6 ← P2, P3, P4 và G5a T4; P7 ← P2, P5; P8 ← tất cả và G5a T5.

| Máy | Việc theo thứ tự |
|---|---|
| **Máy 2** | P1 → P2 → P3 → P5 (lõi quản lý và tab) |
| **Máy 1 (robot)** | P4 → P6 → P7 → P8 (cài đặt plugin, giao diện, hoàn thiện), sau khi G5a T3 và T4 vào `staging` |

## Soát lệch (bước 6)
- Spec mục 6 (trang Plugin) → plan D1 → P6; **lệch đã sửa:** spec nói "thanh trái có mục Plugin", plan chốt là trang trong Cài đặt vì test khóa `shell.rs` đếm hai `nav-item` (D1); đã ghi vào mục "Bổ sung từ G5b" của `spec.md`.
- Mục 7 (cài, gỡ) → plan §4, D4, D5 → P3, P6; tiêu chí 5 → PL-06 đến PL-10, PL-19, PL-20, PL-25.
- Mục 8 (bật tắt, nạp lại, khối của plugin tắt) → D8, D9 → P2, P7; tiêu chí 6 → PL-04, PL-05, PL-24.
- Mục 9 (trang cài đặt của plugin) → plan §3 → P4, P6; tiêu chí 7 → PL-11 đến PL-14, PL-21.
- Mục 10 (`[[tab]]`) → D6 → P5, P7; tiêu chí 8 → PL-15 đến PL-17, PL-22, PL-23.
- Mục 11 (không làm hook ngầm, không form tạo plugin) → không có việc, ghi ở `spec.md` Q5, Q6.
- Mục 21 (chỗ cắm cho Đơn hàng, plugin mẫu) → D10 → P8; PL-27.
- Tiêu chí 17 (bàn phím, hai theme, không nút giả) → PL-26 và kiểm tay.
- **Không còn lệch.** Không có việc nào không có test, không có test nào không có việc.
