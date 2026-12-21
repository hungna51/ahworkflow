# Mẫu prompt để dán cho AI tạo quy tắc Auto (JSON v1)

Người dùng chỉ cần copy toàn bộ khung dưới đây, điền yêu cầu của mình ở dòng cuối (`Yêu cầu của tôi: ...`) và gửi cho AI. Trong app sau khi làm xong tính năng, nút **"Sao chép mẫu cho AI"** sẽ tự động điền sẵn danh sách cột thật của bảng đơn đang mở và danh sách workflow thật của AHWorkflow.

---

```text
Hãy tạo cho tôi ĐÚNG 1 đối tượng JSON hợp lệ theo schema Quy tắc Auto v1 của AHWorkflow để tôi dán vào nút Auto (⚡) trên bảng đơn.
Chỉ trả về 1 khối ```json ... ``` duy nhất, không giải thích dài dòng, không thêm trường lạ ngoài schema.

## Schema JSON v1

{
  "ten": "Tên ngắn gọn (1-80 ký tự, không trùng trong cùng nguồn)",
  "chu_ky_phut": 5,
  "khi": { ... },
  "dieu_kien": [ ... ],
  "lam": [ ... ]
}

### 1. Sự kiện `khi` (chọn 1):
- Quét định kỳ bảng đơn:
  { "loai": "dinh_ky" }
- Có dòng đơn mới:
  { "loai": "dong_moi" }
- Khi một cột của đơn thay đổi:
  { "loai": "doi_cot", "cot": "<tên nội bộ cột>" }
- Có tin nhắn mới ở một kênh Teams:
  { "loai": "tin_moi", "kenh_nguon": "<tên kênh Teams>" }

### 2. Điều kiện `dieu_kien` (mảng, có thể rỗng `[]`; nối với nhau bằng VÀ):
Mỗi phần tử: { "cot": "<tên nội bộ cột>", "op": "<toán tử>", "gia_tri": "<giá trị nếu cần>" }
Toán tử `op` hợp lệ:
- Cột chữ / chọn một / chọn nhiều / người: "bang", "khac", "chua", "trong", "khong_trong"
- Cột ngày: "truoc_hom_nay", "sau_hom_nay", "la_hom_nay", "trong", "khong_trong"
- (Với `tin_moi`, có thể lọc nội dung tin bằng: { "cot": "noi_dung", "op": "chua", "gia_tri": "<từ khóa>" })
Lưu ý: Không dùng code, regex hay biểu thức tự do.

### 3. Hành động `lam` (mảng 1 đến 5 hành động, chạy theo thứ tự):
- Cập nhật cột đơn (hỗ trợ "@today" cho cột ngày):
  { "loai": "cap_nhat_cot", "cot": "<tên nội bộ cột>", "gia_tri": "<giá trị hoặc @today>" }
- Gửi tin nhắn mới tới kênh Teams:
  { "loai": "gui_tin", "kenh_dich": "<tên kênh Teams>", "noi_dung": "..." }
- Chuyển tiếp tin nhắn nguồn sang kênh Teams khác (dùng khi `khi.loai = "tin_moi"`):
  { "loai": "chuyen_tiep_tin", "kenh_dich": "<tên kênh Teams>" }
- Hiện thông báo trong app AHWorkflow:
  { "loai": "thong_bao", "noi_dung": "..." }
- Báo cho một workflow có sẵn của AHWorkflow chạy:
  { "loai": "chay_workflow", "workflow": "<tên workflow có sẵn>" }

Biến có thể dùng trong `noi_dung`: {{ma_don}}, {{nguon}}, {{ten_quy_tac}}.

## Thông tin của tôi
- Nguồn đơn: <tên nguồn, app sẽ tự điền>
- Danh sách cột hợp lệ (<tên nội bộ>: <nhãn hiển thị> [<kiểu>]):
  <app sẽ tự điền danh sách cột thật ở đây>
- Danh sách workflow có sẵn:
  <app sẽ tự điền danh sách workflow thật ở đây>

## Ví dụ hợp lệ
1) Tự điền ngày khi hoàn thành:
{
  "ten": "Tự điền ngày hoàn thành",
  "chu_ky_phut": 5,
  "khi": { "loai": "dinh_ky" },
  "dieu_kien": [
    { "cot": "TrangThai", "op": "bang", "gia_tri": "Đã hoàn thành" },
    { "cot": "NgayHoanThanh", "op": "trong" }
  ],
  "lam": [
    { "loai": "cap_nhat_cot", "cot": "NgayHoanThanh", "gia_tri": "@today" },
    { "loai": "thong_bao", "noi_dung": "Đã tự điền ngày cho đơn {{ma_don}}" }
  ]
}

2) Chuyển tiếp chat và gọi workflow:
{
  "ten": "Chuyển tiếp chat OHTA-受注 → OHTA-日本",
  "chu_ky_phut": 5,
  "khi": { "loai": "tin_moi", "kenh_nguon": "OHTA-受注" },
  "dieu_kien": [],
  "lam": [
    { "loai": "chuyen_tiep_tin", "kenh_dich": "OHTA-日本" },
    { "loai": "chay_workflow", "workflow": "xu-ly-don-moi" }
  ]
}

## Yêu cầu của tôi:
<mô tả ngắn gọn việc bạn muốn tự động ở đây>
```
