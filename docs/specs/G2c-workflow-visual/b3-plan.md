# Plan G2c, bước nhỏ 3: khối trên canvas

Trạng thái: **đã duyệt** (Tech lead, 2026-12-12). Làm theo `b3-spec.md`. Chỉ đổi cách vẽ khối; không đổi engine, không đổi hành vi kéo, nối, chọn, bật tắt.

## Cách làm
1. **Kích thước** (`canvas/geometry.rs`): `BLOCK_WIDTH` 160 thành 228; `HEADER_HEIGHT` 40 thành 56 (nhãn nhóm 14, tên 16, mô tả 14, đệm). `block_size(0,0).1` vẫn 60 (đầu thẻ 56 nhỏ hơn mức tối thiểu 60), nên test v19_05 không phải sửa.
2. **Đầu thẻ** (`canvas/draw.rs`, `block_card`): dòng 1 gồm nhãn nhóm (chữ in hoa cỡ 9.5, màu nhóm từ `Group::of(kind).color()` của `palette.rs`) và mã loại khối (đơn cách cỡ 10, `--text-muted`); công tắc ở bên phải dòng 1; dòng 2 tên khối cỡ 12 đậm; dòng 3 mô tả/loại cỡ 11 `--text-muted`. Nền đầu thẻ là chữ nhật mờ theo màu nhóm (`color-mix` với `--surface`), không màu cứng.
3. **Cắt chữ theo bề rộng**: thay `ellipsize(&name, 14)` bằng số ký tự suy từ bề rộng còn lại (228 trừ lề và công tắc); thêm phần tử SVG `title` chứa tên đầy đủ để rê chuột thấy.
4. **Cổng**: nhãn nằm trong khối, cổng vào căn trái, cổng ra căn phải, cắt theo bề rộng nửa khối; chấm vẫn ở mép khối (giữ `port_position`).
5. **Trạng thái**: khối tắt (`BlockState` không Running) có `opacity: 0.45`; khối chọn viền `--accent-c`; khối lỗi giữ viền `--err` và nền pha đỏ như hiện nay.
6. **CSS**: chạy `node tools/app-css/build.mjs`; không thêm màu cứng.

## Ảnh hưởng test khóa
Cần rà (bước 6) các test trong `canvas/draw.rs` kiểm chữ hoặc vị trí trong khối: v20_01, v20_03, v20_05, v22_01, v31_01, v31_02 và test cắt chữ nếu có. Test hình học v19_05 giữ nguyên nhờ chiều cao tối thiểu 60. Test nào phải sửa thì ghi rõ tên và xin PO cho phép trước khi đổi.

## Rủi ro
Vừa: khối rộng hơn làm dây và vùng nhìn đổi, khối cũ có thể chồng nhau (PO chấp nhận, dùng Xếp gọn). Tên cổng dài phải cắt theo bề rộng để không tràn.
