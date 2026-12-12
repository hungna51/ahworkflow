# Tasks G2c, bước nhỏ 4: dây và cổng

Trạng thái: **đã duyệt (PO, 2026-12-12)**. Làm sau khi bước 3 (#170) vào `staging`.

| # | Việc | Phụ thuộc |
|---|------|-----------|
| W1 | Viết test W-01…W-10 (xem `b4-tests.md`) trước, cho chúng đỏ | duyệt bước 7 |
| W2 | `geometry.rs`: `rounded_path` và `Route` (điểm gấp khúc, điểm giữa, góc) | W1 |
| W3 | `geometry.rs`: `route_wire` nhanh (ngang, ba đoạn) rồi A* trên lưới 10 trong vùng nhỏ, rồi đường vòng làn ngoài | W2 |
| W4 | `geometry.rs`: bộ nhớ dây đã vẽ (`taken`) để dây sau tránh đè | W3 |
| W5 | `draw.rs`: thay `curve_d`/`curve_points` bằng đường mới; vùng bấm 12 px theo điểm mới | W3 |
| W6 | `draw.rs`: màu xoay vòng, nét đứt và mờ khi từ khối tắt, tam giác chỉ chiều và số | W5 |
| W7 | `draw.rs`: cổng ô vuông và chấm tròn cỡ 14, viền theo kiểu, hover | W1 |
| W8 | Dựng lại `app.css` (`node tools/app-css/build.mjs`), chạy `fmt`, `clippy`, toàn bộ test | W4 W6 W7 |
| W9 | Chụp app thật (tối, sáng, 1000 x 640), so ảnh chuẩn, báo phần lệch, lưu `shots/b4-*` | W8 |
