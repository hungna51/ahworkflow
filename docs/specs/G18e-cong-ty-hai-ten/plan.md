# Kế hoạch G18e: công ty dạng cây, hai tên, lấy từ database giá

Spec: [spec.md](spec.md) (PO đã duyệt 22/12/2026). Mã: `ahw-ohta-ontology` (kho) và `ahworkflow` (màn hình), mỗi nơi nhánh `feat/cong-ty-hai-ten`, tách từ `feat/vat-lieu-tu-bang` của G18d.

## Quyết định

- **Khóa công ty không đổi.** `khach.khoa`, `khach_2.khoa`, `quy_chuan`, gộp và đơn giữ nguyên. Hai tên nằm ở bảng mới, nên 49 quy chuẩn và các đơn không bị đụng (KT-E14).
- **Giản đồ 4**, hai bảng mới:
  - `khach_ten (cha, khoa, nhat, am, nhat_nguoi, am_nguoi)`, khóa `(cha, khoa)`, `cha` rỗng là cấp 1. Cờ `*_nguoi` cho biết người đã sửa, bảng không ghi đè.
  - `khach_nguon (am_khoa, am, nhat, cha, khoa, trang_thai, goi_y)`: mỗi công ty của database một dòng. `trang_thai` là `noi`, `hoi` hoặc `sau`. "Để sau" đẩy câu hỏi xuống cuối nhóm, không ẩn.
  - Cả hai vào danh sách bảng được chép để hoàn tác.
- **Rút gọn tên** (`tri_thuc/ten_goi.rs`): NFKC, bỏ 株式会社, 有限会社, 合同会社, (株), (有), (同), 御中, 様 ở cuối, khoảng trắng và `・,.-_'’`, rồi viết thường. Giống `CongTyTim.Chuan` của tab CSV. Dùng cho tìm, khớp và gợi ý.
- **Tên mới trong đơn:** không có khóa trùng hẳn thì so tên rút gọn với tên, phiên âm và tên khác ở cấp 1. Đúng một công ty thì dùng công ty đó, không tạo công ty trùng.
- **Gần giống:** tên rút gọn này chứa trọn tên kia, phần ngắn từ 2 ký tự trở lên (kanji, kana) hoặc 3 ký tự trở lên (chữ Latinh), hoặc `gan_giong.rs` cho là gần giống.
- **Phiên âm katakana:** bảng chuyển Hepburn, ー bỏ, ッ gấp đôi phụ âm, ン là N. Chỉ là gợi ý trên màn hình, tính ở kho để app và công cụ AI như nhau.
- **Đọc database** (`tri_thuc/doc_gia.rs`): `tokio-postgres` cộng `rustls` đang có trong cây phụ thuộc. Chỉ một câu `SELECT "tenCongTy","tiengNhat" FROM "CongTy" ORDER BY id` trong giao dịch chỉ đọc. Hai dòng trùng `tenCongTy` thì lấy dòng đầu, như tab CSV.
- **Chứng chỉ:** luôn kiểm. Tab CSV có đường tắt không kiểm chứng chỉ, kho không làm theo. Database dùng chứng chỉ gốc riêng thì đặt thêm tệp chứng chỉ gốc ở cài đặt `chung_chi_database_gia`.
- **Lịch, trạng thái, khóa một lần chạy, ngưỡng mất một nửa, không hoàn tác:** dùng lại cách của `bang.rs` (G18d). Phần lịch dùng chung được tách ra, không chép lại.
- **Chuỗi kết nối:** cài đặt `ket_noi_database_gia` trên máy chủ. Lỗi được đổi sang câu tiếng Việt cố định trước khi ra khỏi mô-đun, không đưa nguyên văn lỗi của thư viện.
- **Cây trên app:** theo kiểu cây tệp đang có (`files_dock.rs`): mũi tên, `aria-expanded`, đường dọc. Nhánh đang mở được lưu theo máy cùng chỗ với các tùy chọn giao diện của app.

## Việc

1. Kho: giản đồ 4, `ten_goi.rs`, hai tên khi xem, thêm, sửa, tìm và khớp đơn. Test `kt_cong_ty_ten.rs`: KT-E4, E5, E13, E14.
2. Kho: `doc_gia.rs`, lịch chạy, hành động `cap-nhat-nguon`, `tra-loi-nguon`, cài đặt, README, `plugin.toml`. Test KT-E6 đến KT-E12, nguồn giả trong test.
3. App: cây, hai tên, dòng nguồn, nhóm "Cần xác nhận", ô phiên âm. Test KT-E1 đến KT-E4 và phần màn hình của E7, E10, E12, E13.
4. fmt, clippy, toàn bộ test; bấm thử hai nền và 375px (KT-E15); mở hai PR, PR kho trước.

## Dễ vấp

- Tên cấp 1 và cấp 2 trùng nhau: khớp với từ hai công ty trở lên thì hỏi, không tự nối.
- Dòng database chỉ có dấu hoặc trống sau khi rút gọn: bỏ qua và báo số dòng, không khớp với mọi công ty.
- Công ty đã gộp: tên từ bảng nối vào công ty đích của phép gộp.
- Người trả lời đúng lúc lịch đang ghi: hai việc cùng qua một khóa ghi, câu trả lời không mất.
- Tên trong bảng đổi rồi đổi lại: tên cũ là tên khác, không sinh công ty mới.
