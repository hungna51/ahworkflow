# Tasks G2c, bước nhỏ 3: khối trên canvas (bước 5, AI tự làm)

- **K1.** `geometry.rs`: `BLOCK_WIDTH` 228, `HEADER_HEIGHT` 56. Test B-01.
- **K2.** `draw.rs`: đầu thẻ (nền theo nhóm, nhãn nhóm, mã loại, công tắc bên phải). Test B-02, B-04.
- **K3.** `draw.rs`: tên cỡ 12, mô tả cỡ 11, cắt theo bề rộng, `title` đầy đủ. Test B-03.
- **K4.** `draw.rs`: nhãn cổng trong khối, căn trái/phải, cắt theo bề rộng. Test B-06.
- **K5.** `draw.rs`: `opacity` 0.45 cho khối tắt; giữ viền chọn và viền lỗi. Test B-05.
- **K6.** Rà test khóa bị ảnh hưởng, liệt kê, xin PO phép nếu phải sửa. Test B-07.
- **K7.** `node tools/app-css/build.mjs`; `cargo fmt`, `clippy`, `test`.
- **K8.** Chụp app thật (tối, sáng, 1000 x 640), so với ảnh chuẩn vùng "Bảng lắp ráp Workflow", làm lại nếu lệch, rồi báo PO.

## Soát lệch (bước 6)
Spec (Q1 đến Q4), plan, tasks khớp: mỗi quyết định có việc. Không có việc ngoài spec. Chưa biết hết test khóa bị ảnh hưởng nên K6 là việc bắt buộc trước khi sửa code.
