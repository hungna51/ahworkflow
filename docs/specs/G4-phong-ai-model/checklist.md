# Checklist G4 (bước 4, đã duyệt: PO ủy quyền AI, 2026-12-13; 4 mục chưa tick đã áp dụng đề xuất, ghi ở spec.md mục Bổ sung)

Soát `spec.md` đủ và rõ chưa. Mục chưa tick quay lại bước 2.

- [x] Làm gì nói rõ được: danh sách model, khối Phòng AI với vòng gọi công cụ, skill, quyền chạy không người, tab Model & Chi phí, lệnh và mẫu.
- [x] Mỗi câu hỏi Q1 đến Q14 có quyết định và lý do; PO ủy quyền AI quyết (2026-12-12), sửa trực tiếp trong spec nếu không đồng ý.
- [x] Phần mẫu giả được nói rõ là giả (công thức chi phí, M1..M5, khóa API là ô nhập) và không đưa vào lõi.
- [x] Mỗi tiêu chí nghiệm thu đo được (có số hoặc kết quả kiểm được): 2 giây, 20 bước, giới hạn song song 2 với 5 job, 4 chữ số thập phân, trung bình 200.
- [x] Không có phần giả: không vẽ tab Quản lý, `•••`, M1..M5, ô nhập khóa.
- [x] Khóa API không lộ: tiêu chí 9 quét mọi file; plan có hàm `redact` và chỉ lưu tên biến môi trường.
- [x] Giữ nguyên hành vi cũ: khối và plugin cũ không đổi; mẫu cũ không đổi kết quả (tiêu chí 17).
- [x] Không test nào gọi mạng thật; có model giả và CLI giả (mục Kiểm thử, plan 15).
- [x] Hai theme, 1000 x 640, 375 x 700 và bàn phím nằm trong tiêu chí 16 (bài học G2c bước 9: 375 px từng hỏng).
- [ ] **Thiếu, hỏi QA/PO:** khi hết giờ giữa lúc model đang xin công cụ và công cụ đã chạy xong một phần (ví dụ đã ghi file), giữ hay dọn file đó? Đề xuất: giữ (G1 không tự xóa), job vào luồng retry như mọi lỗi; spec chưa nói.
- [ ] **Thiếu, hỏi QA/PO:** retry chạy lại cả vòng tác nhân từ đầu (gọi lại model, tốn thêm token) hay tiếp từ bước lỗi? Đề xuất: **chạy lại từ đầu** (đơn giản, nhất quán với "Job đang chạy dở được chạy lại từ đầu ở khối đó" của `decisions.md`); chi phí các lần thử đều tính vào tổng.
- [ ] **Thiếu, hỏi QA/PO:** nếu hai khối AI trong một workflow dùng cùng một model, cửa sổ song song tính chung toàn app hay riêng từng workflow? Đề xuất: chung toàn app theo model (giới hạn là của nhà cung cấp).
- [ ] **Thiếu, hỏi QA/PO:** số token dùng để ước tính khi khối chạy lỗi giữa chừng có tính không? Đề xuất: tính cả (chi phí thật đã phát sinh); ước tính trung bình chỉ lấy job có `AiFinal`.
- [x] Test khóa bị ảnh hưởng: chưa biết hết (có thể `registry_*`, `v11_catalog`, test form Inspector khi thêm `FieldKind`, `palette` P-06); rà ở bước 6, không sửa test nào trước khi PO cho phép.

Bốn mục chưa tick **không chặn bước 5**; nếu PO không có ý khác thì áp dụng đề xuất và ghi vào spec.
