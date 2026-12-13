# QA #205 · v1 · canvas 6 điểm lệch (G2c-7)

Bản kiểm: nhánh `issue-205-canvas-375px-6-diem-lech` @ `900caca`, thử trên cây đã rebase lên `staging` @ `a2d45c2` (rebase sạch, không xung đột nội dung; PR hiện báo CONFLICTING vì commit #203 đã vào `staging` dưới dạng squash).

## Chạy máy

- `cargo fmt --all --check`: qua
- `cargo clippy --workspace --all-targets -- -D warnings`: qua
- `cargo test --workspace`: qua (240 test của `ahw-app`, không test khóa nào bị sửa hay xóa)

## Chạy app thật (WebView2, cửa sổ thật, hai theme)

| Điểm | Kết quả |
|---|---|
| 375 x 700: hàng nút chạy | "Chạy luồng", "Dừng", "Qua 1 nhịp" thấy đủ, trong 295 px của thanh công cụ |
| 375 x 700: Inspector | xếp dưới canvas, cuộn được, ô "Tên hiển thị" rộng 239 px không bị cắt |
| 375 x 700: bề ngang canvas | 252 px (cửa sổ 375 trừ cột biểu tượng 56, lề 12 x 2, viền và đệm của thẻ 14 x 2, thanh cuộn 17); thấp hơn 295 px mà PR nêu |
| 1000 x 640: ngăn "+ Thêm khối" | đè lên canvas, cao 150 px trên khung 311 px (dưới một nửa), canvas không dịch (y = 354 cả trước và sau) |
| Esc | đóng ngăn "+ Thêm khối" và menu chuông, ở hai theme; mở lại sau Esc không bị đóng ngay |
| Theme sáng: ô Tên và Mã | nền `--surface-2` gần trắng; chữ ô Mã tương phản 13.99:1, chữ gợi ý ô Tên 6.17:1 (>= 4.5) |
| "Vừa khung" | gồm cả đường dây vòng ngoài (dây `c.out -> d.in` quay ngược), không cắt ở mép ở 1000 x 640 và 1600 x 900. Với bố cục rộng hơn khoảng 1800 px thì dừng ở mức thu nhỏ tối thiểu 25 % và vẫn cắt (giới hạn có từ trước) |
| Workflow mẫu không có tọa độ | mở `1-chain` thì ba khối xếp thành cột, không chồng; vị trí ghi vào `workflow.json` một lần (`revision` 3), mở lại không đổi |
| Hành vi cũ | kéo khối từ ngăn thả vào canvas vẫn thêm khối; thả trong ngăn rồi kéo khối khác không thêm khối thừa |

Cửa sổ nhỏ nhất của ứng dụng là 1000 x 640; 375 x 700 chỉ đạt được qua `settings.json` (giống cách builder đã làm).
