# G24: Đánh dấu hoàn thành hoặc bỏ đơn khỏi "Đơn đang chạy và chờ"

Ngày: 26/12/2026.
Trạng thái: **PO đã duyệt ngày 26/12/2026**. Bổ sung cho mục 6b của G20.

## 0. Vì sao làm

PO thấy đơn C129192 nằm mãi ở "Chờ bạn" với chữ "Bước 2, chờ bạn trả lời". Danh sách chỉ có nút Mở, không có cách nào cho đơn ra khỏi đó.

Xem dữ liệu ngày 26/12/2026:

- Phiên của C129192 đã bị dừng lúc 10:29. Thẻ câu hỏi đã hủy theo, nên mở ra cũng không còn gì để trả lời.
- AHW vẫn hiện đơn vì bước cuối phiên báo là bước "Dừng chờ bạn". Dòng loại này chỉ tự mất sau 7 ngày phiên không có gì mới.
- Dòng "chờ duyệt tin gửi" và "chờ xem lại" không bao giờ tự mất.
- Danh sách không xem trạng thái đơn trên Lists, nên đơn đã hoàn thành ở đó vẫn có thể nằm lại.

## 1. Kết quả cần có

1. PO cho được mọi đơn đang chờ ra khỏi danh sách, không phải đợi.
2. Đơn đã hoàn thành trên Lists tự ra khỏi danh sách.
3. Đơn đã bỏ không tự hiện lại, trừ khi có việc mới.

## 2. Menu trên từng dòng

```
Chờ bạn
C129192   Bước 2, chờ bạn trả lời        [ Mở | ⋯ ]
                                 ┌───────────────────────┐
                                 │ Đánh dấu hoàn thành   │
                                 │ Bỏ khỏi danh sách     │
                                 └───────────────────────┘
```

4. Nút **⋯** có ở các dòng của đơn trong nhóm "Chờ bạn" và "Chờ tới lượt". Đơn đang chạy không có nút này: muốn dừng thì bấm Mở rồi dừng trong phiên.
5. Dòng "Khớp điều kiện, chưa mở phiên" chỉ có "Bỏ khỏi danh sách". Dòng gộp nhiều đơn thì bỏ cả dòng, và thông báo tương ứng ở chuông cũng hết nút Chạy.
6. Dòng của chat trợ lý thường, không phải đơn, không có nút ⋯. Dòng đó tự mất khi lượt chat dừng.
6a. Thêm nút thì chữ còn ít chỗ. Ở Toàn cảnh, tên quy trình chuyển ra sau trạng thái ("Bước 2, chờ bạn trả lời. Làm đơn"), để khi thiếu chỗ thì phần bị cắt là tên quy trình.
6b. Nút Mở (hoặc Chạy) và ⋯ nằm chung một cụm có vạch ngăn. Mọi dòng có cụm cùng bề rộng, cùng chiều cao, hai mép thẳng hàng. Đơn đang chạy không có ⋯ thì nút Mở rộng hết cụm. Dòng "Chờ tới lượt" của một đơn có thêm nút Mở. Nút Chạy màu xanh, chỉ có chữ, vì bấm là AI làm đơn, tốn lượt; nút Mở màu xám vì chỉ mở ra xem. Màn hình hẹp thì mã đơn nằm trên, trạng thái nằm dưới, cụm nút cao hơn để dễ chạm.
6c. Bỏ hoặc đánh dấu xong thì cuối khung có một dòng báo kết quả. Bản mẫu: [mau.html](mau.html).

## 3. Bỏ khỏi danh sách

7. Chỉ đổi trong AHW, không ghi gì lên Lists hay Teams. Lịch sử phiên, bản vẽ và tệp của đơn giữ nguyên.
8. Phiên của đơn chuyển thành "Đã dừng", việc đang xếp hàng của đơn bị hủy.
9. Đơn không còn gì đang treo, như C129192, thì bỏ ngay, không hỏi.
10. Các trường hợp sau phải hỏi lại một câu, vì có thứ sẽ mất:

| Đơn đang | Câu hỏi nói rõ |
|---|---|
| Có thẻ câu hỏi còn trả lời được | Phiên sẽ dừng, câu hỏi bị hủy |
| Chờ duyệt tin gửi | Tin sẽ không được gửi |
| Chờ xem lại vì không rõ tin đã tới chưa | AHW sẽ không gửi lại và thôi nhắc |
| Xếp hàng hoặc chờ hết hạn mức | Việc đang chờ sẽ không chạy |

11. Đơn hiện lại khi có việc mới: PO nhắn tiếp trong phiên, chạy lại đơn, hoặc có lệnh mới từ Teams. Tắt mở AHW không làm đơn hiện lại.

## 4. Đánh dấu hoàn thành

12. Ghi Trạng thái **Đã hoàn thành** cho đơn trên Lists, thay các trạng thái đang làm, rồi bỏ đơn khỏi danh sách như mục 3.
13. Luôn hỏi trước khi ghi, có trạng thái cũ và mới, kèm câu "Không gửi tệp, không nhắn ai". Muốn nộp tệp thì vẫn dùng Gửi hoàn thành. Nếu có thứ sẽ mất theo điều 10 thì ghi chung trong câu hỏi này.
14. Ghi lỗi thì báo lý do và đơn vẫn nằm trong danh sách.
15. Đơn đã hoàn thành trên Lists thì không có mục này.

## 5. Tự bỏ

16. Đơn có trạng thái Đã hoàn thành, Đã nhập giá hoặc STOP trên Lists, và không còn trạng thái đang làm nào, thì tự ra khỏi danh sách.
17. Không tự bỏ khi phiên đang chạy, còn thẻ câu hỏi trả lời được, còn việc xếp hàng, hoặc còn tin chờ duyệt hay chờ xem lại. Các việc đó để PO quyết.
18. Không đọc được Lists thì không tự bỏ đơn nào.
19. Giữ hạn 7 ngày đang có.

## 6. Trợ lý làm việc này bằng gì

| Việc của người dùng | Công cụ của trợ lý |
|---|---|
| Xem đơn đang chạy và chờ | `process_orders` (đang có) |
| Bỏ một đơn khỏi danh sách | `order_ai` với `stop` (đang có), thêm việc hủy phần còn xếp hàng |
| Bỏ một dòng khớp điều kiện | `process_orders_drop` (mới) |
| Đánh dấu hoàn thành | `order_edit` ghi Trạng thái (đang có, hỏi trước khi ghi), rồi `order_ai` với `stop` |
| Bỏ tin chờ duyệt hoặc chờ xem lại | Chỉ người dùng: thẻ gửi do người dùng quyết, như G22 |

## 7. Kiểm khi làm xong

20. Test cho từng loại dòng ở điều 5 và 10, cho việc tự bỏ, cho việc không đọc được Lists, và cho việc tắt mở AHW sau khi bỏ.
21. Xem app thật ở giao diện tối, sáng và bề rộng 375px. Menu dùng được bằng bàn phím.
22. Ghi thật lên Lists chỉ thử ở đơn 132307, xong trả lại trạng thái cũ. C129192 để PO tự bấm.

## 8. Lựa chọn sẵn, PO đổi được

- **"Đánh dấu hoàn thành" ghi lên Lists.** Đồng nghiệp sẽ thấy đơn đã xong. Cách khác là chỉ ghi trong AHW; khi đó mục này gần như giống "Bỏ khỏi danh sách", và Lists vẫn ghi Đang triển khai.
- Không có nút hoàn tác. Bỏ nhầm thì mở đơn và nhắn tiếp, đơn hiện lại.
- Claude viết mã, build trên AI-OFT, test xanh thì gộp `main` và cài lên máy PO lúc không có phiên nào chạy, như G22 và G23.
