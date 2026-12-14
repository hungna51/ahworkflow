# Checklist G5c (bước 4)

Soát `spec.md` mục G5c và `g5c-plan.md` đủ và rõ chưa. Soát bởi AI ngày 2026-12-14; PO ủy quyền AI quyết các điểm mở. Mục chưa tick đã chốt ở plan mục "Quyết định" và ghi ở `spec.md` mục "Bổ sung từ G5c".

- [x] Làm gì nói rõ được: cây file, xem nhanh chỉ đọc, chia đôi, ẩn hiện và nhớ trạng thái, đường vào từ Inspector.
- [x] Q7 (chỉ đọc, 1 MB, văn bản, JSON, CSV, ảnh; DXF và PDF mở ngoài) áp dụng đề xuất.
- [x] Không có phần giả: không sửa file trong khung; không viewer DXF.
- [x] Mỗi tiêu chí đo được: 1 MB, 500 mục, 200 hàng CSV, 50 cột, năm phím.
- [x] An toàn: không ra khỏi gốc (`safe_path`), liên kết ra ngoài không mở, mở ứng dụng ngoài truyền đối số riêng (không chèn lệnh).
- [x] Giữ hành vi cũ: `view.json` cũ đọc được; nút "Mở thư mục" mở File Explorer giữ nguyên.
- [x] Không test nào gọi mạng thật hay mở ứng dụng thật.
- [x] Test khóa bị ảnh hưởng đã rà (`status.rs`, `inspector.rs`, `tabs.rs`, `shell.rs`, `a11y.rs`, `View`).
- [x] Hai theme, 1000 x 640, 375 x 700 và bàn phím nằm trong tiêu chí 17.
- [x] **Thiếu, đã chốt: gốc của cây.** E2: hai gốc cố định (Workflow, Dữ liệu); không duyệt ổ đĩa tùy ý.
- [x] **Thiếu, đã chốt: nơi đặt khung.** E1: tab cạnh Inspector ở cột phải (không lớp phủ); G5d thêm tab Trợ lý.
- [x] **Thiếu, đã chốt: nút "Mở thư mục" của Inspector.** E7: thêm nút mới, giữ nút cũ (test khóa).
- [x] **Thiếu, đã chốt: tự làm mới khi file đổi.** E5: không theo dõi tự động, có nút làm mới.
