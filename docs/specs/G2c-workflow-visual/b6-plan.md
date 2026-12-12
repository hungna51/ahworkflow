# Plan G2c, bước nhỏ 6: hàng tiêu đề workflow và Inspector

Trạng thái: **đã duyệt (theo ủy quyền của PO, 2026-12-12)**. Spec: `b6-spec.md`.

## Cách làm
1. `run.rs`: dựng lại thanh chạy thành hàng tiêu đề: tên workflow, các nút, nhãn trạng thái; nút Chạy luồng nền `--accent-c` chữ `--accent-fg` có biểu tượng tam giác SVG. Giữ `data-role` và logic bật tắt nút (`controls(&Status)`).
2. `shell.rs`: bố cục hai khung canvas và Inspector cách nhau 12, cùng cao; độ rộng Inspector 360 (tối đa một phần ba ở cửa sổ hẹp).
3. `inspector.rs`: bọc trong khung (nền `--surface`, viền `--border-c`, bo 8, đệm 12); hàng đầu "Hoạt động khối" + tên workflow chữ đơn cách; chip nhóm dùng `Group::of(kind).color()`; khung nhật ký chữ đơn cách nền `--surface-2`.
4. `strings.rs` thêm chuỗi mới; dựng lại `app.css` bằng `node tools/app-css/build.mjs`.
5. Dòng mô tả: đọc trường mô tả của workflow nếu `ahw-core` có; không có thì bỏ qua mục này và ghi vào ban giao.

## Rủi ro
- Test V30, V39 và test Inspector đọc `data-role` của thanh chạy và các khung; đổi cấu trúc có thể làm đỏ. Giữ `data-role` cũ để giảm số test đỏ.
- Làm sau bước 5 (cùng `shell.rs`, `draw.rs`).
