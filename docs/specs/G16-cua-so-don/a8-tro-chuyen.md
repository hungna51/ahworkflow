# G16 đợt 2 (A8): cột trò chuyện, @, gửi tệp

Điều 21 đến 23 của `g16-spec/spec.md`. Hợp đồng plugin: `docs/hop-dong-cua-so-don.md` của repo plugin (lệnh `chat-doc`, `chat-gui`, `chat-cam-xuc`, `chat-thanh-vien`). Không thêm lệnh plugin; chỗ hợp đồng thiếu thì làm nhẹ đi và ghi `plan-g14-g18/quyet-dinh.md`.

## Kế hoạch

- `crates/ahw-core/src/order_chat.rs`: dữ liệu thuần (đọc `chat-doc`, `chat-thanh-vien`, bật tắt cảm xúc, chữ @, giới hạn tệp, giải base64).
- `crates/ahw-app/src/order_chat.rs`: `ChatView` (vẽ từ trạng thái, báo `Ca`), `ChatPane` (giữ trạng thái, gọi lệnh plugin, dịch bằng model của Trợ lý, dán tệp qua `document::eval`).
- Chỗ nối vào A7: prop `chat` của `ViewProps` (một dòng ở `order_window.rs`), chỗ 360 px của `order_view.rs`; `OrderOpen::start/call` thành `pub(crate)`.
- Không ghi thật lên Teams: test và ảnh chụp dùng plugin giả (`D:\dev\a8-fake`).

## Việc

1. Lõi: `order_chat.rs` + test CS-21..27.
2. Khung: thanh hai nút "Re: <mã>", danh sách tin, ngăn cách ngày, tin của mình bên phải, tên @ màu nhấn, ảnh, thẻ tệp + chép liên kết, "Dịch".
3. Ô trả lời: Enter gửi, Shift+Enter xuống dòng, danh sách @ (tối đa 5, ↑↓ Enter Tab Esc, Backspace xóa cả tên), nút kẹp và @.
4. Tệp: kéo thả (viền nét đứt), bấm ghim, dán Ctrl+V; thẻ chờ gửi; 10 tệp, 25 MB.
5. Cảm xúc: nút ở cuối hàng, bộ chọn 288 px (6 loại Teams, M19 chưa kiểm), bật tắt tại chỗ rồi gọi `chat-cam-xuc`.
6. Bước 9: chụp đối chiếu ảnh 28, 29, 30, 35 (2 theme × 1500/375 px).

## Test

| Mã | Điều | Kiểm gì |
|---|---|---|
| CS-21 | 21.1 | `chat-doc`: 0, 1, 2 chuỗi; tin của mình; cảm xúc; thiếu danh sách loại thì dùng 6 loại Teams |
| CS-22 | 21.5 | bấm cảm xúc bật tắt, số tăng giảm, về 0 thì bỏ |
| CS-23 | 21.2, 22 | thành viên theo thứ tự Graph; dòng ngăn ngày tiếng Việt |
| CS-24 | 22 | `@` mở tìm kiếm chỉ ở đầu từ; chọn chèn "@Tên "; Backspace xóa cả tên |
| CS-25 | 22 | `tag` gửi là các thành viên có `@Tên` trong chữ, mỗi người một lần |
| CS-26 | 21.2 | tên được @ cắt ra để tô màu nhấn |
| CS-27 | 23.4 | 10 tệp, 25 MB, báo đúng câu; base64 của ảnh dán |
| CS-28 | 21.1 | hai chuỗi thì hai nút "Re: <mã>" |
| CS-29 | 21.2, 21.3 | tin của mình bên phải, @ màu nhấn, ngăn ngày, "Dịch", thẻ tệp |
| CS-30 | 21.4 | ô trả lời có gợi ý, nút kẹp, @, gửi mờ khi trống |
| CS-31 | 22 | danh sách @ tối đa 5, chữ khớp đậm, Esc đóng |
| CS-32 | 23.2 | thẻ tệp chờ gửi: tên, dung lượng, ×; chỉ có tệp vẫn gửi được |
| CS-33 | 23.1 | kéo thả: viền nét đứt và chữ "Thả tệp vào đây để đính kèm" |
| CS-34 | 21.5 | bộ chọn: tìm, 6 loại, `aria-label`, phồng khi rê; tìm thu hẹp; "dùng gần đây" |
| CS-35 | 21.5 | nhãn cảm xúc là nút bật tắt; nút thả ẩn khi tin chưa có cảm xúc |
| CS-36 | 21 | đang tải, lỗi, chưa có tin |
| CS-37 | 21.2 | bản dịch hiện dưới tin; lỗi dịch nêu lý do |

## Quyết định, chỗ chưa làm

Xem `plan-g14-g18/quyet-dinh.md` (các dòng A8): bộ chọn 6 loại (M19), không có vệt trượt giữa thẻ nhóm và không có biểu cảm bay vòng cung, khối mã không tách riêng, ảnh đại diện là chữ cái đầu.
