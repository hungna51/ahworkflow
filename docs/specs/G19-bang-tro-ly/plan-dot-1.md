# G19 đợt 1: kế hoạch và bộ test

Theo `spec.md` mục 2 và mục 7. Mẫu đã duyệt là chuẩn về hình thức.

## Chốt kỹ thuật

| Việc | Cách làm |
|---|---|
| Cài đặt | `AssistantSettings` thêm `panel_open` (mặc định `true`) và `panel_width` (mặc định 420, ít nhất 320). Giữ tên trường `bubble` cho công tắc "Hiện nút Trợ lý" để đọc được tệp cũ. Bỏ `bubble_pos`; tệp cũ còn trường này vẫn đọc được. |
| Thẻ câu hỏi | Công cụ `ask_user` ở `ahw-core/src/assistant/ask.rs`. Không nằm trong bảng 33 công cụ; chỉ thêm vào khi gọi `Agent::with_questions()`. Thẻ đi qua `Confirmer` với `Decision::Answer`. Đóng thẻ là từ chối: công cụ trả lỗi, bản nháp không tự gộp. |
| Ảnh đính kèm | Model có `input_image` thì gửi ảnh. Tệp ảnh nằm trong thư mục của cuộc chat, sự kiện `Images` chỉ giữ tên tệp. Model không đọc được ảnh thì báo rõ và giữ nguyên nội dung đang soạn. |
| Tệp đính kèm khác | Chép vào `assistant/sessions/<id>/files/`, tin nhắn ghi đường dẫn để model đọc bằng `read_log`. |
| Hàng chờ tin | Giữ trong `Assistant` (ahw-app), theo từng cuộc chat. Vòng hỏi trạng thái gửi tin kế khi cuộc chat rảnh. |
| Trạng thái màn hình | Đưa lên `app()` để nút ở thanh tiêu đề, chuông và bảng dùng chung. |
| Bố cục | Cột `aside` ngoài cùng bên phải trong `Shell`, sau bảng Tệp. Dưới 640px bảng chiếm chỗ trang và bảng Tệp. |
| Nội dung bảng | Giữ `ChatBox`, `BoxView`, `MultiView` và các `data-role` cũ, đổi cách vẽ theo mẫu. |

## Việc

1. **Lõi** (nhánh `feat/g19-loi-dot-1`): cài đặt, `ask_user`, ảnh đính kèm. Test: `crates/ahw-core/tests/g19_bang_tro_ly.rs`.
2. **App** (nhánh `feat/g19-bang-phai`): nút, cột phải, chuông, dòng thời gian, thẻ câu hỏi, xếp hàng, đính kèm, `@`, `/`, chi phí; bỏ bong bóng.

## Bộ test

### Lõi (khóa)

| Mã | Kiểm |
|---|---|
| G19-01 | Mặc định: bảng hiện, rộng 420; lưu và đọc lại đúng; tệp cũ có `bubble_pos` vẫn đọc được |
| G19-02 | `ask_user` không nằm trong `Tools::specs()`; chỉ có trong yêu cầu gửi model khi bật |
| G19-03 | Trả lời thẻ 4 câu: kết quả công cụ có đủ câu trả lời, lượt chạy tiếp |
| G19-04 | Đóng thẻ: công cụ báo lỗi, lượt kết thúc là `Refused` |
| G19-05 | Đối số sai (không có câu nào, câu ít hơn 2 lựa chọn): báo lỗi cho model, không hiện thẻ |
| G19-06 | Gửi kèm ảnh: model nhận `UserParts`; lượt sau lịch sử vẫn có ảnh |

### App

| Mã | Kiểm |
|---|---|
| G19-11 | Nút ở giữa nút Tệp và chuông, có tên đọc được, sáng khi bảng hiện, có số cuộc đang chạy, có `!` khi chờ |
| G19-12 | Bảng là cột sau bảng Tệp; mở cả hai cùng được; độ rộng đổi bằng phím mũi tên, không dưới 320 |
| G19-13 | Dưới 640px bảng chiếm chỗ trang; không có bề rộng cố định làm tràn 375px |
| G19-14 | Chuông có dòng "Trợ lý đang chờ bạn" khi bảng ẩn; bấm thì mở đúng cuộc chat |
| G19-15 | Thẻ câu hỏi: tab, lựa chọn đánh số, ô "Khác", chọn nhiều, phím số, `Esc` |
| G19-16 | Đang chạy vẫn gửi được: tin xếp hàng, thấy được, bỏ được, tới lượt thì gửi |
| G19-17 | `/` liệt kê skill của AHW, `@` liệt kê tệp; đính kèm ảnh với model không đọc ảnh thì báo |
| G19-18 | Đáy bảng có tổng token và chi phí của cuộc chat |
| G19-19 | Không còn mã bong bóng; mọi test trợ lý cũ còn đúng vẫn chạy |

Test cũ về bong bóng (`as25_*`, phần bong bóng trong `ad35_*`) kiểm hành vi mà spec bỏ, nên được thay bằng G19-11 và G19-19.
