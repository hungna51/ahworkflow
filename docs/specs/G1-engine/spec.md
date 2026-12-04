# G1: Engine chạy không cần giao diện (bản nháp, chờ duyệt)

Trạng thái: **NHÁP**. Chủ dự án duyệt xong mới viết `plan.md`.
Nguồn: `docs/decisions.md`. Tài liệu này nói G1 **làm gì**, không nói làm thế nào.

## Mục tiêu

Sau G1, có thể mô tả một dây chuyền bằng `workflow.json`, chạy nó bằng dòng lệnh, thả file vào thư mục và thấy job đi qua từng khối, dừng đúng chỗ khi lỗi, chạy tiếp khi bật lại, và không mất gì khi tắt giữa chừng. Chưa có giao diện.

## Ngoài phạm vi G1

Giao diện (G2). Cron, Loop, Duyệt tay (G3). Phòng AI, model, chi phí (G4). Cài plugin từ kho, Đơn hàng, Files, Trợ lý (G5). WebAssembly. Nhiều người dùng.

## Câu chuyện người dùng

1. **Định nghĩa luồng.** Tôi viết `workflow.json` gồm khối, cổng có kiểu và dây. Engine đọc được, và từ chối kèm lý do rõ nếu: dây nối sai kiểu, đồ thị có vòng, cổng không tồn tại, hoặc `schema_version` mới hơn engine.
2. **Kích hoạt bằng tay.** Tôi chạy `ahw run <workflow> --trigger <khối-đầu-vào> [--text ...] [--file ...]`. Một job mới được tạo với mã riêng.
3. **Theo dõi thư mục.** Khối Đầu vào kiểu theo dõi thư mục tạo một job cho mỗi file mới xuất hiện.
4. **Khối tiến trình.** Khối Chạy Tool gọi một chương trình ngoài theo giao thức plugin (`docs/decisions.md`, mục Plugin). Thư mục làm việc là `workspaces/<khối>/<job>/`. Mã thoát khác 0 là lỗi.
5. **Dữ liệu đi theo cổng.** Đầu ra có dây được chuyển vào đầu vào của khối sau. Đầu ra không có dây giữ lại ở khối tạo ra nó. Khối lưu đầu vào của mình.
6. **If và Merge.** If chuyển job sang một trong các cổng ra theo điều kiện trên dữ liệu json/text. Merge chỉ chạy khi job có đủ dữ liệu ở mọi cổng vào.
7. **Ghi file.** Khối Đầu ra chép dữ liệu nhận được vào một thư mục đích cấu hình sẵn.
8. **Lỗi thì tạm dừng.** Khối lỗi thử lại theo `retry`. Hết lượt thì khối chuyển sang "Lỗi, tạm dừng" và phát sự kiện. Job mới xếp hàng chờ ở khối đó, khối phía trước vẫn chạy, nhánh độc lập vẫn chạy.
9. **Bật lại.** Tôi chạy `ahw resume <workflow> <khối>`, và khối xử lý tiếp hàng đợi theo thứ tự.
10. **Qua 1 nhịp.** `ahw step <workflow>`: mỗi khối đang có job chờ xử lý đúng một job.
11. **Tắt giữa chừng không mất gì.** Kill tiến trình giữa lúc chạy, mở lại: hàng đợi, trạng thái tạm dừng, dữ liệu còn nguyên. Job đang chạy dở được chạy lại ở đúng khối đó.
12. **Xem job.** `ahw job <workflow> <job>` cho biết job đã qua khối nào, đang ở đâu, dừng vì sao. Dữ liệu lấy từ `runs/<job>/events.jsonl`.

## Tiêu chí nghiệm thu

- Một bộ workflow mẫu trong `examples/` chạy được bằng các lệnh trên, gồm ít nhất: một dây chuyền thẳng, một nhánh If, một Merge, và một khối cố ý lỗi.
- Test tự động phủ: kiểm tra kiểu dây, chặn vòng, tạm dừng khi lỗi và chạy tiếp, nhánh độc lập không bị chặn, Merge chờ đủ, đầu ra không dây được giữ lại, khôi phục sau khi kill tiến trình.
- Plugin có sẵn và plugin tiến trình đăng ký qua cùng một bộ đăng ký. Test chứng minh lõi không phân biệt hai loại.
- CI xanh.

## Câu hỏi mở (cần chốt trước `plan.md`)

1. **Công tắc tắt khối.** Spec gốc: tắt khối = "tạm bỏ qua khối khi chạy thử" (dữ liệu chuyển thẳng đi tiếp). Q22: "bật lại" = khối giữ hàng đợi rồi chạy tiếp. Hai nghĩa khác nhau. Đề xuất: công tắc tắt = **tạm dừng, giữ hàng đợi** (giống trạng thái lỗi nhưng do người bấm), còn "bỏ qua khối" để sau nếu cần.
2. **"Chuyển" đầu ra có dây là di chuyển hay chép.** Đề xuất: di chuyển (đầu ra chỉ còn ở đầu vào của khối sau, đúng Q37 "chỉ lưu đầu vào"). Nếu một cổng ra nối tới hai khối thì chép cho mỗi khối.
3. **Điều kiện của If** viết bằng gì. Đề xuất G1: so sánh đơn giản trên một trường json (`==`, `!=`, `>`, `<`, `contains`, `exists`). Biểu thức đầy đủ để sau.
4. **Thời gian lưu giữ** workspace và nhật ký. Đề xuất G1: không tự xóa. Dọn dẹp làm cùng Cài đặt ở G5.
