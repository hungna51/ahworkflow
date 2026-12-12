# Plan G2c, bước nhỏ 5: bảng lắp ráp và thanh công cụ

Trạng thái: **đã duyệt (theo ủy quyền của PO, 2026-12-12)**. Spec: `b5-spec.md`.

## Cách làm
1. `shell.rs`: bỏ cột `BlockPalette` cố định; vùng làm việc là hai cột: khung canvas (co giãn) và Inspector.
2. `canvas/draw.rs`: bọc canvas trong khung (nền `--surface`, viền `--border-c`, bo 8, đệm 12). Thêm hàng đầu: tiêu đề, thẻ đếm (từ `Workflow.blocks.len()` và `wires.len()`), dòng gợi ý; thanh công cụ (`role: "toolbar"`) chuyển lên hàng đầu, `flex-wrap`.
3. Nút phóng to thu nhỏ gọi hàm zoom có sẵn (`View::zoom_at`, `clamp_zoom`) quanh tâm khung; phần trăm = `view.zoom * 100` làm tròn; bấm phần trăm đặt zoom 1,0 quanh tâm.
4. Ngăn "Thêm khối": trạng thái bật tắt giữ trong bộ nhớ (không lưu), dựng lại từ `palette()` (cùng nhóm, cùng màu nhóm `Group::color()`, cùng kéo thả `drop_command`); nằm giữa hàng đầu và canvas, nút Đóng.
5. Chuỗi mới vào `strings.rs`; `app.css` dựng lại bằng `node tools/app-css/build.mjs`.
6. Dựng lại bố cục ở 1000 x 640: hàng đầu `flex-wrap`, Inspector giữ độ rộng hiện tại (đổi ở bước 6).

## Rủi ro
- Kéo thả từ ngăn vào canvas phụ thuộc cách tính tọa độ thả (`drop_command` với kích thước và `view`); ngăn nằm trong cùng khung nên tọa độ thả phải trừ đúng khoảng lệch.
- Test V21 (bảng khối) và vài test shell kiểm vị trí cột trái; sẽ đỏ nếu đọc cấu trúc cũ. Robot dừng và hỏi.
