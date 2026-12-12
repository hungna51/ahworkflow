# Tasks G2c, bước nhỏ 5: bảng lắp ráp và thanh công cụ

| # | Việc | Phụ thuộc |
|---|------|-----------|
| P1 | Viết test P-01…P-08 (xem `b5-tests.md`) trước, cho chúng đỏ | duyệt bước 7 |
| P2 | `shell.rs`: bỏ cột bảng khối cố định | P1 |
| P3 | `canvas/draw.rs`: khung canvas, hàng đầu (tiêu đề, thẻ đếm, gợi ý) | P1 |
| P4 | Thanh công cụ lên hàng đầu, thêm `-`, phần trăm, `+` dùng zoom có sẵn | P3 |
| P5 | Ngăn "Thêm khối" bật tắt, kéo thả như cũ | P3 |
| P6 | `strings.rs`, dựng lại `app.css`, chạy `fmt`, `clippy`, toàn bộ test; liệt kê test khóa đỏ nếu có | P2 P4 P5 |
| P7 | Chụp app thật, so ảnh chuẩn, báo phần lệch, lưu `shots/b5-*` | P6 |
