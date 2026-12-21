# Kế hoạch: Quy tắc tự động (Auto) cho bảng đơn

Bước 3 (Plan) của quy trình spec-driven. Làm theo `spec.md` và `mau-cho-ai.md` cùng thư mục.

## Kiến trúc hai repo

### 1. Plugin (`hungna51/ahw-plugin-teams`)

- **Mô-đun lõi `crates/teams-graph/src/auto_rule.rs` (mới, thuần dữ liệu):**
  - `QuyTacAuto { ten, chu_ky_phut, khi, dieu_kien, lam }`.
  - `Khi`: `dinh_ky`, `dong_moi`, `doi_cot { cot }`, `tin_moi { kenh_nguon }`.
  - `DieuKien { cot, op, gia_tri }` với toán tử: `bang`, `khac`, `chua`, `trong`, `khong_trong`, `truoc_hom_nay`, `sau_hom_nay`, `la_hom_nay`.
  - `HanhDong`: `cap_nhat_cot { cot, gia_tri }`, `gui_tin { kenh_dich, noi_dung }`, `chuyen_tiep_tin { kenh_dich }`, `thong_bao { noi_dung }`, `chay_workflow { workflow }`.
  - `SoAuto` lưu ở `auto-rules.json` (tách riêng khỏi `che-do-xem.json`, ghi nguyên tử bằng `ghi_nguyen_tu`), mỗi `list_id` giữ danh sách `MucAuto { quy_tac, bat, tam_dung_loi, loi_lien_tiep, da_xu_ly, lich_su (tối đa 50), lan_cuoi }`.
  - Kiểm nghiêm ngặt: `ten` 1–80 ký tự không trùng trong cùng nguồn, `chu_ky_phut >= 1` (mặc định 5), `lam` 1–5 phần tử, toán tử hợp kiểu cột, không code/regex tự do.
  - Quy tắc mới thêm **luôn `bat: false`**, kể cả khi JSON có ghi `bat: true`.
  - Chống trùng theo khóa `da_xu_ly` (mã đơn hoặc mã tin); tự tạm dừng khi `loi_lien_tiep >= 3`.
- **Lệnh CLI `teams-plugin tab auto [nguon]` (`crates/teams-plugin/src/tab_auto.rs`):**
  - `thao_tac`: `ds`, `kiem`, `them`, `sua`, `bat`, `xoa`, `chay_thu`, `chay`.
  - `chay_thu`: đánh giá điều kiện, trả về danh sách dự kiến tác động, **không ghi SharePoint, không gửi tin, không gọi workflow, không ghi `da_xu_ly`**.
  - `chay`: đánh giá và thực thi `cap_nhat_cot`, `gui_tin`/`chuyen_tiep_tin` (qua Graph client hiện có); trả `thong_bao` và `workflow_goi` để app hiển thị thông báo và gọi workflow nội bộ; ghi `lan_cuoi`, `lich_su` và `da_xu_ly`.
  - Tệp hỏng: báo lỗi tiếng Việt, không ghi đè.

### 2. App (`hungna51/ahworkflow`)

- **Lõi `crates/ahw-core/src/plugin_auto.rs` (mới, thuần dữ liệu):**
  - `AutoRule`, `AutoRunLog`, `AutoOp`, `auto_command`, `is_auto_command`.
  - `build_ai_prompt(source, cols, workflows)`: dựng prompt từ mẫu `mau-cho-ai.md` kèm cột thật và workflow thật.
  - `PRESETS`: 3 mẫu JSON (`Tự điền ngày`, `Chuyển tiếp chat`, `Báo workflow`).
- **Giao diện `crates/ahw-app/src/plugin_auto.rs` (mới):**
  - `AutoPanel` mở cạnh `FiltersPanel` / `ColorPanel` (chỉ 1 trong 3 panel mở cùng lúc; đóng bằng nút hoặc Esc).
  - Thẻ quy tắc: tên đậm, checkbox `"Máy này tự chạy cho <nguồn>"`, `"Lần gần nhất: DD/MM HH:mm — <tóm tắt>"`, cảnh báo nếu tạm dừng sau 3 lỗi liên tiếp, nút `Chạy thử`, `Chạy ngay`, `Lịch sử` (50 lần), `Sửa JSON`, `Xóa`.
  - Hộp thêm/sửa JSON: nút chèn mẫu nhanh, nút **`Sao chép mẫu cho AI`** (ghi clipboard), nút `Kiểm tra` và `Lưu`.
- **Tích hợp `crates/ahw-app/src/plugin_bang.rs`:**
  - Thêm nút tia sét `ToolButton` (`data-role="orders-auto"`, chú thích `"Tự động (Auto)"`) cạnh Nhóm, Sắp xếp, Filters, Màu sắc.
  - Chạy định kỳ khi app đang mở cho các quy tắc `bat == true` của nguồn (khóa chống chạy chồng).
  - Cập nhật `docs/specs/G14-v2/hop-dong.md` mục **"Quy tắc tự động (Auto)"**.

## Kiểm thử

- Plugin (`teams-graph`, `teams-plugin`): validator JSON, `bat` luôn `false` khi thêm mới, `khop_dieu_kien` theo ngày/chữ/trống, `da_xu_ly` chống lặp, tự tạm dừng sau 3 lỗi liên tiếp, lịch sử cắt 50, `chay_thu` không ghi gì, tệp hỏng không ghi đè.
- App (`ahw-core`, `ahw-app`): `AutoOp::stdin`, `build_ai_prompt` chứa đúng cột & workflow thật, preset JSON đều parse hợp lệ, nút tia sét & `AutoPanel` render sạch.
