# Tasks G5d1 (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc một nhánh, một PR vào `staging`. Test mã `AS-..` ở `g5d1-tests.md`. Viết test trước, rồi mới viết code; không sửa test khóa. Cần G5a (kho khóa, nhật ký thao tác, `Editor::as_actor`) đã vào `staging`; D6 cần G5b P2.

## Lõi
- **D1.** `ahw-core/src/assistant/`: `AssistantSettings` (`assistant/settings.json`), `Redactor`, `SessionLog`, `replay`, danh sách chat. Test AS-01 đến AS-05.
- **D2.** `assistant/tools.rs`: bảng công cụ lệnh và mức, công cụ xem và điều khiển chạy, trait `Host`. Test AS-06 đến AS-10.
- **D3.** `assistant/agent.rs` (vòng tác nhân, H1: không sửa vòng của khối `ai`) và `prompt.rs`: yêu cầu, công cụ, giới hạn bước, cửa sổ 95%, dừng, ngữ cảnh, prompt và skill. Test AS-11 đến AS-16.
- **D4.** `confirm.rs` (`Confirmer`, hết giờ 10 phút) và mức hỏi trước, `set_key` an toàn. Test AS-17 đến AS-20.
- **D5.** Công cụ sửa luồng qua `Host` và `Editor::as_actor(Assistant)`, ghi `actions.jsonl`. Test AS-21, AS-22.
- **D6.** Công cụ plugin vào vòng, quản lý plugin (cần G5b P2). Test AS-23, AS-24.

## Giao diện
- **D7.** `ahw-app/src/assistant.rs`: bong bóng nổi, hộp chat, thẻ xác nhận, danh sách chat, nối `Host` với `Editor` đang mở. Test AS-25 đến AS-28.
- **D8.** Trang "Trợ lý AI" trong Cài đặt. Test AS-29.

## Hoàn thiện
- **D9.** `ahw assistant ask`, chi phí của Trợ lý vào báo cáo, bàn phím, CSS (`node tools/app-css/build.mjs`), chuỗi, hai theme, 1000 x 640 và 375 x 700, ảnh chụp vào `converge.md`; bước 9 theo `g5d1-tests.md` (một lần với khóa thật, PO). Test AS-30 đến AS-32.

## Chia việc hai máy
Phụ thuộc: D3 ← D1, D2; D4 ← D3; D5 ← D2, G5a T5; D6 ← D3, G5b P2; D7 ← D3, D4, D5; D8 ← D1, G5a T4; D9 ← tất cả.

| Máy | Việc theo thứ tự |
|---|---|
| **Máy 2** | D1 → D2 → D3 → D4 (lõi, không giao diện) |
| **Máy 1 (robot)** | D5 → D6 → D8 → D7 → D9 |

D1 và D2 độc lập; D3 chờ cả hai.

## Soát lệch (bước 6)
- Spec mục 15 (bong bóng, nhật ký chat, phát lại, model của G4) → H6, H10 → D1, D7; tiêu chí 14 → AS-01 đến AS-03, AS-28.
- Mục 16 (công cụ, ba mức quyền, thẻ xác nhận) → H2, H4, H5, bảng mục 2 → D2, D4, D5, D6, D7; tiêu chí 12 → AS-10, AS-17 đến AS-20, AS-23, AS-24, AS-27.
- Mục 17 (ngữ cảnh màn hình, biết plugin, skill) → H7, mục 4 → D3, D8; AS-16, AS-07, AS-29.
- Mục 18 (khóa bí mật) → H8 → D1, D4; tiêu chí 13 → AS-04, AS-07, AS-20, AS-26.
- Mục 20 (Phòng AI không sửa workflow) → không có việc (giữ như G4); AS không kiểm vì không có thay đổi, G4 A-xx đã giữ.
- Tiêu chí 11 (tạm dừng khối, thêm khối hoàn tác được, `by = assistant`) → AS-08, AS-12, AS-21, AS-22.
- Tiêu chí 17 → AS-25, AS-29, AS-32 và kiểm tay.
- **Lệch đã sửa khi soát:** (1) spec mục 15 nói "chỉ làm khi có lệnh"; mẫu có công tắc "tự gợi ý sửa lỗi" nên plan H12 bỏ công tắc đó (không nút giả), đã ghi vào mục "Bổ sung từ G5d1" của `spec.md`. (2) Spec mục 16 liệt kê "mọi việc gửi ra ngoài hoặc tốn tiền" là hỏi trước nhưng chưa nói cụ thể; plan H4 chốt: tạo job cho workflow có khối `ai`, công cụ plugin `irreversible`, `set_key`, `delete_key`. (3) Spec chưa nói cách Trợ lý sửa luồng và hoàn tác; plan H3 chốt qua `Editor` chung của giao diện (một lịch sử).
- **Không còn lệch.** Không có việc nào không có test, không có test nào không có việc.
