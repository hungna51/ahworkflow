# Quy tắc tự động (Auto) cho bảng đơn

Bước 1 (Specify) của quy trình spec-driven. PO duyệt rồi mới sang bước 3 (Plan). Chỉ nói **phải làm gì**; cách làm sẽ ở `plan.md`.

Đụng **hai repo**:
- App `hungna51/ahworkflow` (nút tia sét `Auto`, panel danh sách quy tắc, ô dán JSON, chạy thử, lịch sử, chạy nền định kỳ khi app mở, thông báo trong app, gọi workflow có sẵn).
- Plugin `hungna51/ahw-plugin-teams` (đọc/kiểm/lưu quy tắc, chạy thử không ghi, thực thi sự kiện và hành động trên SharePoint/Teams, chống trùng lặp trên máy).

## Vấn đề

Bên OhtaTeams có các tác vụ tự động như **"Tự điền ngày"** (`Máy này tự điền ngày cho 注文書2026.1-VN` — `Lần gần nhất: 21/12 12:13 — điền 1 ô`) và **"Chuyển tiếp chat OHTA-受注 → OHTA-日本"** (`Lần gần nhất: 21/12 13:09 — 0 tin`). Người dùng muốn có ô **Auto (⚡)** ngay cạnh Nhóm, Sắp xếp, Filters, Màu sắc trên bảng đơn của AHWorkflow để tự cấu hình các thao tác tự động tổng quát bằng cách **dán mã JSON**, chạy được cả **chuyển tiếp chat, cập nhật cột, hiện thông báo trong app và gọi workflow có sẵn**.

## Điều đã chốt với PO (`/grill-me`, 21/12/2026)

1. **Bộ quy tắc tổng quát:** `"Khi sự kiện X + điều kiện Y → làm hành động Z"`, khai báo bằng JSON (không cho code/biểu thức tự do).
2. **Phạm vi lưu:** riêng theo từng nguồn đơn (`list_id`), chỉ trên máy này, độc lập với chế độ xem đang mở.
3. **Kích hoạt:** chạy nền định kỳ khi app đang mở (mặc định 5 phút/lần, chỉnh được theo từng quy tắc) + nút **"Chạy ngay"**.
4. **An toàn khi thêm mới:** dán JSON hợp lệ xong **mặc định TẮT**; người dùng phải tự bật checkbox **"Máy này tự chạy ..."** và có nút **"Chạy thử (không ghi)"** trước khi bật thật.
5. **Schema JSON v1:**
   - **Sự kiện (`khi`):** dòng mới / đổi cột (`dong_moi`, `doi_cot`), quét định kỳ theo bộ lọc (`dinh_ky`), tin nhắn mới ở kênh Teams (`tin_moi`).
   - **Hành động (`lam`):** cập nhật cột đơn (`cap_nhat_cot`, hỗ trợ `@today` và giá trị cố định), gửi/chuyển tiếp tin Teams (`gui_tin`, `chuyen_tiep_tin`), hiện thông báo trong app (`thong_bao`), gọi một workflow có sẵn của AHWorkflow (`chay_workflow`, kèm mã đơn/dữ liệu đơn).
6. **Chống trùng & lịch sử:** lưu trạng thái đã xử lý theo mã đơn/tin trên máy; hiện dòng `"Lần gần nhất: DD/MM HH:mm — tóm tắt"` dưới mỗi quy tắc; xem chi tiết 50 lần chạy gần nhất; gặp lỗi ghi rõ lý do, chỉ tự tạm dừng sau **3 lần lỗi liên tiếp**.

## Điều phải làm

### 1. Nút và panel Auto (⚡)

- 1.1. Thanh công cụ tab đơn thêm nút biểu tượng **tia sét** (`data-role="orders-auto"`, chú thích `"Tự động (Auto)"`) cạnh Nhóm, Sắp xếp, Filters, Màu sắc. Nút sáng lên khi nguồn hiện tại có ít nhất 1 quy tắc đang bật.
- 1.2. Bấm mở panel bên phải (chỉ mở một trong các panel `Filters`, `Màu sắc`, `Auto` cùng lúc); bấm lại hoặc Esc thì đóng.
- 1.3. Panel hiện tên nguồn đơn, danh sách quy tắc, và nút **"+ Thêm quy tắc (JSON)"** (kèm mẫu JSON nhanh để người dùng copy/sửa).
- 1.4. Mỗi thẻ quy tắc hiện:
  - Tên quy tắc (đậm, giống mẫu ảnh).
  - Checkbox **"Máy này tự chạy cho `<nguồn>`"** để bật/tắt trên máy này.
  - Dòng trạng thái **`Lần gần nhất: DD/MM HH:mm — <tóm tắt>`** (ví dụ: `điền 1 ô`, `0 tin`, `gọi 2 workflow`, hoặc lý do lỗi nếu thất bại).
  - Các nút thao tác: **"Chạy thử"** (không ghi gì), **"Chạy ngay"**, **"Lịch sử"** (50 lần chạy gần nhất), **"Sửa JSON"**, **"Xóa"**.
  - Nếu tự tạm dừng do 3 lần lỗi liên tiếp, hiện nhãn cảnh báo **"Đã tạm dừng (lỗi 3 lần liên tiếp)"** để người dùng kiểm tra và bật lại.

### 2. Dán & kiểm tra JSON

- 2.1. Hộp thêm/sửa có ô nhập/dán mã JSON, nút chèn JSON mẫu (`Tự điền ngày`, `Chuyển tiếp chat`, `Báo workflow`), nút **"Kiểm tra"** và **"Lưu"**.
- 2.2. Kiểm tra nghiêm ngặt trước khi lưu (không ghi nếu sai, báo lỗi tiếng Việt nêu rõ khóa/giá trị sai):
  - `ten`: chuỗi 1–80 ký tự, không trùng trong cùng nguồn.
  - `chu_ky_phut`: số nguyên dương (mặc định `5`, tối thiểu `1`).
  - `khi`: đúng loại hỗ trợ (`dinh_ky`, `dong_moi`, `doi_cot`, `tin_moi`) và đủ tham số bắt buộc.
  - `dieu_kien`: chỉ dùng toán tử hợp lệ theo kiểu cột/tin (không biểu thức tự do).
  - `lam`: danh sách 1–5 hành động hợp lệ (`cap_nhat_cot`, `gui_tin`, `chuyen_tiep_tin`, `thong_bao`, `chay_workflow`).
  - Cột tham chiếu có thật trong danh sách (hoặc gắn cảnh báo nếu cột bị xóa sau này).
  - Workflow tham chiếu trong `chay_workflow` tồn tại trong AHWorkflow (hoặc báo cảnh báo rõ khi chạy nếu workflow bị xóa/tắt).
- 2.3. Quy tắc thêm mới luôn ở trạng thái **`bat: false`** (tắt) trên máy này, kể cả khi JSON dán vào có ghi `bat: true`.
- 2.4. **Mẫu cho AI:** hộp thêm/sửa JSON có nút **"Sao chép mẫu cho AI"** (kèm tệp mẫu gốc `docs/specs/auto-quy-tac-bang-don/mau-cho-ai.md`). Khi bấm, app sao chép sẵn vào clipboard một đoạn prompt hoàn chỉnh gồm:
  - mô tả schema JSON v1 (tất cả loại `khi`, `dieu_kien`, `lam`, biến `{{...}}`, định dạng `@today`),
  - danh sách **tên nội bộ & nhãn hiển thị của các cột** trong nguồn đơn đang mở (để AI điền đúng tên cột, không bịa),
  - danh sách **tên workflow có sẵn** trong AHWorkflow (để AI điền đúng `chay_workflow`),
  - 2–3 ví dụ JSON hợp lệ,
  - yêu cầu AI chỉ trả về đúng 1 khối JSON hợp lệ để người dùng dán thẳng vào ô Auto.

### 3. Thực thi, chạy thử & gọi workflow

- 3.1. **Chạy thử (`dry_run`):** đánh giá đầy đủ sự kiện/điều kiện trên dữ liệu hiện tại, trả về danh sách dòng/tin sẽ tác động và tóm tắt hành động dự kiến, **không ghi lên SharePoint, không gửi tin Teams, không kích hoạt workflow, không đánh dấu đã xử lý**.
- 3.2. **Chạy nền định kỳ:** khi app đang mở, cứ mỗi `chu_ky_phut` chạy các quy tắc đang bật (`bat == true`) của nguồn; dùng một khóa chống chạy chồng lên nhau cho cùng một quy tắc.
- 3.3. **Chống trùng lặp:** mỗi mã đơn/mã tin đã xử lý thành công bởi một quy tắc được ghi vào tệp trạng thái riêng trên máy để không lặp lại ở chu kỳ sau.
- 3.4. **Hành động `chay_workflow`:** gửi yêu cầu chạy workflow được chỉ định kèm thông tin đơn/tin (tối thiểu `ma_don`, `nguon`, tên quy tắc và dữ liệu kích hoạt).

### 4. Lưu trữ & lỗi

- 4.1. Lưu quy tắc, trạng thái bật/tắt, dấu đã xử lý và tối đa 50 bản ghi lịch sử mỗi quy tắc trên máy theo `list_id` (ghi nguyên tử, không đụng `che-do-xem.json` hay SharePoint).
- 4.2. Tệp lưu hỏng: không ghi đè, báo lỗi tiếng Việt rõ ràng trong panel.
- 4.3. Lỗi 1–2 lần liên tiếp: giữ nguyên trạng thái bật, ghi lỗi vào `Lần gần nhất` và lịch sử để lần sau thử lại. Lỗi **3 lần liên tiếp**: tự chuyển `bat = false` và gắn trạng thái tạm dừng.

## Ví dụ JSON v1 (minh họa)

```json
{
  "ten": "Tự điền ngày",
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
```

```json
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
```

## Không làm trong v1

- Không chạy code/script tự do hoặc biểu thức tùy ý.
- Không đồng bộ quy tắc hoặc trạng thái bật/tắt giữa nhiều máy.
- Không chạy nền khi đã tắt hẳn app AHWorkflow.
- Không sửa logic tag, tìm kiếm, chế độ xem mặc định hay màu dòng.
