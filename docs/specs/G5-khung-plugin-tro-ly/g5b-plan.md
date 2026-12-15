# G5b: Plugin, plan (bước 3)

Trạng thái: **các quyết định mở do AI chốt theo ủy quyền của PO (2026-12-13/14: "hãy tự làm và đưa ra quyết định")**; PO muốn đổi điểm nào thì sửa thẳng ở mục "Quyết định" và báo robot. Làm theo `spec.md` mục G5b (phạm vi 6 đến 11, tiêu chí 5 đến 8) và các quyết định Q2, Q4, Q5, Q6, Q14. Đọc code tại `staging` a0eda4c.

## Quyết định (AI chốt, có lý do)

- **D1. Trang quản lý Plugin là một trang của Cài đặt, không phải mục thanh trái.** Spec mục 6 viết "thanh trái có mục Plugin". Test khóa `shell.rs` (đếm `nav-item` bằng 2) sẽ vỡ nếu thêm mục thanh trái cố định, và một mục không có gì để mở là nút giả. Cách làm: Cài đặt có trang **Plugin** (danh sách, cài, gỡ, bật tắt) và, dưới nó, mỗi plugin có khai báo `[[setting]]` được một trang riêng "Plugin: tên". Thanh trái chỉ có thêm mục khi một plugin khai báo `[[tab]]` (D6), nên khi không có plugin nào thì thanh trái đúng như hiện nay và test khóa giữ xanh.
- **D2. Siêu dữ liệu plugin.** `plugin.toml` thêm bảng `[plugin]` tùy chọn: `title`, `version`, `description`. Mã (id) của plugin là **tên thư mục** trong `plugins/`; không có `[plugin]` thì hiện tên thư mục. Plugin cũ không đổi gì.
- **D3. Bật tắt lưu ở `<data>/plugins.json`** (`{"disabled":["tên"]}`, ghi nguyên tử). Mặc định mọi plugin bật. Lý do: không đụng thư mục plugin (cài đặt riêng của plugin vẫn ở `plugins/<tên>/settings.json` như `decisions.md`).
- **D4. Cài từ thư mục hoặc `.zip`** (Q4) bằng crate `zip` (thêm vào `ahw-core`, chỉ đọc). Chống zip-slip (đường dẫn thoát khỏi thư mục đích), giới hạn 1000 mục và 50 MB sau giải nén. Cài là **thử rồi mới giữ**: chép vào thư mục tạm, đọc `plugin.toml`, đăng ký thử; trùng tên khối hoặc công cụ với plugin khác (Q14) hoặc lỗi cú pháp thì xóa bản thử và báo nêu tên trùng, không có gì đổi. Tên thư mục đích lấy từ tên thư mục nguồn hoặc tên file zip, chỉ gồm `a-z 0-9 - _`; trùng tên thư mục đã có thì từ chối (không ghi đè).
- **D5. Gỡ vào Thùng rác** (crate `trash`, đã có), sau khi hủy đăng ký. Cả thư mục plugin và cài đặt của nó đi cùng. Khóa bí mật của plugin lưu ở kho (D7) bị xóa luôn.
- **D6. `[[tab]]` hiện kết quả JSON theo kiểu cố định**, plugin không tự vẽ HTML: `table`, `list`, `text`; cộng nút gọi lệnh (`actions`). Khai báo: `name`, `title`, `command` (một đối số mỗi phần tử, cùng giao thức tiến trình G3). App chạy lệnh (hết giờ 30 giây), đọc JSON `{ "view": "table"|"list"|"text", ... }` và vẽ. Chưa có kiểu thứ tư; thêm khi plugin Đơn hàng thật cần (đã ghi ở "Chỗ chưa chắc" của spec).
- **D7. Khóa bí mật của plugin** (`kind = "secret"` của `[[setting]]`) lưu ở kho khóa của G5a (`plugin:<tên>:<khóa>`), **không** ở `settings.json`. Truyền cho tiến trình plugin bằng biến môi trường của đúng tiến trình đó, không ghi ra nhật ký (che bằng `redact`).
- **D8. Nạp lại nóng.** Một dịch vụ `PluginManager` giữ `Registration` của từng plugin; bật tắt, cài, gỡ chỉ thêm hoặc bỏ đăng ký của plugin đó, workflow đang mở không phải mở lại. Bảng khối và Inspector đọc `registry::kinds` mỗi lần vẽ, nên một tín hiệu `plugins_rev` trong app đủ để làm mới.
- **D9. Khối của plugin đã tắt.** Engine đã xử lý loại khối chưa đăng ký bằng lỗi "unknown block type" của khối (job vào hàng đợi, khối tạm dừng, không mất job; `engine.rs` dòng 591, 833). G5b chỉ đổi **câu chữ**: nếu loại khối thuộc một plugin đang tắt thì lỗi nêu "plugin `<tên>` đã tắt" và Inspector hiện cùng câu đó kèm nút "Bật plugin". Không thêm trạng thái mới.
- **D10. Plugin mẫu "don-mau"** ở `plugins-mau/don-mau/` (đổi từ `examples/plugins/don-mau/` với chấp thuận của PO trong chat, 2026-12-14: test khóa `v11_09` coi mọi thư mục con của `examples/` là workflow) có một khối, một công cụ, hai mục cài đặt, một `[[tab]]` (bảng đơn giả); dùng cho test và bước 9, không cài sẵn.

## 1. Cấu trúc mã

| Chỗ | Việc |
|---|---|
| `ahw-core/src/plugin.rs` | `Manifest` thêm `[plugin]`, `[[setting]]`, `[[tab]]` (mặc định rỗng; plugin cũ chạy y nguyên); `load` trả `Loaded { regs, info }` (hàm `load` hiện có giữ chữ ký, thêm `load_info`) |
| `ahw-core/src/plugins.rs` (mới) | `PluginManager`: `list`, `install_dir`, `install_zip`, `remove`, `set_enabled`, `reload`; `PluginInfo`; `plugins.json` |
| `ahw-core/src/plugin_settings.rs` (mới) | `SettingDecl`, `SettingKind`, `load_values`, `save_value` (có kiểm kiểu), `env_for(plugin)` (kể cả khóa bí mật từ kho), giá trị mặc định |
| `ahw-core/src/plugin_tab.rs` (mới) | `TabDecl`, `run_tab(plugin, tab, action) -> TabView` (phân tích JSON, kiểm cấu trúc, cắt cỡ) |
| `ahw-core/src/plugin.rs` (`run_process`) | thêm `AHW_SETTING_<KHÓA>` vào môi trường của tiến trình khối và công cụ của plugin đó |
| `ahw-core/src/command.rs` | lệnh `install_plugin`, `remove_plugin`, `set_plugin_enabled`, `set_plugin_setting` (ghi `actions.jsonl` của G5a) |
| `ahw-app/src/plugins_page.rs` (mới) | trang Plugin và trang "Plugin: tên" tự vẽ từ `[[setting]]` |
| `ahw-app/src/plugin_tab.rs` (mới) | vẽ ba kiểu kết quả và nút lệnh; mục thanh trái cho `[[tab]]` |
| `ahw-app/src/settings.rs`, `shell.rs`, `strings.rs`, `inspector.rs`, `palette.rs` | trang mới, mục thanh trái động, chữ, ghi chú "plugin đã tắt", làm mới khi `plugins_rev` đổi |
| `ahw-core/src/bin/ahw.rs` | `ahw plugin list|install|remove|enable|disable` (cùng lớp lệnh) |

Crate mới: `zip` (đọc zip, tắt các tính năng nén không dùng nếu được). Không thêm crate chạy mạng.

## 2. Định dạng `plugin.toml` thêm

```toml
[plugin]            # tùy chọn
title = "Đơn mẫu"
version = "0.1.0"
description = "Dữ liệu đơn giả để thử chỗ cắm"

[[setting]]         # 0..n; kind: text | number | bool | choice | dir | secret
key = "so_dong"
label = "Số dòng hiện"
kind = "number"
default = 10
min = 1
max = 100
description = "Số đơn hiện trong tab"

[[setting]]
key = "che_do"
label = "Chế độ"
kind = "choice"
choices = ["nhanh", "day-du"]
default = "nhanh"

[[tab]]             # 0..n
name = "don"
title = "Đơn hàng"
command = ["python", "tab_don.py"]
```

Kết quả của lệnh tab (JSON ra stdout): `{ "view": "table", "columns": ["Mã","Trạng thái"], "rows": [["A1","Mới"]], "actions": [{"label":"Làm mới","command":["python","tab_don.py","--lam-moi"]}] }`, hoặc `{"view":"list","items":[{"title":"…","subtitle":"…"}]}`, hoặc `{"view":"text","text":"…"}`. Tối đa 500 hàng, 1 MB; quá thì cắt và báo. `actions[].command` chỉ được trỏ tới chương trình trong thư mục plugin hoặc trên `PATH`, như khối.

## 3. Cài đặt của plugin (phạm vi 9)

- Giá trị lưu ở `plugins/<tên>/settings.json` (`{ "key": value }`); khóa `secret` lưu ở kho (D7). Đọc lúc chạy mỗi lần (đổi là có hiệu lực ngay, không cần nạp lại).
- Kiểm kiểu khi lưu: `number` trong `min`..`max`; `choice` phải thuộc `choices`; `bool`; `dir` là chuỗi đường dẫn (kiểm tồn tại là mềm: cảnh báo, không chặn); `text`. Sai thì báo lỗi nêu khóa, không lưu.
- Biến môi trường của tiến trình: `AHW_SETTING_<KHÓA VIẾT HOA>`, giá trị `bool` là `1` hoặc `0`.
- Trang "Plugin: tên" dùng cùng cách vẽ với form cấu hình khối (`FieldKind`) khi có thể; khóa `secret` vẽ ô che chữ, "Hiện" và "Xóa" như thẻ model (G5a). Hoàn tác như các trang khác, trừ khóa.

## 4. Cài, gỡ, bật tắt (phạm vi 7, 8)

- `install_dir(src)` và `install_zip(file)`: theo D4. Sau khi giữ, gọi `reload` để đăng ký. Việc "hỏi trước": giao diện hiện thẻ xác nhận nêu tên, phiên bản, số khối và công cụ plugin sẽ thêm, và **các lệnh nó sẽ chạy** (đọc từ `command` của `[[block]]`, `[[tool]]`, `[[tab]]`) để người dùng thấy plugin chạy chương trình gì trước khi cài.
- `remove(name)`: hủy đăng ký, hỏi xác nhận (nêu số khối đang dùng trong workflow, quét `workflows/*/workflow.json`), chuyển thư mục vào Thùng rác, xóa khóa bí mật của plugin. Workflow đang dùng khối của nó vẫn mở được; khối hiện lỗi "loại khối chưa đăng ký" như D9.
- `set_enabled(name, bool)`: cập nhật `plugins.json`, bỏ hoặc thêm đăng ký của riêng plugin đó.
- Mọi lệnh ghi `actions.jsonl` (G5a) với `by` đúng; lệnh cài và gỡ là mức "hỏi trước" cho Trợ lý (G5d).
- Lỗi nạp (toml sai, trùng khối) không làm chết app: plugin đó hiện ở danh sách với trạng thái "Lỗi" và lý do; các plugin khác vẫn nạp (hiện `load_dir` dừng ở lỗi đầu tiên; đổi thành gom lỗi, giữ hàm cũ cho test khóa).

## 5. Thứ tự làm và test

| # | Việc | Phụ thuộc | Test (khóa ở `g5b-tests.md`) |
|---|---|---|---|
| P1 | Manifest mở rộng: `[plugin]`, `[[setting]]`, `[[tab]]`; `load_info`; gom lỗi từng plugin | | PL-01, PL-02 |
| P2 | `PluginManager`: `list`, `set_enabled`, `reload`, `plugins.json`, câu chữ "plugin đã tắt" | P1 | PL-03, PL-04, PL-05 |
| P3 | Cài từ thư mục và zip (thử rồi giữ, zip-slip, trùng tên), gỡ vào Thùng rác | P2 | PL-06 đến PL-10 |
| P4 | `plugin_settings.rs`: kiểu, lưu, biến môi trường, khóa bí mật | P1, G5a T3 | PL-11 đến PL-14 |
| P5 | `plugin_tab.rs`: chạy lệnh tab, phân tích ba kiểu, cắt cỡ, lỗi | P1 | PL-15 đến PL-17 |
| P6 | Trang Plugin và "Plugin: tên" (danh sách, bật tắt, cài, gỡ, cài đặt tự vẽ) | P2, P3, P4, G5a T4 | PL-18 đến PL-21 |
| P7 | Mục thanh trái và vùng tab của plugin; làm mới nóng; Inspector khối plugin tắt | P2, P5 | PL-22 đến PL-24 |
| P8 | `ahw plugin ...`, plugin mẫu `don-mau`, ghi nhật ký thao tác, bàn phím, CSS, ảnh, bước 9 | tất cả, G5a T5 | PL-25 đến PL-28 |

P1, P4 (sau G5a T3), P5 làm song song được sau P1.

## 6. Rủi ro và điều chưa chắc

- **Plugin chạy chương trình bất kỳ** (đã là bản chất của plugin ở G1). Biện pháp ở G5b: thẻ xác nhận cài nêu mọi lệnh sẽ chạy; không tải từ mạng; zip chống zip-slip. Ký số và hộp cát là việc sau.
- **Nạp lại khi workflow đang chạy:** bỏ đăng ký một loại khối giữa lúc có job đang chạy khối đó: tiến trình đang chạy chạy xong (nó đã giữ `Arc<BlockType>`), job kế tiếp vào khối đó gặp lỗi D9. Test PL-05 khẳng định không mất job.
- **`zip` thêm thời gian biên dịch:** đo trước và sau (như T1 của G4); nếu quá 20 giây thì cân nhắc tắt tính năng không dùng.
- **Hai trang cùng sửa `Page::ALL`** với G5a (T2, T6, T8 của máy 2 và máy 1): thứ tự vào `staging` quyết định ai rebase; thêm trang vào cuối danh sách để giảm xung đột.
