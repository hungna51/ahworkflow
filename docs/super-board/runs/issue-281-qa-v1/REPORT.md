# QA v1, issue #281 (G5a T6: trang Nhật ký thao tác)

Đầu: `5993368`. Kết quả: **đạt**. PO đã cho phép sửa hai test khóa `e05` và `v34_05` (đúng hai dòng: thêm tên trang thứ năm, `count()` 4 thành 5); diff không đổi test khóa nào khác.

## Đã chạy
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (với `AHW_SECRETS=memory`): xanh, 740 qua, 0 lỗi, 1 `#[ignore]` (`verify.log`).
- App thật (bản debug, hồ sơ riêng, `AHW_SECRETS=memory`, cửa sổ 1000 x 680 ngoài = 1000 x 640 trong, nhỏ nhất app cho phép), Windows UI Automation và chuột (`uia-act.ps1`), hai theme.

## Theo AC
| AC | Kết quả | Bằng chứng |
|----|---------|------------|
| 1. E-17, E-18, test cũ, fmt, clippy, test | đạt | `verify.log`: `e17_*` (2), `e18_*`, `e05_*`, `v34_05_*` xanh |
| 2. Không mạng thật, không Credential Manager thật | đạt cho thẻ này | chạy với `AHW_SECRETS=memory`; trang chỉ đọc `actions.jsonl` |
| 3. Khóa API không lộ | đạt | trang chỉ có thời gian, ai, lệnh, đối tượng, tóm tắt; không có chỗ nhập hay hiện khóa |
| 4. Giao diện thật, hai theme, 1000 x 640 và 375 x 700 | đạt một phần | đủ hai theme ở 1000 x 640. 375 x 700 không dựng được: `window.rs` đặt `MIN_WIDTH` 1000 |

## Hành vi đã thử trong app
- Thanh trang có 5 mục, "Nhật ký thao tác" ở cuối. Bảng mới nhất trên cùng, giờ theo `Display` (`14/12/2026 10:20:27`), dòng lỗi có chữ đỏ "(không thành công)".
- Lọc "Ai làm" = Trợ lý chỉ còn 2 dòng của trợ lý; lọc "Ngày" = 14/12/2026 chỉ còn dòng `add_model` (`dark-filter-*.png`).
- Mở workflow `1-chain` rồi vào Cài đặt: chỉ nút "Hoàn tác việc này" ở dòng `move_block` mới nhất của `workflow/1-chain` bật, các dòng khác tắt, có ghi chú "Chỉ hoàn tác được việc mới nhất của một workflow đang mở." (`dark-undo-enabled-*.png`).
- Bấm nút: có thêm dòng `undo`, mọi nút tắt, `workflow.json` đổi `revision` 3 thành 4, canvas hiện trạng thái đã hoàn tác và nút "Làm lại" bật (`dark-after-undo.png`, `dark-canvas-after-undo.png`).
- Nhật ký rỗng: "Chưa có thao tác nào." (`light-empty.png`).

## Ghi chú (không chặn)
- Test gaps (not written), Low: ở 1000 x 640 vùng nội dung hẹp, cột nút "Hoàn tác việc này" nằm ngoài, phải cuộn ngang trong bảng; tiêu đề cột và ô bị bẻ nhiều dòng.
- Test gaps (not written), Low: thanh cuộn của bảng là kiểu sáng ở theme tối (app chưa đặt `color-scheme` cho `.theme-dark`).
- Test gaps (not written), Low: mở lại app với tab workflow chưa có vị trí khối làm canvas xếp lại và ghi thêm một dòng `move_block` (hành vi cũ của canvas, không thuộc thẻ này).
