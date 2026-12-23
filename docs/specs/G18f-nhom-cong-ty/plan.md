# Kế hoạch G18f: nhóm công ty

Spec: [spec.md](spec.md) (PO đã duyệt 23/12/2026). Mã: `ahw-ohta-ontology` (kho) và `ahworkflow` (màn hình), mỗi nơi nhánh `feat/nhom-cong-ty`.

## Quyết định

- **Kho cũ vẫn đọc được.** Các trường mới của câu trả lời đều có giá trị mặc định, nên app mới chạy được với kho chưa nâng cấp.
- **Nhóm là một dòng trong cây**, id dòng là `nhom:{id}`, nên không trùng với tên công ty.
- **Phạm vi quy chuẩn** tính ở một chỗ (`Owner::aim`), dùng cho cả khung nhóm và khung chi nhánh.
- **Mũi tên** của công ty giữ câu đọc cũ; nhóm có câu riêng.
- **"Chỉ chi nhánh này"** chỉ gửi đi khi ô khách có chữ.

## Việc

1. `ahw-core/src/plugin_kho.rs`: đọc nhóm, thành viên, việc chờ. Test `g18f_nhom_cong_ty.rs`.
2. `ahw-app/src/plugin_kho.rs`: cây, khung nhóm, ô "Áp dụng cho", "Cần xác nhận". Test trong tệp.
3. fmt, clippy, test; xem app thật hai nền và 375px; mở PR.
