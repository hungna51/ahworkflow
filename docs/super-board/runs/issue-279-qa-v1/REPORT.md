# QA v1, issue #279 (G5a T4: lệnh khóa và điều khiển khóa ở thẻ model)

Đầu: `9886de3`. Kết quả: **đạt, trừ AC2 (một test cũ chạm Credential Manager thật; cần PO, xem dưới)**.

## Đã chạy
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`: xanh (706 qua, 0 lỗi, 1 `#[ignore]`), `verify.log`.
- Dòng lệnh `ahw key set|delete|status` với `AHW_SECRETS=memory`: set từ stdin, khóa rỗng bị từ chối (`khóa không được để trống`, thoát 1), model lạ bị từ chối, lệnh con sai in cách dùng (thoát 2). Không lệnh nào in giá trị khóa.
- App thật (bản debug, hồ sơ riêng, `AHW_SECRETS=memory`, 1000 x 680 ngoài = 1000 x 640 trong, kích thước nhỏ nhất app cho phép), điều khiển bằng Windows UI Automation và chuột; ảnh chụp từng bước cả hai theme (`uia-driver.ps1` là bộ điều khiển).

## Theo AC
| AC | Kết quả | Bằng chứng |
|----|---------|------------|
| 1. E-11, E-12, E-27, test cũ, fmt, clippy, test | đạt | `verify.log`: e11_01..04, e12_01..04, e27_01..08, `e11_key_cli` đều xanh |
| 2. Không gọi mạng thật, không đụng Credential Manager thật | **chưa đạt (cần PO)** | `a18_cli_bin.rs:132` chạy `ahw model remove m1` không đặt `AHW_SECRETS=memory`; `default_store()` (`secrets.rs:84`) khi đó dùng `WinStore`, nên `remove_model_and_key` gọi xóa mục `model:m1` thật. Tác hại: chỉ xóa mục tên `model:m1` nếu có; sửa test khóa cần PO duyệt, QA không sửa |
| 3. Khóa không xuất hiện trong file, nhật ký, `actions.jsonl`, lỗi, ảnh | đạt | quét `home-dark`, `home-light` (models.json, settings.json, instance.port) không thấy khóa; khóa chỉ hiện khi bấm Hiện (ảnh `*-revealed.png`); giá trị biến môi trường không bao giờ hiện |
| 4. Giao diện thật, hai theme, 1000 x 640, 375 x 700 | đạt một phần | đủ hai theme ở 1000 x 640. 375 x 700 không dựng được: `window.rs` đặt cửa sổ nhỏ nhất 1000 x 640 |

## Hành vi đã thử trong app (cả hai theme)
- Trạng thái: "Chưa có khóa", "Khóa: đã lưu trong Windows", "Khóa: dùng biến X · cũng đã lưu một khóa trong Windows" (biến thắng kho).
- Nhập khóa: ô che chữ (26 ký tự hiện thành 26 dấu chấm), khoảng trắng hai đầu bị cắt (khóa hiện đúng sau Hiện), Enter và nút Lưu khóa đều lưu; Lưu khóa rỗng báo "Lỗi khóa: khóa không được để trống" và không lưu.
- Hiện: hỏi xác nhận trước, hiện giá trị kèm "tự che sau 5 giây", sau 6 giây đã che; Hủy giữ nguyên.
- Xóa khóa: hỏi "Không hoàn tác được", Hủy giữ khóa.
- Xóa model có khóa: hộp nói "Khóa đã lưu trong Windows của model này cũng bị xóa, và không khôi phục được khi hoàn tác"; Hoàn tác đưa model về chỉ với nút Nhập khóa (không còn Hiện, Xóa khóa).

## Ghi chú
- Test gaps (not written), Low: model "không cần khóa" vẫn ghi "Chưa có khóa" và có nút Nhập khóa; spec chỉ nói ba trạng thái nên không coi là lỗi.
- Test gaps (not written), Low: spec nói sau hoàn tác báo "Chưa có khóa, nhập lại"; giao diện chỉ ghi "Chưa có khóa" (đúng với plan).
- Dòng `actions.jsonl` "khóa đã được hiện" trong plan chưa có vì `actions.rs` thuộc việc khác (không thấy trong T4 của `g5a-tasks.md`).
