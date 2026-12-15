# Tasks G5a (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc một nhánh, một PR vào `staging`. Test mã `E-..` ở `g5a-tests.md`. Viết test trước, rồi mới viết code; không sửa test khóa. T1, T3 và T7 độc lập nhau, làm song song được; T9 làm cuối. Phụ thuộc và chia hai máy ở mục "Chia việc hai máy" cuối file.

## Nền
- **T1.** `ahw-core/src/format.rs`: `Display { offset_min, date }`, `fmt_clock`, `fmt_date`, `fmt_datetime`, `day_start`, hàm đọc lệch của máy (qua `chrono`, thay được trong test); `Settings` thêm `utc_offset_min`, `date_format`, `length_unit`, `retention_days` (mặc định, đọc được file cũ); `status::clock_in`. Test E-01 đến E-04, E-28.
- **T2.** Trang "Ngôn ngữ và định dạng" (ô múi giờ, ô lệch tay, định dạng ngày); `Display` thành tín hiệu toàn cục; chuông, nhật ký sự kiện, duyệt, chi phí "Hôm nay" dùng nó. Chuỗi vào `strings.rs`. Test E-05, E-06, E-29.

## Khóa bí mật
- **T3.** `ahw-core/src/secrets.rs`: `SecretStore`, `WinStore` (`keyring`), `MemStore`, `Secret`, `resolve_key`, `default_store()` (chọn `MemStore` khi `AHW_SECRETS=memory`); nối vào `ai/mod.rs`, `provider.rs`, `models.rs` (Thử kết nối). Test E-07 đến E-10, E-30.
- **T4.** Lệnh `set_key`, `delete_key`, `reveal_key`, `key_status`; `remove_model` xóa khóa; điều khiển khóa ở thẻ model (Nhập khóa, Hiện, Xóa khóa, trạng thái); `ahw key set|delete|status`. Test E-11, E-12, E-27.

## Nhật ký thao tác
- **T5.** (sau T4: test E-15 cần lệnh khóa) `ahw-core/src/actions.rs`: `Actor`, `Action`, `ActionLog`; `Editor::as_actor`; ghi ở lệnh sửa luồng, hoàn tác và làm lại, gán model, danh sách model, khóa, lưu giữ và dọn; cảnh báo khi ghi lỗi; `ahw actions`. Test E-13 đến E-16.
- **T6.** Trang "Nhật ký thao tác": bảng, lọc theo ai và ngày, nút "Hoàn tác việc này" cho việc mới nhất của đúng workflow. Test E-17, E-18.

## Lưu giữ và dọn dữ liệu
- **T7.** `ahw-core/src/retention.rs`: `plan`, `execute` (qua một trait `Remover`: bản thật dùng `trash`, bản giả cho test), bảo vệ job còn sống, kiểm lại ngay trước khi xóa, `set_retention`; `ahw purge` (phần dòng lệnh thử ở E-23, làm ở T9). Test E-19 đến E-21 (E-22 làm ở T8, vì cần `actions.jsonl` của T5).
- **T8.** Trang "Lưu trữ và lưu giữ" (viết lại trang Lưu trữ cũ): đường dẫn và nút mở, ô thời gian giữ, "Dọn ngay" với kế hoạch và xác nhận. Test E-22, E-24, E-25.

## Hoàn thiện
- **T9.** CSS (`node tools/app-css/build.mjs`), tên truy cập và thứ tự Tab, hai theme, 1000 x 640 và 375 x 700, ảnh chụp app thật vào `converge.md`. `cargo fmt`, `clippy`, `test` xanh. Bước 9 chạy tay như `g5a-tests.md` mục Kiểm tay (một lần với khóa thật, PO). Test E-26, E-23 (dòng lệnh `ahw purge`, `ahw actions`, `ahw key status`; cần T4, T5, T7 đã vào `staging`).

## Chia việc hai máy

Phụ thuộc: T2 ← T1; T4 ← T3; T5 ← T4; T6 ← T5, T1; T8 ← T7, T5; T9 ← tất cả. T1, T3, T7 không phụ thuộc ai.

| Máy | Việc theo thứ tự | Lý do |
|---|---|---|
| **Máy 1 (robot)** | T3 → T4 → T5 → T6 → T9 | Một dây liền: khóa, lệnh khóa, nhật ký thao tác, trang nhật ký; cùng đụng `command.rs`, `ai/`, `models_page.rs`. T9 (hoàn thiện, E-23) làm cuối cả hai nhánh. |
| **Máy 2** | T1 → T7 → T2 → T8 | T1 (`format.rs`, nhỏ) làm đầu vì T6 của máy 1 cần nó; T7 (lưu giữ) độc lập; T2 (trang múi giờ) sau T1; T8 chờ T5 của máy 1 vào `staging`. |

Chỗ hai máy cùng sửa file: `ahw-app/src/settings.rs` (`Page::ALL`, trang mới), `strings.rs`, `app.css` (sinh bằng `node tools/app-css/build.mjs`, không sửa tay). Xung đột là chuyện rebase; ai vào `staging` sau thì rebase lên.

## Soát lệch (bước 6)
Spec, plan, tasks khớp từng mục:
- Spec mục 1 (trang mới) → plan §7 → T2, T6, T8; trang "Trợ lý AI" và ô ngôn ngữ cố ý chưa làm (Q11, Q9). Đổi thư mục dữ liệu **không** làm (bổ sung checklist), spec mục 1 đã sửa khớp.
- Mục 2 (khóa) → plan §3 → T3, T4; xóa model xóa khóa (bổ sung checklist) → T4 (E-12); Credential Manager bị chặn → báo lỗi, không đường thoái ra file → T3, T4 (E-11).
- Mục 3 (nhật ký thao tác) → plan §4 → T5, T6; "không ghi mục chỉ là hiển thị" → E-15.
- Mục 4 (lưu giữ, dọn) → plan §6 → T7, T8; tuổi theo sự kiện cuối, dọn khi engine chạy, Thùng rác (PO chốt) → E-19 đến E-22, E-24, E-25.
- Mục 5 (hiệu lực ngay, hoàn tác, hỏi xác nhận) → plan §7 → T2, T4, T8; khóa và dọn không hoàn tác (đã nói ở plan), mục nguy hiểm hỏi xác nhận → E-24, E-27.
- Múi giờ (tiêu chí 4) → plan §5 → T1, T2; danh sách múi giờ và ô lệch tay (bổ sung checklist) → E-05, E-28.
- Tiêu chí 1 → E-08 đến E-10, E-30; tiêu chí 2 → E-14, E-15; tiêu chí 3 → E-19 đến E-22; tiêu chí 4 → E-01 đến E-03, E-05, E-06, E-29; tiêu chí 17 → E-26 và kiểm tay.
- **Lệch đã sửa khi soát:** (1) bảng việc ở plan mục 8 ghi `E-01 đến E-04` cho T1 và không có E-27 đến E-30; tasks đây là bản chuẩn, plan được sửa theo. (2) Plan mục 3 chưa nói cách chọn kho trong test (`AHW_SECRETS=memory`) và chưa nói `remove_model` xóa khóa; đã thêm vào plan. (3) Phụ thuộc giữa T5 với T4 và T8 với T5 chưa có ở plan; E-22 và E-23 gộp nhiều thứ nên chuyển sang T8 và T9 (chỉ đổi việc nào làm test, bảng test khóa không đổi); đã thêm. (4) Plan mục 7 ghi "hoàn tác không áp dụng cho khóa và dọn"; test E-18 chỉ hoàn tác việc sửa luồng mới nhất, khớp.
- **Không còn lệch.** Không có việc nào không có test, không có test nào không có việc.
