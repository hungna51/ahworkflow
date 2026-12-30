# G21: Tab Kho dữ liệu

Duyệt 25/12/2026. Thay tab "Kho hoàn thành" của plugin Teams. Mẫu giao diện đã duyệt nằm cùng hồ sơ G21 ở máy PO, không nằm trong repo này.

## Phạm vi

Tab mặc định `("ohta-kho", "kho-du-lieu")`, cạnh "Kho tri thức". Sáu mục: Đơn, Tấm, Tin nhắn, Bảng DuckDB, Vector, Tổng quan. Cả tab chỉ xem, trừ hai việc đã có từ G18: chốt đơn và đánh dấu tấm đã xem. "Kho tri thức" giữ nguyên.

## Màn hình phải làm gì

| Mục | Nội dung |
|---|---|
| Đơn | Cây lọc (tất cả, cần xem, chưa chốt, tháng xong, công ty và chi nhánh), danh sách mới nhất trước, 60 đơn một lượt, xem dạng danh sách hoặc bảng. Hồ sơ đơn dùng chung với Kho tri thức, tách năm phần: Tấm, Tệp, Chat, Đơn liên quan, Lịch sử |
| Tấm | Lọc theo vật liệu, độ dày, công ty. Mỗi dòng dẫn về đơn |
| Tin nhắn | Tìm chữ trong tin, bấm vào kết quả mở đơn ở đúng tin đó |
| Bảng DuckDB | Sơ đồ các bảng của đơn; danh sách bảng; bản ghi, cột và mối nối của từng bảng. Bấm số đơn thì mở đơn |
| Vector | Sơ đồ điểm (phẳng hoặc 3D, ẩn được tên trên điểm lớn), đường đi của một tệp, ảnh, bảng bản ghi; tìm bằng ảnh, mã hoặc mô tả; mỗi kết quả ghi vì sao giống |
| Tổng quan | Đường đi của một đơn, đường đi của tệp CAD, số dòng từng phần của kho, quy trình đang dùng kho |

- Thiếu số thì ghi "Chưa ghi".
- "Mở thư mục", "Mở hình" và tên tệp chỉ bấm được khi máy này có thư mục của đơn. Tệp gốc có bản đổi thì có thêm "Mở DXF"; tệp chưa đổi được thì ghi lý do.
- Mất kết nối: ghi lý do, giờ nối được lần cuối và nút "Thử lại", không vẽ danh sách cũ. Máy chưa có khóa của kho thì có nút mở cài đặt plugin.
- Chưa có vector thì mục Vector ghi rõ, tệp CAD vẫn so được bằng hình học.
- Mọi thứ dùng được bằng bàn phím, ở khung 375px và hai nền sáng, tối.

## Cách hỏi kho

Màn hình gọi `<plugin> tab kho-du-lieu` với `{"hoi": [{khoa, cong_cu, args}], "lenh": {cong_cu, args}}`. Plugin trả `{"view": "kho_du_lieu", "loi", "loi_o", "xong", "hoi": {khoa: câu trả lời}, "nhan"}`. Mỗi câu hỏi là một lần gọi công cụ của kho: `kho-don`, `bang-kho`, `vector`. Kiểu dữ liệu của từng câu trả lời ở `crates/ahw-core/src/plugin_kho_dl.rs` và `plugin_kho_du.rs`.

## Trợ lý làm việc này bằng gì

Tab này không có đường riêng cho trợ lý. Trợ lý dùng các công cụ mà plugin `ohta-kho` khai trong `plugin.toml`:

| Việc trên màn hình | Công cụ của trợ lý |
|---|---|
| Xem, tìm, đếm đơn; tìm tấm; tìm tin nhắn; mở hồ sơ đơn | `xem_kho_don` |
| Chốt, mở chốt, đánh dấu tấm đã xem | `sua_kho_don` (AHW hỏi trước) |
| Tìm đơn giống bằng mã, tệp hoặc mô tả | `tim_tuong_tu` |
| Xem dữ liệu tri thức (vật liệu, khuôn, công đoạn, quy chuẩn) | `xem_du_lieu` |
| Xem bảng DuckDB, sơ đồ điểm, đường đi | Chỉ người dùng: đây là hình để người xem. Trợ lý đọc đơn, tấm, tin và dữ liệu tri thức bằng các công cụ trên |

Việc chỉ người dùng làm đã ghi vào `crates/ahw-core/src/assistant/app/viec.rs` (G22 điều 38). Công cụ của plugin không ghi ở đó, vì bảng ấy chỉ giữ công cụ của app.

## Test

`crates/ahw-core/tests/g21_kho_du_lieu.rs` (hợp đồng dữ liệu) và test cạnh mã ở `crates/ahw-app/src/plugin_dl*.rs`, `plugin_kho_don.rs`. Dữ liệu trong test là dữ liệu đặt ra.
