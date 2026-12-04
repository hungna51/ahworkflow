# G1: Engine chạy không cần giao diện

Trạng thái: **bước 4 xong** (plan và checklist duyệt 2026-12-04). Tiếp theo: `tasks.md` (bước 5-6), `tests.md` (bước 7).
Nguồn: `docs/decisions.md`. Tài liệu này nói G1 **làm gì**, không nói làm thế nào.

## Mục tiêu

Sau G1, có thể mô tả một dây chuyền bằng `workflow.json`, chạy nó bằng dòng lệnh, thả file vào thư mục và thấy job đi qua từng khối, dừng đúng chỗ khi lỗi, chạy tiếp khi bật lại, và không mất gì khi tắt giữa chừng. Chưa có giao diện.

## Ngoài phạm vi G1

Giao diện (G2). Cron, Duyệt tay (G3). Phòng AI, model, chi phí (G4). Cài plugin từ kho, Đơn hàng, Files, Trợ lý, tự dọn dữ liệu cũ (G5). WebAssembly. Nhiều người dùng. Giao việc lần lượt cho nhiều khối giống nhau để chạy nhanh hơn.

## Câu chuyện người dùng

1. **Định nghĩa luồng.** Tôi viết `workflow.json` gồm khối, cổng có kiểu và dây. Engine đọc được, và từ chối kèm lý do rõ nếu: dây nối sai kiểu, đồ thị có vòng, cổng không tồn tại, biểu thức If sai cú pháp, hoặc `schema_version` mới hơn engine.
2. **Chạy engine và kích hoạt bằng tay.** `ahw run <workflow>` chạy engine liên tục tới khi Ctrl+C. `ahw trigger <workflow> <khối-đầu-vào> [--text ...] [--file ...]` tạo một job mới có mã riêng; engine đang chạy thì xử lý ngay, chưa chạy thì job chờ tới lần `run` sau.
3. **Theo dõi thư mục.** Khối Đầu vào kiểu theo dõi thư mục tạo một job cho mỗi file **mới** xuất hiện (file có sẵn lúc bật không tính), sau khi file đứng yên 2 giây. File được chép vào job, file gốc giữ nguyên.
4. **Khối tiến trình.** Khối Chạy Tool gọi một chương trình ngoài theo giao thức plugin (`docs/decisions.md`, mục Plugin). Thư mục làm việc là `workspaces/<khối>/<job>/`. Mã thoát khác 0 là lỗi.
5. **Dữ liệu đi theo cổng.** Đầu ra có dây được **di chuyển** vào đầu vào của khối sau; một cổng ra nối tới nhiều khối thì mỗi khối nhận một bản chép. Đầu ra không có dây giữ lại ở khối tạo ra nó. Khối lưu đầu vào của mình.
6. **If.** If chuyển job sang cổng `true` hoặc `false` theo một biểu thức **CEL** trên dữ liệu của job, ví dụ `data.so_tam > 5 && data.vat_lieu == "SUS"`. Biểu thức được kiểm tra cú pháp lúc nạp workflow. Biểu thức lỗi lúc chạy (thiếu trường, sai kiểu) tính là lỗi của khối.
7. **Chia và gom.** Khối **Chia** nhận một danh sách (json mảng, hoặc thư mục nhiều file) và tách thành **job con**, mỗi phần tử một job con, mang mã `<job>.<thứ-tự>`. Các khối sau xử lý job con song song. Khối **Merge** ở chế độ gom chờ đủ mọi job con của cùng một job cha rồi gộp kết quả theo đúng thứ tự thành một gói cho job cha. Job con lỗi thì khối của nó tạm dừng như mọi job khác, và Merge tiếp tục chờ.
8. **Merge nhiều nhánh.** Merge ở chế độ nhánh chỉ chạy khi job có đủ dữ liệu ở mọi cổng vào.
9. **Ghi file.** Khối Đầu ra chép dữ liệu nhận được vào một thư mục đích cấu hình sẵn.
10. **Lỗi thì tạm dừng.** Khối lỗi thử lại theo `retry`. Hết lượt thì khối chuyển sang "Lỗi, tạm dừng" và phát sự kiện. Job mới xếp hàng chờ ở khối đó, khối phía trước vẫn chạy, nhánh độc lập vẫn chạy.
11. **Tắt khối bằng tay.** `ahw pause <workflow> <khối>`: khối tạm dừng như khi lỗi, giữ nguyên hàng đợi.
12. **Bật lại.** `ahw resume <workflow> <khối>`: khối xử lý tiếp hàng đợi theo thứ tự, dù trước đó tạm dừng vì lỗi hay vì bị tắt.
13. **Qua 1 nhịp.** `ahw step <workflow>`: mỗi khối đang có job chờ xử lý đúng một job.
14. **Tắt giữa chừng không mất gì.** Kill tiến trình giữa lúc chạy, mở lại: hàng đợi, trạng thái tạm dừng, dữ liệu còn nguyên. Job đang chạy dở được chạy lại ở đúng khối đó.
15. **Xem job.** `ahw job <workflow> <job>` cho biết job (và các job con) đã qua khối nào, đang ở đâu, dừng vì sao. Dữ liệu lấy từ `runs/<job>/events.jsonl`.
16. **Không tự xóa.** G1 không xóa workspace hay nhật ký nào, kể cả của job đã xong.

## Tiêu chí nghiệm thu

- Workflow mẫu trong `examples/` chạy được bằng các lệnh trên, gồm ít nhất: một dây chuyền thẳng, một nhánh If, một Merge nhánh, một Chia rồi gom, và một khối cố ý lỗi.
- Test tự động phủ: kiểm tra kiểu dây, chặn vòng, biểu thức CEL sai bị từ chối lúc nạp, tạm dừng khi lỗi và chạy tiếp, tắt bằng tay và bật lại, nhánh độc lập không bị chặn, Merge chờ đủ (cả hai chế độ), Chia ra N job con và gom đúng thứ tự, di chuyển và chép khi một cổng nối nhiều khối, đầu ra không dây được giữ lại, khôi phục sau khi kill tiến trình.
- Plugin có sẵn và plugin tiến trình đăng ký qua cùng một bộ đăng ký. Test chứng minh lõi không phân biệt hai loại.
- CI xanh.

## Câu hỏi đã chốt (bước 2)

| # | Câu hỏi | Chốt |
|---|---------|------|
| 1 | Công tắc tắt khối nghĩa là gì | Tạm dừng, giữ hàng đợi. Không có "bỏ qua khối" trong G1 |
| 2 | Đầu ra có dây: di chuyển hay chép | Di chuyển; nối nhiều khối thì chép cho mỗi khối. Thêm khối Chia tách việc thành job con (đưa `Loop` của spec gốc lên G1) |
| 3 | Điều kiện của If | Biểu thức đầy đủ theo chuẩn CEL |
| 4 | Thời gian lưu giữ | G1 không tự xóa; dọn dẹp làm ở G5 |

## Chốt ở bước 4 (checklist A1 đến A8, duyệt 2026-12-04)

| # | Chốt |
|---|------|
| A1 | Tách `ahw run` (engine chạy liên tục) và `ahw trigger` (tạo job); đã sửa story 2 |
| A2 | Theo dõi thư mục chỉ tính file mới, chờ đứng yên 2 giây, chép file vào job; đã sửa story 3 |
| A3 | Biến CEL: `data` (json của job), `files` (danh sách tên file) |
| A4 | Thử lại nghỉ 1s, 2s, 4s... tối đa 60s; `retry` mặc định 0 |
| A5 | Khối tiến trình có `timeout`, mặc định 10 phút; quá giờ là lỗi |
| A6 | Chia gặp danh sách rỗng: không tạo job con, Merge gom nhận gói rỗng và đi tiếp |
| A7 | Chia không có Merge gom phía sau là hợp lệ; `validate` chỉ cảnh báo |
| A8 | Mỗi workflow một engine: khóa `state/engine.lock`, engine thứ hai báo lỗi và thoát |
