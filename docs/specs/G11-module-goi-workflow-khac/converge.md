# G11: Module gọi workflow khác (bước 9, Converge)

Ngày 16/12/2026. So `spec.md` (điều 1 đến 46) với mã trên nhánh cắt từ `staging` (đã có B1 #505 và B2 #506) cộng B3.

## So spec với mã

| Nhóm điều | Nơi làm | Bằng chứng | Kết quả |
|---|---|---|---|
| 1 đến 8 (kiểu module, cấu hình, cổng đích) | `registry.rs` (`register_run_workflow`), `engine/calling.rs` | `rw_calling` (RW-01 đến RW-11), `rw_command` | Có test, xanh |
| 9 đến 18 (tạo job, không chờ, nhật ký) | `engine/calling.rs`, `events.rs` | `rw_calling` | Có test, xanh |
| 19 đến 24 (vào module nguồn của plugin) | `engine/calling.rs`, `engine/sourcing.rs` | `rw_source` | Có test, xanh |
| 25 đến 28 (gọi chính nó, số lần gọi nối tiếp) | `engine/calling.rs` | `rw_depth`, và `rw_examples` (RW-32) chạy một lời gọi chính nó có điểm dừng | Có test, xanh |
| 29 đến 33 (lỗi cấu hình, không job dở dang/trùng) | `engine/calling.rs` | `rw_calling` (RW-18 đến RW-23) | Có test, xanh |
| 34 đến 39 (giao diện) | `ahw-app`: `palette.rs`, `inspector.rs`, `call_panel.rs`, `canvas/draw.rs`, `strings.rs` | Test của B2 (RW-25 đến RW-31). Chưa bấm thử | **Chưa kiểm trên ứng dụng thật** |
| 40 (workflow mẫu) | `examples/8-goi-workflow/` | `rw_examples` (RW-32), `t15_02`, `v11_09` | Xong |
| 41 đến 46 (vào module có cổng vào) | `engine/calling.rs`, `model.rs` | `rw_calling`, `rw_source` | Có test, xanh |

Tôi không đọc lại từng điều trong mã ở bước này; kết luận dựa vào các test đã khóa của B1, B2 còn xanh trên nhánh này.

## Mẫu `examples/8-goi-workflow/`

- Có 1 lời gọi sang workflow `duoc-goi` (thư mục con cùng tên) và 1 lời gọi chính nó. Lời gọi chính nó dừng vì job được gọi mang dữ liệu không còn là chuỗi nên rẽ ra `done`.
- `t15_02` chỉ chép `workflow.json`, nên không gọi được workflow anh em. Vì vậy `input.json` chỉ chạy nhánh dừng (`xong`); hai lời gọi do `rw_examples.rs` chạy.
- Ba con số 7 thành 8 do PO cho phép ngày 16/12/2026: `n, 7` và `list(..).len(), 7` ở `v11_09`, `names.len(), 7` ở `t15_02`. Không đổi gì khác của hai test.

## Phần chưa kiểm

- RW-M1, RW-M2, RW-M3 (kéo module vào canvas, thuộc tính, theme sáng, theme tối, cửa sổ 375 px, xem nhật ký hai bên): **chưa bấm thử**. Không có ảnh trong `shots/`.
- `cargo test --workspace` và `node tools/app-css/build.mjs --check` chưa chạy ở B3 (B3 không chạm giao diện hay CSS).
- Nhập mẫu vào ứng dụng: người dùng phải nhập riêng thư mục `duoc-goi` thì lời gọi sang workflow khác mới có đích; chưa thử.
