# Checklist G3 (bước 4, bản nháp chờ QA duyệt)

Soát `spec.md` đủ và rõ chưa. Mục chưa tick quay lại bước 2.

- [x] Làm gì nói rõ được: ánh xạ tham số, mã thoát, hết giờ, hủy, nhật ký; khối Duyệt tay với Duyệt/Từ chối, lưu qua tắt máy, màn hình duyệt, dòng lệnh.
- [x] Mỗi câu hỏi Q1 đến Q10 có đề xuất và đã có chốt của PO ở spec.
- [x] Cron ra ngoài phạm vi, nói rõ ở Q1 và mục Ngoài phạm vi; mục C chỉ còn là tham khảo.
- [x] Mỗi tiêu chí nghiệm thu đo được (có số hoặc kết quả kiểm được): 1 giây, 2 giây, 1 MB, 3 job chờ.
- [x] Không có phần giả: không vẽ nút "Sửa dữ liệu", "Hết hạn", Cron.
- [x] Giữ nguyên hành vi cũ: plugin không có `{{in.*}}` chạy như G1; 5 mẫu `examples/` không đổi kết quả (tiêu chí 12).
- [x] Hai nhánh "Từ chối" và "Yêu cầu sửa" của mẫu gom làm một cổng; có ghi lý do ở Q7.
- [ ] **Thiếu, hỏi QA/PO:** khi job bị hủy giữa lúc đã chép đầu ra một phần vào `out/`, giữ hay dọn? Đề xuất: giữ (G1 không tự xóa), spec chưa nói.
- [ ] **Thiếu, hỏi QA/PO:** hủy job đang **chờ duyệt** có cho không? Đề xuất: có, dùng cùng lệnh hủy, ghi `Cancelled`.
- [ ] **Thiếu, hỏi QA/PO:** `ahw approve` khi engine ở tiến trình khác đang chạy: chấp nhận độ trễ tới 50 ms (như `trigger`)?
- [x] Test khóa bị ảnh hưởng: chưa biết hết (có thể `registry_*`, `t10_process*`, `t8_*`, `t9_recover`, `v11_catalog`, `job_view`); rà ở bước 6, không sửa test nào trước khi PO cho phép.
- [x] Hai theme, 1000 x 640 và bàn phím nằm trong tiêu chí 11.

Ba mục chưa tick **không chặn bước 5**; nếu PO không có ý khác thì áp dụng đề xuất và ghi vào spec.
