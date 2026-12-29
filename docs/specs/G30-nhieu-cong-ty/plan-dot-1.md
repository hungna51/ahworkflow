# G30 đợt 1: nhiều công ty. Plan, checklist, việc

Ngày: 28/12/2026. Spec: [spec.md](spec.md), PO duyệt ngày 28/12/2026.
Nơi làm: worktree `C:\dev\wt\g30-app`, nhánh `feat/g30-nhieu-cong-ty`, build ở `D:\g30-target`.
Theo quy trình của dự án, tài liệu này không chờ duyệt.

## 1. Hiện trạng trong mã

| Việc | Ở đâu | Ý nghĩa |
|---|---|---|
| Mọi tiến trình của plugin nhận cài đặt qua `AHW_SETTING_*` | `plugin_settings::env_for`, gọi từ hai chỗ: `PluginManager::process_env` (tab) và `PluginEnv::resolve` (công cụ AI, khối) | Chỉ cần đổi hai chỗ này là mọi lệnh kho đi đúng công ty |
| Plugin kho đọc `may_chu`, `khoa_truy_cap`, `chung_chi` | `ohta-plugin` | Đưa ba giá trị của công ty vào đúng ba biến đó thì plugin không phải sửa để chạy nhiều công ty |
| Phiên đơn có bộ công cụ riêng, cố định | `donai/tools.rs::order_session` | Thêm công cụ tra kho ở đây, công ty do app gắn |
| Đơn được nhận diện bằng plugin + nguồn + id | `donai/order.rs::OrderRef` | Đủ để gắn nguồn hoặc từng đơn với công ty |
| Tab giữ trạng thái trong component `Loaded` | `plugin_tab.rs` | Đặt `key` có mã công ty: đổi công ty là bỏ component cũ, câu trả lời muộn rơi theo |
| Cài đè plugin mà đổi một ô từ chữ sang bí mật thì xóa giá trị cũ | `plugin_settings::reconcile` | Phải chuyển khóa trước khi plugin bản mới đổi kiểu ô |

## 2. Cách làm

### Lõi: `ahw-core/src/cong_ty.rs`

- Tệp `<dữ liệu AHW>/cong-ty.json`, ghi bằng `write_atomic`, khóa ghi như `donai/settings.rs`:

  ```json
  { "ban": 1, "dang_xem": "<mã>",
    "ds": [{ "ma": "<mã app cấp>", "ten": "OHTA", "nganh": "Tấm kim loại", "ma_kho": null,
             "tri_thuc": { "noi": "chu", "plugin": "ohta-kho", "dia_chi": "https://…", "chung_chi": "…" },
             "du_lieu": { "noi": "cung" } }],
    "nguon": [["teams", "<tên nguồn>", "<mã>"]],
    "don": [["<khóa đơn>", "<mã>"]] }
  ```

  `noi`: `chu` (máy chủ), `cung` (cùng chỗ). Đợt 3 thêm `may`. Tệp có giá trị lạ thì báo, không ghi đè.
- Khóa ở kho khóa Windows, tên `cong-ty:<mã>:khoa`.
- **Plugin kho** là plugin khai đủ ba ô `may_chu`, `khoa_truy_cap`, `chung_chi`. Không so tên `ohta-kho`.
- `env_of(plugin, công ty)`: lấy cài đặt của plugin, thay ba biến bằng của công ty, thêm khóa vào danh sách phải che. Không có công ty thì **bỏ hẳn** ba biến, plugin sẽ báo chưa điền.
- `cua_don(OrderRef)`: đơn chọn riêng, không có thì theo nguồn, không có nữa thì `None`.
- Tính năng chuyển: chạy một lần lúc mở app, sau khi nạp plugin. Trình tự: đọc ba ô cũ; `set` khóa; `get` lại so đúng; ghi `cong-ty.json`; xóa `khoa_truy_cap` khỏi `settings.json`. Hỏng trước bước ghi tệp thì chưa có gì đổi. Hỏng sau đó thì lần mở sau thấy đã có công ty cùng địa chỉ, chỉ làm nốt bước xóa.
- Nguồn đơn đang có: `nguon` ghi đích danh các nguồn plugin báo về lúc chuyển. Không hỏi được plugin (mất mạng) thì đặt cờ `nguon_cho: true` và hỏi lại lần sau. Trong lúc chờ, nguồn lạ được coi là của công ty đã chuyển, để đơn đang chạy không dừng.

### Chuỗi kết nối bảng giá

- Ô `ket_noi_bang_gia` của plugin Làm đơn OHTA đổi `text` sang `secret`. Lớp lệnh cài đè (`command::replace_plugin_as`) chép giá trị chữ sang kho khóa **trước** khi thay thư mục. Mọi plugin đổi một ô từ chữ sang bí mật đều được hưởng. `reconcile` vẫn xóa chữ thường khỏi tệp như cũ, nên không phải sửa test `pl28` đang khóa.

### Công cụ AI

- `ToolDef` của plugin kho: `Tools::specs` thêm ô `ahw_cong_ty` vào `input_schema` (có tiền tố `ahw_` để không trùng ô của plugin: công cụ `cong_ty` của kho OHTA đã có ô `cong_ty` là khách hàng). Lúc gọi, app lấy ô này ra, chọn công ty rồi mới chạy. Một công ty thì ô này được bỏ trống. Từ hai công ty mà bỏ trống thì trả lỗi kèm tên các công ty.
- Kết quả bọc thêm `cong_ty: "<tên>"`.
- Phiên đơn: thêm các công cụ `level = "read"` của plugin kho, không có ô `ahw_cong_ty`; có ai truyền vào thì từ chối. Công ty đọc một lần khi mở phiên và ghi vào thư mục chat của đơn.
- Công cụ mới của trợ lý: `company_list`, `company_save`, `company_remove`, `company_assign`, `company_show`. `set_key` thêm `cong_ty`.

### Màn hình

- `settings::Page::Companies` ("Các kho"), theo mẫu G29.
- Đầu hai tab kho: thanh công ty gồm tên, ngành, trạng thái; từ hai công ty thì là ô chọn.
- `ALWAYS` bỏ, thay bằng điều kiện ở điều 27 của spec. Các chỗ gọi `"ohta-kho"` trong `main.rs` lấy plugin kho của công ty đang xem.
- Đơn chưa có công ty: `Service::hand` không mở phiên, báo chuông; tab AI của đơn hiện ô chọn.
- Quy trình `ohta-*` chỉ mở cho đơn của công ty có plugin kho OHTA.
- Người sửa: đọc tài khoản `chu` từ `tab nhan-viec tai-khoan` của plugin Teams, thay `settings.person`.

### Plugin

- `ahw-ohta-ontology`: `trang-thai` trả thêm `ma_kho`, `ten`, `nganh`; tên hiển thị "Kho OHTA" (G29 làm); `khoa_truy_cap` thành `secret`.
- `ahw-ohta-ontology/tools/kho-don`: `kho_don.py` (check hằng ngày) và `khoi_phuc.py` đang đọc thẳng khóa từ `settings.json` của plugin. Thêm `ket_noi.py`: có `cong-ty.json` thì lấy địa chỉ ở đó và khóa ở kho khóa Windows, chưa có thì như cũ. **Cập nhật hai công cụ này cùng lúc với AHW mới.**
- `ahw-plugin-teams`: tên hiển thị "Teams OHTA" (G29 làm). `ahw-plugin-ohta`: `ket_noi_bang_gia` thành `secret`.

## 3. Checklist: spec đợt 1 đã đủ rõ chưa

| Điều | Rõ? | Chỗ phải chọn, và chọn gì |
|---|---|---|
| 6, 8 hai kho | Rõ | Đợt 1 Kho dữ liệu chỉ có "Cùng chỗ" |
| 13 trạng thái | Rõ | Chỉ kiểm khi mở tab, bấm Kiểm tra, hoặc khi một lệnh lỗi; không dò nền |
| 15 mã kho | Rõ | Kho bản cũ không báo mã: bỏ qua bước so |
| 20, 21 chuyển khóa | Rõ | Như mục 2 |
| 22 nguồn đang có | Rõ | Như mục 2, có cờ chờ |
| 27 tab | Rõ | Thay điều 1 và 3 của G20, sửa test G20 tương ứng |
| 30, 31 đơn | Rõ | |
| 32 giá theo công ty | Một phần | Đợt 1 giá vẫn ở plugin Làm đơn OHTA. Vì quy trình và skill `ohta-*` bị chặn với công ty khác, giá OHTA không tới được đơn của họ |
| 34, 35 người sửa | Rõ | Đăng nhập không đọc được lúc mất mạng: dùng tên đọc được gần nhất trong phiên app, chưa có thì chỉ xem |
| 78 trợ lý chung | Rõ | |

Không có chỗ nào phải quay lại hỏi PO.

## 4. Việc

| Việc | Nội dung | Test chính |
|---|---|---|
| V1 | `cong_ty.rs`: tệp, khóa, chọn công ty cho đơn, biến môi trường | `g30_cong_ty` |
| V2 | Chuyển kết nối cũ; cài đè giữ giá trị khi ô đổi sang bí mật | `g30_chuyen`, `pl28` không sửa |
| V3 | Công cụ AI theo công ty; công cụ quản lý công ty; bảng `viec.rs` | `g30_cong_cu` |
| V4 | Phiên đơn: công ty cố định, công cụ tra kho, đơn chưa có công ty | `g30_phien_don`, `order_ai` |
| V5 | Trang Các kho, ô chọn công ty, điều kiện hiện tab, người sửa | test trong `ahw-app` |
| V6 | Ba plugin: mã kho, tên hiển thị, ô bí mật | test của từng repo |
| V7 | So với spec, click thử, hai nền, 375 px | |

Thứ tự bắt buộc khi cài: **AHW trước, plugin sau.** Cài plugin trước thì AHW bản cũ xóa khóa.

## 5. Soát lệch

- Nghiệm thu đợt 1 của spec: 1, 2 do V2; 3, 4 do V1 và V5; 5 tới 7 do V3, V4; 8 (chưa đăng nhập) và 9 (tắt plugin) do V5; 10 do V3. Không mục nào thiếu việc.
- Phiên G28 (lịch) đang gộp vào `main` và đụng `main.rs`, `shell.rs`, `viec.rs`. V5 làm sau khi gộp. Phiên G27 đang sửa `ahw-ohta-ontology`; V6 làm ở worktree riêng, tránh `store.rs` nếu được.
- Trang Các kho theo mẫu G29 chưa được PO duyệt riêng. Làm đúng nội dung spec G30, kiểu dáng theo trang Cài đặt đang có, để G29 xếp lại sau không phải làm lại logic.
