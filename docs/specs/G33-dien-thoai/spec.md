# G33: Điều khiển AHWorkflow từ điện thoại và máy tính bảng

Ngày: 01/01/2027. Người viết: AI.
Trạng thái: **PO đã duyệt ngày 01/01/2027, làm cả ba đợt.** PO đã duyệt mẫu điện thoại ngày 01/01/2027, bảo làm thêm bản máy tính bảng màn hình ngang, rồi bảo thêm phần duyệt dữ liệu cần xác nhận.

Mẫu bấm được: `g33-spec/mau-dien-thoai.html` (có cả hai bản, dữ liệu giả).

## 0. Ý chính

1. Một ứng dụng Android (APK) nối về AHWorkflow đang chạy trên máy tính của PO.
2. PO xem các phiên AI đang chạy, trả lời câu hỏi, duyệt gửi, nhắn thêm, dừng phiên, xác nhận dữ liệu của Kho tri thức và nhắn Trợ lý khi không ngồi ở máy.
3. Một APK dùng cho cả điện thoại và máy tính bảng. Màn hình rộng thì tự đổi sang bản ngang.
4. AHWorkflow vẫn làm mọi việc ở máy tính. APK không chạy AI, không giữ đơn, không nói chuyện thẳng với plugin.

### Không làm

- Sơ đồ Workflow, Kho dữ liệu, trang Cài đặt đầy đủ: vẫn làm ở máy tính. Kho tri thức chỉ có phần Chờ xác nhận, không sửa bảng.
- iPhone, iPad.
- Nhiều người dùng. Chỉ máy của PO được ghép, đúng luật "AHW chỉ làm thay việc của PO".
- Đưa lên Google Play. Cài bằng tệp APK.

## 1. Cách nối

| Cách | Được | Mất |
|---|---|---|
| **A. Mạng riêng Tailscale (đề xuất)** | Không mở cổng ra internet, đường truyền mã hóa sẵn, không cần máy chủ | Phải cài Tailscale và đăng nhập ở cả hai máy |
| B. Qua máy chủ 192.168.1.59 | Hợp khi nhiều người dùng | Thêm phần trung chuyển, thêm VPN, thêm một chỗ có thể hỏng |
| C. Duyệt bằng tin Teams, không có APK | Ít việc nhất | Không xem được phiên đang chạy, khó xem hình |

1. AHWorkflow mở một cổng chỉ nghe ở địa chỉ Tailscale của máy tính. Máy trong mạng công ty và ngoài internet không gọi tới được.
2. Mặc định **tắt**. PO bật ở Cài đặt, trang mới **Điện thoại**.
3. Chưa có Tailscale thì trang đó nói rõ thiếu gì, không mở cổng ở chỗ khác để thay.
4. Giao diện do AHWorkflow cấp. Cập nhật AHWorkflow là điện thoại có giao diện mới, không phải cài lại APK.

## 2. Ghép máy và an toàn

5. Trang Điện thoại có nút **Ghép điện thoại**, hiện mã QR dùng một lần, hết hạn sau 5 phút.
6. Mỗi máy có khóa riêng. Trang Điện thoại liệt kê các máy đã ghép, lần nối cuối, và nút **Gỡ**. Gỡ xong máy đó mất quyền ngay, kể cả đang mở.
7. Các việc sau phải qua vân tay hoặc mã khóa màn hình: gửi lên Teams, Làm đơn, Chạy lượt bị lỡ, bật tắt Tự nhận và gửi đơn, cho phép thẻ xin phép của AI. AHWorkflow tự kiểm được là đã qua bước này, không chỉ tin lời APK.
8. Xem, trả lời câu hỏi, nhắn thêm, dừng phiên: không hỏi vân tay. Mở app sau 5 phút không dùng thì hỏi lại một lần.
9. Màn hình khóa chỉ hiện mã đơn và loại việc. Không có tên khách, nội dung tin hay hình.
10. Điện thoại không lưu bản vẽ hay nhật ký sau khi đóng app.
11. Việc làm từ điện thoại ghi vào Nhật ký thao tác, có tên máy.

## 3. Các trang

### Chờ bạn

12. Gồm: thẻ duyệt gửi, câu hỏi của AI, thẻ xin phép, cảnh báo Canh đơn, lượt hẹn bị lỡ. Cùng nội dung và cùng nút với AHWorkflow trên máy tính.
13. Thẻ duyệt gửi hiện đủ: gửi tới ai, tin, tệp, cột sẽ đổi, hình đính kèm. Hình bấm vào thì phóng to được.
14. Thẻ đã được xử lý ở máy tính thì biến mất ở điện thoại, và ngược lại. Bấm trúng thẻ vừa hết thì báo "Thẻ này không còn chờ", không gửi lần hai.

### Chờ bạn, phần Dữ liệu

14a. Trang Chờ bạn chia hai phần: **Việc AI** và **Dữ liệu**. Dữ liệu là các dòng ở mục **Chờ xác nhận** của Kho tri thức, cùng nội dung với máy tính.
14b. Mỗi dòng hiện tên, bảng, lý do, bằng chứng và nguồn trước khi bấm. Bấm nguồn thì mở được tin hoặc hình gốc.
14c. Nút theo lý do, đúng như trên máy tính:

| Lý do | Nút |
|---|---|
| Thiếu dữ liệu | Ô giá trị, ô Người trả lời, **Duyệt**. Khổ tấm có thêm **Không có** |
| Hai bằng chứng khác nhau | **Giữ** giá trị đang dùng, hoặc **Lấy** giá trị mới |
| Thiếu bằng chứng | **Xác nhận** bằng chứng tìm được. Chưa tìm được thì chỉ xem, làm tiếp ở máy tính |
| Nguồn đã đổi | Xem nguồn đang ghi gì, rồi **Xác nhận** lại |

14d. **Xác nhận nhiều dòng**: chỉ gồm dòng đã có bằng chứng. Bỏ qua dòng chưa có câu trả lời và dòng có hai bằng chứng khác nhau. Trước khi ghi, hiện danh sách và số dòng bị bỏ qua.
14e. Người ký là tên người dùng đã đặt ở máy tính. Người đó phải có quyền xác nhận; không có thì báo và không ghi.
14f. Hỏi vân tay một lần, dùng cho các dòng tiếp theo trong 5 phút. Xác nhận nhiều dòng thì luôn hỏi.
14g. Kho kiểm giá trị. Kho từ chối thì chữ đã gõ còn nguyên và nói rõ ô nào sai. Duyệt nhầm thì hoàn tác ở Lịch sử trên máy tính.
14h. Số đỏ ở trang Chờ bạn chỉ đếm Việc AI. Dữ liệu không gửi thông báo.

### Phiên

15. Cùng danh sách với bảng **Đơn đang chạy và chờ** của AHWorkflow, chia nhóm Chờ bạn, Đang chạy, Chờ tới lượt, Vừa xong, Đã dừng.
16. Mỗi dòng có tên, bước đang làm, giờ bắt đầu bước, thanh bước. Phiên đang đợi ghi lý do: thứ mấy trong hàng, hoặc hết hạn mức và chạy tiếp lúc mấy giờ.
17. Số bước và tên bước lấy từ sơ đồ của skill, không cố định là 9. Phiên không báo bước thì không có thanh, chỉ ghi việc mới nhất.
18. Mở một phiên thì thấy nhật ký chạy tới đâu hiện tới đó, chậm nhất 3 giây. Bấm một dòng lệnh để xem kết quả.
19. Nhắn thêm cho phiên và **Dừng phiên** ngay tại đó. Đang gõ dở hoặc đang mở một dòng thì cập nhật mới không làm mất.
20. Nút **Làm đơn**: nhập mã đơn, AHWorkflow mở phiên như khi bấm ở máy tính.

### Trợ lý

21. Nói chuyện với cùng Trợ lý trên máy tính, tiếp được chat đang mở. Luật hỏi trước giữ như G25.

### Máy

22. Tình trạng kết nối, công tắc **Tự nhận và gửi đơn** (đúng công tắc đang có), chọn loại thông báo, việc đã làm từ máy này, Gỡ máy này.

### Mất kết nối

23. Hiện giờ của dữ liệu đang xem và khóa mọi nút làm thay đổi. Không giữ lệnh để gửi sau.
24. Không biết một lệnh gửi Teams đã tới chưa thì nói đúng như vậy, theo cổng gửi đang có.

## 4. Hai bản màn hình

| | Điện thoại (đứng) | Máy tính bảng (ngang) |
|---|---|---|
| Thanh trang | Ở dưới | Ở bên trái |
| Chờ bạn, Việc AI | Danh sách thẻ | Danh sách bên trái; thẻ và nhật ký phiên bên phải |
| Chờ bạn, Dữ liệu | Danh sách thẻ | Danh sách bên trái; bằng chứng và nút bên phải |
| Phiên | Danh sách, bấm vào thì sang trang phiên | Danh sách bên trái, phiên bên phải |
| Trong phiên | Đổi qua lại Nhật ký và Các bước, Nhật ký trước | Nhật ký và Các bước nằm cạnh nhau |

25. Đổi bản theo bề ngang màn hình, không theo loại máy: trên 800 điểm thì dùng bản ngang. Xoay máy thì đổi ngay, giữ phiên đang xem và chữ đang gõ.
26. Theo nền sáng, tối của thiết bị. Vùng bấm tối thiểu 44 điểm.

## 5. Thông báo

27. Báo khi có việc chờ bạn, Canh đơn thấy bất thường, đơn làm xong. Mỗi loại bật tắt riêng; loại cuối tắt sẵn.
28. Bấm thông báo thì mở đúng việc đó.
29. APK tự giữ đường nối về máy tính, không qua dịch vụ của Google. Đổi lại: Android luôn hiện một dòng "AHWorkflow đang nối", tốn thêm một ít pin, và tắt Tailscale trên điện thoại thì không có thông báo.

## 6. Trợ lý làm việc này bằng gì

| Việc | Trợ lý |
|---|---|
| Xem máy nào đã ghép, lần nối cuối | Thêm vào công cụ đọc cài đặt đang có |
| Chọn loại thông báo | Công cụ cài đặt của app |
| Ghép máy, gỡ máy, bật tắt cổng | Chỉ người dùng: đây là quyền vào AHWorkflow từ xa |
| Xem dòng dữ liệu đang chờ, điền đề nghị | Công cụ kho đang có |
| Xác nhận dữ liệu, chọn một trong hai | Chỉ người dùng: kho cần dấu của người (G22 điều 37) |
| Duyệt gửi, trả lời thẻ từ điện thoại | Chỉ người dùng, như G22 điều 37 |
| Các việc khác trên điện thoại | Trợ lý đã làm được trên máy tính, không cần công cụ mới |

## 7. Đã có gì trong mã

Xem ở `origin/main`, commit `be41148`.

| Cần | Đã có |
|---|---|
| Danh sách phiên, nhóm, bước, giờ, lý do chờ | `order_ai/now.rs`, kiểu `Task` ở `quy_trinh/chay.rs` |
| Nội dung một phiên | `OrderAi::view` ở `order_ai/hub.rs` |
| Nhắn, dừng, trả lời, duyệt, bỏ | `OrderAi::act` ở `order_ai/hub.rs`; nút trên máy tính cũng đi đường này |
| Dòng dữ liệu chờ xác nhận, bằng chứng | `ahw-core/src/plugin_kho_du.rs`, màn hình `plugin_kho_cho.rs` |
| Chỗ cất khóa | `ahw-core/src/secrets.rs` |
| Cổng cho máy khác gọi vào | **Chưa có** |
| Trang web cho điện thoại, APK | **Chưa có** |

Danh sách phiên đầy đủ hiện nằm trong màn hình Workflow, nên phải đưa ra chỗ dùng chung. Máy AI-OFT chưa có Java và bộ công cụ Android, phải cài để build APK.

## 8. Chia đợt

| Đợt | Làm |
|---|---|
| 1 | Cổng, ghép máy, vân tay, trang Chờ bạn và Phiên cho cả hai bản màn hình, APK cài được |
| 2 | Thông báo, phần Dữ liệu cần xác nhận |
| 3 | Trang Trợ lý và trang Máy |

Mỗi đợt test xanh thì gộp và cài, lúc không có phiên đơn đang chạy.

## 9. PO phải tự làm

- Cài Tailscale ở máy tính, điện thoại, máy tính bảng và đăng nhập cùng một tài khoản.
- Cài tệp APK và cho phép cài từ nguồn ngoài.
- Để Windows không tự ngủ. Máy ngủ thì điện thoại không nối được; tôi không thấy AHWorkflow có phần giữ máy thức.

## 10. Nghiệm thu

1. Điện thoại dùng 4G, không có Wi-Fi công ty: mở app thấy danh sách phiên giống máy tính.
2. Một phiên đang chạy: bước và nhật ký trên điện thoại đổi theo trong 3 giây.
3. Trả lời câu hỏi từ điện thoại: phiên chạy tiếp, thẻ trên máy tính biến mất.
4. Duyệt gửi ở đơn thử 132307: hỏi vân tay, chuỗi đơn có đúng một tin. Bấm hai lần liền vẫn một tin.
5. Hủy vân tay: không có gì được gửi.
6. Gọi thẳng vào cổng, không có khóa hoặc thiếu bước vân tay: bị từ chối.
7. Máy khác trong mạng công ty không có Tailscale: không nối được vào cổng.
8. Mã QR dùng lần hai hoặc sau 5 phút: bị từ chối. Gỡ máy khi đang mở app: app về màn ghép.
9. Tắt AHWorkflow: điện thoại báo mất kết nối, nút khóa. Mở lại thì tự nối.
10. Màn hình khóa không lộ tên khách hay nội dung tin.
11. Máy tính bảng ngang 1280×800 và 1024×768, điện thoại 375 điểm, nền sáng và tối: không tràn ngang. Xoay máy khi đang gõ: chữ còn nguyên.
12. Duyệt một dòng ở bản sao của kho: dòng biến mất ở cả máy tính, Lịch sử ghi đúng người trả lời và người duyệt. Hoàn tác được.
13. Khổ viết `5x`: bị từ chối, chữ còn nguyên, kho không đổi.
14. Xác nhận nhiều dòng: số dòng ghi và số dòng bỏ qua đúng như hộp xác nhận. Dòng có hai bằng chứng khác nhau không bị ghi.
15. Cùng một dòng vừa được duyệt ở máy tính: điện thoại báo dòng này không còn chờ, không ghi đè.
16. Người dùng máy tính không có quyền xác nhận: không ghi được từ điện thoại.
17. Tắt công tắc Điện thoại: cổng đóng, AHWorkflow chạy như trước G33.

## 11. Tôi đã chọn sẵn

PO chỉ cần nói chỗ nào muốn khác.

| Câu | Tôi chọn | Nếu khác |
|---|---|---|
| Nối bằng gì | Tailscale | Máy chủ 192.168.1.59, làm lâu hơn |
| Thông báo | APK tự giữ đường nối | Qua Google: đỡ tốn pin, nhưng Google biết lúc nào có thông báo |
| Trong phiên trên điện thoại | Nhật ký hiện trước | Các bước hiện trước |
| Dừng phiên | Không hỏi vân tay, để dừng cho nhanh | Hỏi vân tay |
| Đợt đầu | Việc AI và Phiên | Đưa Dữ liệu hoặc Trợ lý lên trước |
| Xác nhận nhiều dòng trên điện thoại | Có, kèm danh sách và vân tay | Chỉ cho từng dòng |
