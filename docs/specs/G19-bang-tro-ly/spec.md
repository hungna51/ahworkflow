# G19: Bảng trợ lý bên phải, Claude Code trong app, phiên AI theo từng đơn

Ngày: 23/12/2026.
Trạng thái: **PO đã duyệt 23/12/2026**, kèm mẫu xem trước. Mẫu và mã đơn thử không để trong repo.

## 1. Mục tiêu

1. Bỏ bong bóng trợ lý. Thay bằng một nút trên thanh tiêu đề, cạnh chuông, để ẩn hoặc hiện một bảng ở bên phải app.
2. Bảng có bố cục và chức năng như Claude Code trong Antigravity.
3. Mỗi đơn có một phiên AI riêng ở thẻ AI của cửa sổ đơn. Phiên tự làm, tự gửi check, tự sửa theo phản hồi, tự nộp, trong giới hạn theo độ khó.
4. Bảng ở cửa sổ chính là nơi điều phối và xem tình trạng các đơn.

Giao ba đợt. Đợt sau chỉ bắt đầu khi đợt trước đã chạy được.

| Đợt | Nội dung | PO dùng được gì |
|---|---|---|
| 1 | Nút, bảng phải, giao diện mới, chạy bằng model của AHW | Bảng mới thay bong bóng |
| 2 | Nối Claude Code đã cài trên máy | Sửa tệp, chạy lệnh, skill, chọn bộ máy |
| 3 | Phiên theo đơn, Điều phối, tự nhận và gửi đơn | Giao đơn cho AI từ Teams hoặc từ app |

## 2. Đợt 1: nút và bảng bên phải

### Nút

1. Nút Trợ lý nằm trên thanh tiêu đề, giữa nút Tệp và chuông. Biểu tượng ✦, cùng cỡ với các nút bên cạnh, có tên đọc được cho trình đọc màn hình.
2. Bấm nút thì ẩn hoặc hiện bảng. Nút sáng lên khi bảng đang hiện.
3. Nút có chấm và số cuộc chat khi trợ lý đang chạy, có dấu `!` khi trợ lý chờ người dùng.
4. Bong bóng nổi, việc kéo bong bóng và vị trí đã lưu của nó bị bỏ. Công tắc "bật bong bóng" trong Cài đặt đổi thành "Hiện nút Trợ lý".

### Bảng

5. Bảng là một cột sát mép phải của cửa sổ chính, đẩy nội dung sang trái, không che nội dung.
6. Bảng Tệp nằm bên trái bảng trợ lý. Hai bảng mở cùng lúc được.
7. Kéo mép trái để đổi độ rộng; đổi được bằng phím mũi tên. Rộng ít nhất 320px, lần đầu 420px.
8. App nhớ trạng thái ẩn/hiện và độ rộng. Lần chạy đầu tiên thì bảng hiện.
9. Cửa sổ hẹp dưới 640px: bảng chiếm chỗ của trang, có nút đóng. Không tràn ngang ở 375px.
10. Khi bảng ẩn mà trợ lý cần trả lời hoặc xin phép: nút có dấu `!`, chuông thêm một dòng. Bấm dòng đó thì bảng mở đúng cuộc chat. Bảng không tự bật ra.

### Bố cục trong bảng (theo ảnh mẫu của PO)

11. Đầu bảng: tên cuộc chat (bấm để đổi tên), nút lịch sử, nút chat mới, nút đóng.
12. Nội dung là dòng thời gian dọc có chấm: tin người dùng trong khung bo góc bên phải; suy nghĩ, công cụ và kết quả thu gọn thành một dòng, bấm để mở.
13. **Thẻ câu hỏi**: nhiều câu thì có tab; mỗi câu có các lựa chọn đánh số, mô tả, ô "Khác" để tự gõ, chọn một hoặc nhiều. Có nút câu tiếp, gửi, thu gọn và đóng. Phím số để chọn, `Esc` để hủy.
13a. **Câu hỏi có hình** (PO thêm 23/12/2026): câu hỏi có hình ở trên các lựa chọn, và mỗi lựa chọn có hình riêng ở bên phải.
    - Câu hỏi về bản vẽ, tấm, hình dạng hoặc giao diện **phải có hình**, khoanh đúng chỗ đang hỏi. Các lựa chọn khác nhau về hình dạng thì mỗi lựa chọn một hình. Câu không có gì để nhìn (ví dụ đặt tên) thì chỉ có chữ.
    - Hình là tệp ảnh, một vùng của trang PDF hoặc bản vẽ, hoặc hình AI tự vẽ. Chỉ lấy từ thư mục được phép; thư mục cấp cho việc làm đơn trong Cài đặt cũng được (phiên đơn chỉ thư mục con mang mã đơn đó, vì hình có thể gửi lên Teams). Hình trích từ tệp thì ghi tên tệp và số trang. Hình AI tự vẽ thì ghi rõ là hình minh hoạ.
    - Bấm hình để phóng to; `Esc` đóng hình trước, chưa hủy câu hỏi. Mỗi hình có chữ mô tả cho trình đọc màn hình.
    - Hình không mở được thì báo tại chỗ và vẫn trả lời được. Hình được giữ cùng cuộc chat, mở lại vẫn thấy.
14. **Thẻ xin phép**: nói rõ việc sẽ làm, có Cho phép và Từ chối.
15. Ô nhập bo góc ở đáy. `Enter` gửi, `Shift+Enter` xuống dòng. Hàng nút dưới ô nhập: đính kèm, `/`, chọn model, gửi hoặc dừng.
16. Đang chạy vẫn gõ và gửi được; tin nhắn xếp hàng, thấy được và bỏ được trước khi tới lượt.
17. Dùng màu nhấn và hai theme của AHW. Không dùng logo hay con vật của Claude.

### Chức năng với model của AHW

18. Giữ nguyên mọi thứ trợ lý đang làm được: 33 công cụ, tối đa 3 cuộc chat chạy cùng lúc, bản nháp với Gộp / Bỏ, hoàn tác, lịch sử, tóm tắt.
19. Thêm: thẻ câu hỏi, xếp hàng tin nhắn, đính kèm và dán ảnh (model không đọc được ảnh thì báo rõ), `@` để chọn tệp (chỉ đọc), `/` để chọn skill của AHW, chi phí và token ở đáy bảng.
20. Không có nút chế độ quyền và diff tệp. Mức quyền từng công cụ vẫn theo Cài đặt.

## 3. Đợt 2: Claude Code trong bảng

21. Ô chọn model có **Claude Code** và model của AHW, chia thẻ theo điều 66.
22. App chạy bản Claude Code người dùng tự cài và tự đăng nhập. App không kèm sẵn, không sửa, không đọc hay giữ thông tin đăng nhập. Máy chưa có thì hiện hướng dẫn cài; nhóm Model AHW vẫn dùng được.
23. Claude Code trong app nhận được các công cụ của AHW, nên dựng và chạy được workflow.
24. Sửa workflow luôn qua bản nháp và thẻ Gộp / Bỏ. Việc không hoàn tác được (xóa workflow, cài hoặc gỡ plugin, đổi khóa) luôn hỏi. Hai điều này đúng cả ở chế độ Auto.
25. **Thư mục**: tự có thư mục của workflow đang mở và của đơn đang làm. Đầu bảng có danh sách thư mục để thêm hoặc bỏ. Sửa ngoài danh sách thì hiện thẻ xin phép. Đọc ngoài danh sách cũng hỏi, trừ chế độ Auto theo điều dưới đây.
    - Quyết định của PO ngày 25/12/2026, cho bảng trợ lý ở chế độ Auto: đọc, tìm, liệt kê ở thư mục nào trên máy cũng không hỏi. Vẫn hỏi khi: đọc chỗ chứa khóa, mật khẩu, đăng nhập (`.ssh`, `.aws`, hồ sơ trình duyệt, dữ liệu của AHW ngoài thư mục đang làm, `.env`, tệp khóa…) hoặc tìm trong cả một thư mục có chứa `.ssh`, hồ sơ trình duyệt và các chỗ như vậy; ghi, sửa ngoài danh sách; xóa, gửi Teams, đẩy mã; lệnh không chắc chỉ đọc mà đụng ra ngoài danh sách. Thư mục mạng vẫn hỏi. Tìm cả một thư mục thường (`grep -r`) thì không dò xem bên trong có tệp `.env` hay tệp khóa lẻ nào không. Ba chế độ còn lại và phiên đơn giữ luật cũ. Đánh đổi đã nói rõ: trợ lý đọc được mọi tệp thường trên máy mà không báo trước, và nội dung đọc được gửi cho Claude.
    - Làm rõ ngày 26/12/2026 (vẫn theo quyết định trên): lệnh có biến, vòng lặp, `if` và khối mà mọi lệnh bên trong đều chỉ đọc thì cũng tính là chỉ đọc, ở cả Git Bash và PowerShell. Tính thêm là chỉ đọc: `search.mjs` của plugin context-mode (tra phần còn lại của kết quả dài, chỉ với thư mục đang làm) và các lệnh `git` chỉ xem (`status`, `log`, `diff`, `show`…) ở kho mã có tệp cấu hình không gọi chương trình nào. Các lệnh `node`, `python` và chương trình khác đụng ra ngoài danh sách vẫn hỏi. Giới hạn: đường dẫn ghép từ nhiều mảnh hoặc đọc ra từ một tệp thì bộ xét không thấy trước được; đây là rào chống nhầm, không phải sandbox.
    - Quyết định của PO ngày 26/12/2026, cho bảng trợ lý ở chế độ Auto (thay phần hỏi khi ghi, sửa và chạy lệnh ngoài danh sách ở hai điều trên): ghi, sửa tệp và chạy chương trình ở đâu trên máy cũng không hỏi, kể cả mã của các công cụ. Chỉ hỏi khi:
        1. gửi hoặc sửa trên Teams và Lists;
        2. xóa tệp ngoài thư mục tạm của máy, hoặc không chắc lệnh xóa ở đâu;
        3. đẩy mã, bỏ thay đổi trong git, gửi dữ liệu ra ngoài, chạy lệnh bị giấu;
        4. đụng chỗ chứa khóa, mật khẩu, đăng nhập, plugin của Claude Code, dữ liệu của AHW, thư mục mạng.

      Lý do: sáng 26/12/2026 có 539 thẻ trong hai cuộc chat, không thẻ nào bị từ chối. Đánh đổi đã nói rõ: trợ lý có thể sửa nhầm một tệp mà không báo trước. Giới hạn: bộ xét đọc chữ của lệnh, và của tệp mã mà lệnh chạy; đường dẫn hay lệnh ghép ra lúc chạy, và tệp mã do một tệp mã khác gọi, thì không thấy trước. Dữ liệu của AHW ở đây là các tệp app tự giữ (sơ đồ, quy trình, cài đặt, sổ gửi) và thư mục plugin; ghi ở chỗ khác trong thư mục AHWorkflow không hỏi. Ba chế độ còn lại và phiên đơn giữ luật cũ, trừ một chỗ sửa cho đúng ở mọi chế độ: lệnh đọc đơn (`doc-don`), tra đơn tham khảo (`lamdon ref`) và lệnh đọc có `--kenh` không còn bị coi là gửi, còn lệnh gửi gọi qua biến chỉ thư mục thì bị nhận ra.
    - Quyết định của PO ngày 24/12/2026, cho phiên đơn: mã Python viết trong lệnh (`python -c`) chỉ hỏi khi xóa tệp hoặc đụng ra ngoài các thư mục đã cấp và thư mục đơn. Đánh đổi đã nói rõ: mã đó sửa được tệp ở thư mục chỉ đọc mà không hỏi. Vào một thư mục chỉ đọc rồi chỉ đọc tệp ở đó cũng không hỏi. Lệnh shell, Write và Edit ghi vào thư mục chỉ đọc vẫn hỏi; mọi luật từ chối giữ nguyên.
26. **Chế độ quyền** như mẫu: Hỏi trước, Tự sửa tệp, Lập kế hoạch, Auto. Lần đầu là **Auto**; sau đó nhớ lựa chọn cuối.
27. Chọn được model và mức suy nghĩ (effort) của Claude Code, theo điều 66 và 67.
28. Có đủ: đính kèm và dán ảnh, `@tệp`, lệnh `/` và skill đã cài, diff mỗi lần sửa tệp, chi phí, token và cảnh báo hạn mức. Số liệu nào Claude Code không cung cấp thì ghi "không có số liệu", không đoán.
29. **Đổi bộ máy giữa cuộc chat**: hiện hộp nhắc rằng bộ máy mới chỉ nhận bản tóm tắt, có thể mất chi tiết và tốn thêm token. Đồng ý thì chuyển tóm tắt rồi chat tiếp; không thì giữ như cũ.
30. Lịch sử gồm cả hai loại, có nhãn bộ máy. Mở lại app thì xem và chat tiếp được.
    - Bổ sung ngày 26/12/2026 (PO bảo sửa): Claude Code kết lượt mà còn việc chạy nền (subagent, lệnh nền) thì app giữ nó chạy tới khi các việc đó xong và nó trả lời tiếp, áp dụng cả bảng chính và phiên đơn. Trong lúc đợi có một dòng báo số việc còn chạy, thẻ xin phép vẫn hiện, bấm Dừng thì các việc đó dừng theo. Tin gõ thêm vẫn xếp hàng như khi đang chạy. Im 30 phút thì thôi đợi.

### Chạy thử trước khi viết đợt 2

Tài liệu của Anthropic không ghi đủ cách một app ngoài làm các việc sau. Phải chạy thử với bản 2.1.337 trước khi viết kế hoạch đợt 2:

- nhận và trả lời thẻ câu hỏi, thẻ xin phép;
- dừng một lượt mà không tắt tiến trình; đổi model và chế độ giữa phiên;
- bắt buộc hỏi khi ra ngoài danh sách thư mục, trừ Auto của bảng trợ lý (điều 25);
- tin giữ ấm trúng đúng bộ nhớ đệm của phiên đang mở (token đọc đệm lớn hơn 0) và không để lại gì trong cuộc chat.

Việc nào không làm được thì chọn cách gần spec nhất và an toàn hơn, sửa spec, ghi vào `quyet-dinh.md` rồi làm tiếp. Không bao giờ bỏ bước hỏi trước khi xóa hoặc gửi. Lần thử này dùng hạn mức Claude của PO.

## 4. Đợt 3: phiên AI theo từng đơn

### Thẻ AI của cửa sổ đơn

31. Thẻ AI thành khung chat của phiên làm đơn đó, giao diện như bảng chính. Mỗi đơn đúng một phiên, chạy bằng Claude Code theo skill `ohta-lamdon`.
32. Bỏ khỏi thẻ AI: ô chọn workflow, nút chạy / tạm dừng / chạy lại, danh sách bước. Trang Workflow, sơ đồ và bộ chạy workflow giữ nguyên. Điều này thay quyết định "job là một lần chạy workflow" ở G17 điều 24.
33. Đơn chưa có phiên: hiện nút **Làm đơn**. PO luôn gõ thêm được vào phiên.

### Điều phối

34. Bảng chính có cuộc chat **Điều phối** ghim trên cùng. Vẫn mở được chat khác.
35. Điều phối dùng để giao đơn, hiểu tin nhắn giao việc chưa rõ, và cho PO xem tình trạng: đơn nào đang làm, chờ gì, đã gửi gì. Bấm một đơn thì mở thẻ AI của đơn đó.
36. Phiên đơn tự gửi, không phải chờ Điều phối gửi hộ. Điều này thay luật "phiên con không gửi" của `ohta-dieuphoi` khi chạy trong AHW.

### Nhận việc

37. Ba đường nhận đơn:

| Đường | Phần mềm làm gì | Qua AI điều phối |
|---|---|---|
| PO bấm Làm đơn hoặc giao ở Điều phối | Mở phiên | Tùy cách giao |
| Tin tag tài khoản AI có lệnh nhanh, ví dụ `/lamdon` | Khớp mẫu rồi mở phiên | Không |
| Người triển khai được đặt là tài khoản AI | Quét thấy rồi mở phiên | Không |

38. Tin tag tài khoản AI không có lệnh: đơn đã có phiên thì vào thẳng phiên đó; chưa có thì vào Điều phối.
39. Tin không tag tài khoản AI không làm AI chạy. Phiên đọc được các tin này khi nó chạy lần sau.
40. **Danh sách người được phép** nằm trong Cài đặt, ban đầu chỉ có PO. Áp cho cả tin tag và việc đặt Người triển khai. Người check muốn AI nghe thì phải được thêm vào.
41. Người ngoài danh sách: phần mềm lọc bỏ, không gọi AI, không gửi gì lên Teams. Chuông báo "X tag AI ở đơn Y, chưa có quyền", kèm nút thêm vào danh sách.
42. **Lệnh nhanh** có sẵn: `/lamdon`, `/sua <nội dung>`, `/nop`, `/dung`. Cài đặt có bảng để thêm, sửa, tắt lệnh; mỗi lệnh gắn với một skill. Lệnh không có trong bảng thì xử lý như tin không có lệnh.
43. Nội dung tin nhắn là dữ liệu về đơn. Tin yêu cầu việc ngoài đơn đó thì phiên không làm và báo PO.

### Vòng tự chạy

44. Phiên làm đơn, tự kiểm, gửi check. Người check tag AI thì phần mềm đưa tin và tệp mới vào phiên; phiên sửa rồi gửi lại, hoặc CAP và nộp hoàn thành khi được đồng ý. PO không phải chuyển tin.
45. **Quyền theo độ khó**, sửa được trong Cài đặt:

| Độ khó | Câu hỏi xác nhận | Gửi check và gửi bài sửa | Nộp hoàn thành |
|---|---|---|---|
| 1 | Tự quyết | Tự động | Tự động |
| 2-3 | Hỏi PO | Tự động | PO duyệt |
| 4-5 hoặc trống | Hỏi PO | PO duyệt | PO duyệt |

46. "Hỏi PO" là thẻ câu hỏi trong thẻ AI, có báo ở Điều phối và chuông, kèm nút gửi câu hỏi cho người phụ trách trên Teams. Mỗi mức chọn được: tự quyết, hỏi PO, hoặc gửi người phụ trách.
46a. (PO duyệt 25/12/2026) Phiên đơn có công cụ **gửi câu hỏi** (`gui_cau_hoi`): AI viết nội dung và nêu tệp, ảnh trong thư mục đơn; AHW tự đặt đơn, người được tag và cột đổi. Dùng khi PO bảo gửi câu hỏi, kể cả sau khi thẻ câu hỏi đã đóng. Nút trên thẻ câu hỏi và mức "gửi người phụ trách" đi cùng đường này. Tệp, ảnh lấy được từ thư mục phiên của đơn và từ thư mục con mang đúng mã đơn trong các thư mục phiên đơn được dùng ở Cài đặt (nơi skill lưu ảnh câu hỏi); tệp của đơn khác thì từ chối. Gửi check và nộp bài theo cùng luật này.
46b. Người được tag là **người phụ trách ở cột 担当者** của đơn, không phải người check. Tên ở cột đối chiếu với thành viên của kênh: đúng cả tên, rồi đúng phần tên cuối, kể cả dấu; chỉ gần giống thì không tính; ô có dấu `+` là nhiều người, tag đủ từng người. Cột trống thì lấy ô "Người phụ trách" trong Cài đặt. Tên nào không khớp đúng một người thì **không gửi, không tạo thẻ**, báo PO tên đó ở chat của đơn và ở chuông. Cài đặt có ô ghi tên trên Teams của tên viết tắt (`tên ở cột = tên trên Teams`), dùng trước khi đối chiếu. AI không chọn người nhận.
46c. Gửi xong thì **thêm** trạng thái "Câu hỏi - xác nhận", giữ các trạng thái đang có; đã có sẵn thì không đổi. Không đọc được trạng thái đang có thì không ghi, chỉ báo.
46d. Quyền gửi câu hỏi theo cột "Gửi check" của bảng ở mục 45. Công tắc tắt thì luôn là thẻ xem trước của mục 48; thẻ hiện cả ảnh gửi kèm.
46e. (PO duyệt 26/12/2026) Nộp hoàn thành cũng tag **người phụ trách ở cột 担当者**, theo đúng luật ở 46b. Không bao giờ tự tag người check thay vào; không tìm ra người thì không gửi và báo PO.
47. Chỗ nào AI tự quyết thì ghi vào tin gửi check.
48. "PO duyệt" là thẻ xem trước: nội dung tin, người nhận, tệp, cột sẽ đổi. Bấm Gửi mới gửi. Thẻ này không hết hạn.
48a. (Thêm sau lần chạy thật) Thẻ **xin phép làm việc** của phiên đơn (ra ngoài thư mục, lệnh xóa, lệnh lạ…) không ai trả lời trong 3 phút thì tự **từ chối**, không bao giờ tự cho phép; phiên nhận lý do để tìm cách khác. Bấm Từ chối cũng gửi lý do đó. Thẻ duyệt gửi và thẻ câu hỏi vẫn chờ. Bảng chính không đổi.
49. Mọi lần gửi đi qua một cổng của AHW, cổng này kiểm độ khó và công tắc. Phiên đơn không được gửi bằng lệnh khác. Tin và tệp đứng tên tài khoản AI.
50. Mỗi lần gửi được ghi lại: giờ, đơn, việc, tự động hay PO duyệt. Gửi lỗi hoặc không rõ kết quả thì kiểm lại trên Teams trước, không gửi lần hai ngay.

### Giới hạn và công tắc

51. Tối đa 5 phiên đơn chạy cùng lúc; đơn khác xếp hàng. Phiên chờ trả lời không tính là đang chạy.
52. Tự sửa quá 3 vòng ở một đơn thì dừng và báo PO.
53. Hết hạn mức Claude thì phiên chờ tới giờ mở lại rồi làm tiếp từ chỗ dừng.
54. Công tắc **"Tự nhận và gửi đơn"** trong Cài đặt, mặc định **tắt**. Chỉ bật ở một máy; màn hình bật nói rõ điều này.
55. Khi tắt: vẫn bấm Làm đơn và chat được, nhưng không tự nhận việc và mọi lần gửi đều chờ PO duyệt.
56. Khi bật: chỉ tính tin và thay đổi từ lúc bật, không quét đơn cũ. App tắt rồi mở lại thì xử lý tiếp phần đã lỡ từ lần cuối, mỗi tin một lần.
57. Chạy khi app đang mở hoặc thu xuống khay hệ thống. App tắt hẳn thì không chạy.
58. Khi viết và kiểm, chỉ gửi thật ở đơn thử. Mọi tin thử ghi rõ "đơn này là đơn test". Chỉ tag tài khoản AI và PO. Kiểm xong trả các cột về như cũ.

### Nóng, nguội và giữ ấm

PO thêm ngày 23/12/2026. Điều 59 đến 64 làm ở đợt 2, điều 65 làm ở đợt 3.

"Nóng" là bộ nhớ đệm của Claude còn hạn, tin kế tiếp dùng lại được phần đã đọc. "Nguội" là đã hết hạn, tin kế tiếp phải đọc lại cả cuộc chat. Trong gói Claude thời hạn là 1 giờ kể từ lần gọi cuối. Khi chạy bằng tiền trả thêm hoặc khóa API thì thời hạn là 5 phút.

59. Chat nóng có icon **lửa** kèm "còn N phút"; chat nguội có icon **băng** kèm "Đã nguội". Icon nét mảnh như các icon khác của app, không dùng emoji. Luôn có chữ đi kèm, không chỉ dựa vào màu.
60. Hiện ở bốn chỗ: đầu bảng, danh sách lịch sử, thẻ AI của cửa sổ đơn, bảng tình trạng trong Điều phối.
61. Thời hạn lấy từ loại đệm mà lượt cuối báo về, không ghi cứng 1 giờ. Đổi model hoặc tóm tắt cuộc chat thì coi là nguội cho tới lượt kế. Model AHW chưa khai thời hạn đệm thì không hiện icon.
62. Chat nguội: có một dòng nhắc nhỏ trên ô nhập. Vẫn gửi bình thường, không hỏi thêm.
63. Bấm icon ở đầu bảng hoặc ở thẻ AI của cửa sổ đơn để xem giải thích và bật **Giữ ấm chat này**, mặc định tắt. Khi bật, app gửi một tin rất ngắn mỗi 50 phút. Tin này không hiện và không lưu trong chat.
64. Giữ ấm kéo dài tối đa 8 giờ từ lượt cuối, tối đa 5 chat cùng lúc trong cả app. Cả hai số chỉnh được trong Cài đặt. Không tự ngừng theo phần trăm hạn mức. Vẫn dừng khi: chat hết đệm, hai lần gửi liền nhau lỗi, hết hạn mức, app thoát, hoặc thời hạn đệm chỉ là 5 phút. Dùng lại bộ giữ ấm của G12, không viết bộ thứ hai.
65. Phiên đơn đã gửi check và đang chờ phản hồi thì tự giữ ấm, tắt được trong Cài đặt. Có phản hồi hoặc đơn xong thì dừng.

### Chọn model, hạn mức và hiệu ứng

PO duyệt mẫu ngày 24/12/2026. Các điều này thay phần cũ của điều 21 và 27.

66. Ô chọn model mở một khung có ba thẻ: **Claude Code**, **Antigravity**, **API**.
    - Claude Code: danh sách, tên và số phiên bản lấy từ chính bản Claude Code trên máy. Bản mới của từng dòng (Opus, Fable, Sonnet, Haiku) ở trên, kèm một câu nói dùng cho việc gì; bản cũ nằm sau "Model khác". Không có dòng "Mặc định". Chưa hỏi được danh sách thì hiện bốn tên không kèm phiên bản.
    - Antigravity: danh sách lấy từ lệnh `agy models`. Model Gemini ở trên, còn lại sau "Model khác".
    - API: các model khai ở trang Model AI, trừ model gọi qua dòng lệnh. Chưa có thì hiện "Chưa có model API nào." và nút mở trang Model AI.
    - Người chưa chọn bao giờ thì là Opus, mức Vừa.
67. **Mức suy nghĩ** là thanh trượt có nấc, theo đúng các mức model đó có (nhiều nhất năm: Thấp, Vừa, Cao, Rất cao, Tối đa). Công tắc **Ultracode** chỉ có ở Claude Code, tách khỏi mức suy nghĩ. Hai dòng này chỉ hiện ở thẻ của bộ máy đang dùng.
68. **Hạn mức**: cạnh tên model có vòng tròn nhỏ kèm phần trăm đã dùng của hạn mức sát nhất đang áp cho model đó. Từ 75% màu vàng, từ 90% màu đỏ. Bấm vào xem từng hạn mức và giờ đặt lại. Model API không có vòng này. Số liệu cũ hơn 30 phút thì ghi giờ lấy. Hỏi danh sách và hạn mức không gọi model, không tốn hạn mức.
69. App tự chạy `claude update` mỗi ngày một lần, chỉ khi không có tiến trình Claude Code nào của app đang chạy. Lỗi thì ghi trong thẻ Claude Code. Antigravity CLI tự cập nhật, app không can thiệp.
70. Khi AI đang chạy, ô nhập có viền màu nhấn và các ngôi sao nhỏ chạy quanh viền, ở cả bảng chính và thẻ AI của đơn. Lúc gửi tin và lúc kéo mức suy nghĩ lên cao nhất có chùm sao nhỏ bung ra. Máy đặt giảm chuyển động thì chỉ còn viền.
71. Chân thẻ AI của đơn ghi bộ máy, model kèm phiên bản, chế độ, và có vòng hạn mức. Phiên đơn vẫn chỉ chạy bằng Claude Code.

## 5. Ngoài phạm vi

- Cho model của AHW sửa tệp hoặc chạy lệnh.
- Bảng trợ lý riêng cho cửa sổ đơn ngoài thẻ AI.
- Khóa liên máy để nhiều máy cùng tự nhận đơn.
- Xem lịch sử chat tạo từ Claude Code trong Antigravity.

## 6. Điều tôi tự đặt, PO đã duyệt

Các điểm này PO duyệt ngày 23/12/2026: nút nằm giữa nút Tệp và chuông (1); công tắc đổi tên (4); các con số 320, 420, 640px (7, 9); phiên chờ không tính vào 5 phiên (51); phiên đọc lại tin không tag ở lần chạy sau (39); công tắc tắt thì mọi lần gửi chờ duyệt (55); xử lý bù sau khi mở lại app (56); mục 5.

## 7. Nghiệm thu

**Đợt 1**
- Không còn bong bóng ở mọi trang. Nút ẩn/hiện bảng; mở lại app thì đúng trạng thái và độ rộng cũ.
- Mở cùng lúc bảng Tệp và bảng trợ lý, không cái nào che cái nào.
- Một thẻ 4 câu hỏi trả lời được bằng chuột và bằng bàn phím.
- Một câu hỏi có hình chung và hình ở từng lựa chọn: thấy hình, phóng to và đóng được bằng chuột và bàn phím; hình hỏng vẫn trả lời được.
- Bảng ẩn, trợ lý xin phép: nút có `!`, chuông có dòng, bấm vào mở đúng cuộc chat.
- Mọi việc trợ lý cũ làm được vẫn chạy.
- Chụp app thật ở hai theme và ở 375px, so với ảnh mẫu của PO.

**Đợt 2**
- Claude Code sửa một tệp trong thư mục đã chọn, hiện diff; sửa ngoài thư mục thì xin phép, trừ ở Auto. Ở Auto, xóa ngoài thư mục tạm, gửi Teams và đọc `.ssh` thì vẫn xin.
- Claude Code thêm một khối vào workflow: hiện bản nháp, Gộp xong mới đổi.
- Xóa workflow ở chế độ Auto vẫn hỏi.
- Đổi bộ máy giữa chừng có hộp nhắc. Máy không có Claude Code vẫn dùng được Model AHW.

**Đợt 3**, trên đơn thử
- `/lamdon` từ người trong danh sách mở phiên, không gọi Điều phối. Người ngoài danh sách chỉ tạo dòng ở chuông.
- Độ khó 1: đi từ nhận đơn tới nộp mà PO không bấm gì. Độ khó 2: dừng ở nộp. Độ khó 4 và trống: dừng trước lần gửi đầu tiên.
- Người check tag AI kèm yêu cầu sửa: phiên tự sửa và gửi lại.
- Công tắc tắt: không gửi gì nếu PO chưa bấm. Mở lại app không gửi trùng.

**Nóng, nguội và giữ ấm**
- Chat vừa chạy xong có lửa và số phút giảm dần. Quá hạn thì đổi sang băng.
- Bật giữ ấm: sau 50 phút có một lần gửi, báo đọc được đệm, cuộc chat không thêm dòng nào.
- Đơn đã gửi check tự giữ ấm. Có phản hồi thì dừng.

**Chọn model, hạn mức và hiệu ứng**
- Tên và phiên bản trong ô chọn khớp danh sách của Claude Code và của `agy models` trên máy.
- Một lượt chạy được bằng model Claude Code, một lượt bằng model Antigravity.
- Phần trăm ở vòng hạn mức khớp số liệu của Claude Code.
- App thật so với mẫu: hai theme, 375px, và khi máy đặt giảm chuyển động.

## 8. Quyết định của PO (23/12/2026)

| Câu | PO chốt |
|---|---|
| Q1 Bộ máy | Có cả Claude Code và model AHW, chọn trong bảng |
| Q2 Vị trí | Trợ lý ngoài cùng bên phải, bảng Tệp bên trái nó |
| Q3 Lúc mở app | Nhớ lần trước |
| Q4 Hình thức | Bố cục Claude, màu AHW |
| Q5, Q9 Thư mục | Tự lấy thư mục cần cho việc, thêm tay được |
| Q6, Q10 Quyền | Đủ lựa chọn như mẫu, lần đầu là Auto |
| Q7 Đổi bộ máy | Chuyển tiếp nội dung cũ, có hộp nhắc |
| Q8 Chức năng | Đính kèm và @tệp, lệnh / và skill, diff, chi phí và hạn mức |
| Q11 Sửa workflow | Giữ bản nháp, việc không hoàn tác luôn hỏi |
| Q12 Người dùng | Máy nào có Claude Code thì dùng |
| Q13 Model AHW | Phần nào dùng được thì có |
| Q14 Cửa sổ đơn | Mỗi đơn một phiên ở thẻ AI; bảng chính điều phối |
| Q15 Khi ẩn | Dấu trên nút và chuông |
| Q16, Q20 Giao hàng | Ba đợt, chung một spec |
| Q17 Phần cũ | Chỉ bỏ phần chạy workflow trong thẻ AI |
| Q18 Điều phối | Chat Điều phối ghim, vẫn có chat khác |
| Q19 Gửi Teams | Phiên đơn tự gửi, tự nhận phản hồi, phân quyền theo độ khó |
| Q21 Độ khó | Mức 1 tự hết; 2-3 duyệt lúc nộp; 4-5 duyệt mọi lần gửi |
| Q22 Kích hoạt | Chỉ tin tag tài khoản AI |
| Q23 Nhận đơn | Người trong danh sách; lệnh nhanh; Người triển khai = tài khoản AI |
| Q24 Giới hạn | 5 phiên, 3 vòng sửa |
| Q25 Người lạ | Báo PO qua chuông |
| Q26 Lệnh nhanh | 4 lệnh có sẵn, tự thêm trong Cài đặt |
| Q27 Công tắc | Tắt sẵn, bật ở một máy |
| Q28 Câu hỏi đơn | Mức 1 tự quyết, còn lại hỏi PO; chỉnh được theo từng mức |
| Q29 Duyệt | Duyệt spec, mẫu và mục 6 |
| Q30 Nơi làm | Máy khác trong mạng LAN |
| Q31 Ai viết code | Claude viết hết, chỉ cho G19 |
| Q32 Phần sửa dở | Test đạt thì gộp trước, G19 làm trên đó |
| Q33 Quyền gộp | Tự gộp `main` và cài bản mới sau mỗi đợt |
| Q34 Gửi thử | Gửi thật ở đơn thử, ghi rõ là đơn test |
| Q35 Khi vướng | Tự chọn cách gần nhất, ghi vào `quyet-dinh.md` |
| Q36 Giữ ấm chat nào | Đơn chờ check tự giữ; chat khác bật tay |
| Q37 Giữ bao lâu | 8 giờ, chỉnh được |
| Q38 Giới hạn | 5 chat cùng lúc, không ngừng theo % hạn mức |
| Q39 Biểu tượng | Lửa hoặc băng, kèm số phút còn lại |
