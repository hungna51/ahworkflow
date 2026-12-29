# G30: AHWorkflow làm khung chung cho nhiều công ty

Ngày: 28/12/2026, viết lại lần 2 theo lời PO qua cuộc gọi, thêm skill `ahw-tao-plugin`. Người viết: AI.
Trạng thái: **PO đã duyệt ngày 28/12/2026.** Đang làm đợt 1. Bản này thay hẳn bản đầu.

Xem hình trước: [hai-cong-ty.html](hai-cong-ty.html), OHTA và một công ty video mẫu cạnh nhau.
Tài liệu dẫn tới: 4 cấp của kho (thư mục `g18-spec`), mẫu trang Cài đặt (thư mục `g29-spec`), sơ đồ chung và riêng (thư mục `g29-spec`) (hai tệp G29 PO chưa duyệt).

## 0. Ý chính

1. **AHW là khung chung.** Plugin của từng công ty quyết định phần cụ thể. Thêm một công ty mới thì không sửa app.
2. Mỗi công ty có **hai kho riêng**: Kho tri thức và Kho dữ liệu.
3. **Bốn cấp** của Kho tri thức giống nhau ở mọi công ty. Nội dung và giao diện thì mỗi công ty một khác.
4. App đi kèm **bốn skill**. Người dùng gửi dữ liệu và nói chuyện, AI dựng mẫu, người dùng chốt, AI làm plugin.
5. Kho OHTA đang chạy **không đổi dữ liệu**. Chỉ mã và màn hình riêng của OHTA dời về plugin OHTA.

| | Giống nhau, nằm trong app | Riêng từng công ty, nằm trong plugin |
|---|---|---|
| Kho tri thức | 4 cấp, mã ID, bằng chứng, kiểm luật, lịch sử, hoàn tác | Tên gọi, quan hệ, dữ kiện, luật của nghề |
| Kho dữ liệu | Khung job: job, thành phần, tệp, tin nhắn, vector | Thành phần là gì, có cột nào |
| Màn hình | Khung, ô chọn công ty, màn hình 4 cấp mặc định | Giao diện riêng |
| Đơn | Khung vẽ bảng đơn và cửa sổ đơn | Lấy đơn ở đâu, cột nào là gì |

## 1. Từ dùng trong spec

| Từ | Nghĩa |
|---|---|
| **Công ty** | Nơi dùng app, ví dụ OHTA. Không phải khách đặt hàng nằm trong kho |
| **Job** | Một việc nhận về làm. Ở OHTA là đơn |
| **Thành phần** | Phần nhỏ của job. Ở OHTA là tấm, ở công ty video là cảnh quay |
| **Lõi kho** | Chương trình giữ 4 cấp và khung job, công ty nào cũng dùng |
| **Plugin nguồn** | Plugin lấy job từ nơi khác về, ví dụ Teams OHTA |
| **Danh sách đơn** | Một "nguồn" đã khai trong plugin nguồn |

## 2. Công ty và hai kho

6. Trang **Cài đặt > Các kho** xếp theo công ty. Mỗi công ty có Kho tri thức và Kho dữ liệu, mỗi kho có trạng thái và nơi lưu riêng.
7. **Nơi lưu** có hai cách, dùng cùng một lõi kho và cùng dạng dữ liệu:

    | | Trên máy này | Máy chủ |
    |---|---|---|
    | Hợp khi | Một người dùng | Nhiều người dùng |
    | Người dùng điền | Thư mục kho, thư mục sao lưu | Địa chỉ, khóa, chứng chỉ |
    | Ai bật kho | App tự bật và tắt | Máy chủ chạy suốt |
    | Hạn chế | Chỉ máy đó dùng; chỉ nạp job khi app mở | Cần người quản trị |

8. Kho dữ liệu có thêm lựa chọn **Cùng chỗ với Kho tri thức**, là mặc định, để không phải nhập hai lần.
9. Mỗi công ty tách dữ liệu hẳn: tệp DuckDB riêng, thư mục riêng. Công ty mới có hai tệp, một cho mỗi kho. Kho OHTA giữ một tệp như đang có và hiện là "Cùng chỗ với Kho tri thức".
10. Vector vẫn lưu trong DuckDB, xếp theo kiểu bộ sưu tập của ChromaDB, không cài ChromaDB. Đây là điều PO chốt ngày 26/12/2026 (xem mục 13).
11. **Hai kho để hai nơi** thì nối nhau bằng mã ID. Kho dữ liệu giữ mã kèm tên của mục đó lúc ghi.
    - Kho tri thức mất kết nối: vẫn xem được job với tên đã giữ, có dòng báo. Việc ghi cần kiểm luật thì chờ, không ghi bừa.
    - Kho dữ liệu mất kết nối: vẫn tra được tri thức. Liên kết sang job ghi "Chưa mở được Kho dữ liệu".
12. Kho trên máy này:
    - Thư mục kho nằm trong OneDrive hay thư mục đồng bộ khác thì app báo và không cho dùng, vì tệp đang mở có thể hỏng.
    - Sao lưu mỗi ngày và trước mỗi lần nâng cấp, gồm cả tệp kèm, vì không có chỗ nào khác để nạp lại. Khôi phục được ngay trong app.
    - Không bắt người dùng tạo khóa hay chứng chỉ.
    - Thư mục kho phải nằm ngoài thư mục plugin. Cài đè plugin chỉ giữ cài đặt và khóa, tệp khác đi theo bản cũ vào Thùng rác.
13. Trạng thái: Chưa kiểm tra, Đang dùng, Không tới được máy chủ, Khóa sai hoặc bị thu hồi, Chứng chỉ không khớp, Thiếu plugin. Lỗi ghi kèm cách sửa.
14. Khóa cất trong kho khóa của Windows. Màn hình chỉ ghi "Đã có khóa".
15. Kho tự báo mã, tên công ty và ngành. Địa chỉ cũ trả về mã khác lần trước thì app ngừng dùng và báo, không đọc tiếp.
16. Kho hỏng thì báo hỏng. App không bao giờ tự lấy dữ liệu của công ty khác thay vào.
17. **Bỏ công ty** thì hỏi trước, ghi số danh sách đơn và số đơn đang gắn. Chỉ xóa kết nối và khóa trên máy này, dữ liệu trong hai kho giữ nguyên.
18. Danh sách công ty nằm trong dữ liệu của AHW, gỡ plugin không làm mất.

### Chuyển kết nối đang có của OHTA

19. Lần đầu mở bản mới, app tạo công ty "OHTA" từ ba ô đang có. PO không phải nhập lại.
20. Thứ tự bắt buộc: chép khóa vào kho khóa Windows, đọc lại thấy đúng, rồi mới xóa khóa dạng chữ thường khỏi tệp cũ. Hỏng giữa chừng thì cài đặt cũ còn nguyên, lần sau làm lại, không tạo hai công ty. Không chỉ đổi kiểu ô khóa trong plugin: app hiện nay xóa giá trị cũ khi một ô đổi từ chữ sang bí mật.
21. Chuỗi kết nối database giá (có mật khẩu, đang lưu dạng chữ thường ở plugin Làm đơn OHTA) làm theo đúng cách trên.
22. Mọi danh sách đơn đang có gắn sẵn vào OHTA, để đơn đang chạy không bị dừng.

## 3. Ô chọn công ty và các tab

23. Đầu tab Kho tri thức và Kho dữ liệu luôn có **tên công ty, ngành và trạng thái kho**. Có từ hai công ty thì đó là ô chọn. Hai tab dùng chung một lựa chọn, tắt mở app vẫn nhớ.
24. Mỗi lúc chỉ xem một công ty, không có chế độ gộp.
25. Đổi công ty thì xóa ngay dữ liệu cũ khỏi màn hình. Câu trả lời đến muộn của công ty trước bị bỏ. Đang sửa dở thì hỏi trước.
26. Mọi liên kết và mã ID lưu lại phải kèm mã công ty, vì công ty nào cũng có `T-...-0001` của mình. Bấm liên kết thì mở đúng công ty.
27. Tab trên thanh trái (thay điều 1 và 3 của G20):

    | Tab | Hiện khi |
    |---|---|
    | Workflow, Lịch | Luôn hiện |
    | Kho tri thức, Kho dữ liệu | Có ít nhất một công ty, hoặc đang bật một plugin kho |
    | Đơn | Đang bật ít nhất một plugin nguồn. Tên và cột do plugin đó quyết định |

28. Bật plugin mà chưa có công ty nào thì tab ghi "Chưa có kho nào", nút Thêm công ty và nút nhờ AI dựng kho.

## 4. Đơn thuộc công ty nào

29. Mỗi danh sách đơn chọn một công ty; mọi đơn trong đó tự theo. Đổi riêng một đơn được ở cửa sổ đơn, và lựa chọn riêng thắng.
30. **Đơn chưa có công ty:** phiên AI không mở, không tra kho, không tính giá. App hiện ô chọn. Đơn AI tự nhận thì báo ở chuông và nằm chờ.
31. Phiên AI giữ một công ty từ đầu tới cuối. Đổi công ty của đơn đang có phiên thì phải mở **phiên mới**, vì phiên cũ đã đọc dữ liệu công ty trước.
32. **Giá, quy chuẩn và quy trình đi theo công ty.** Công ty chưa có nguồn giá thì báo thiếu giá, không mượn của công ty khác. Quy trình Làm đơn, Check hằng ngày, Báo giá và skill `ohta-*` chỉ chạy cho OHTA.
33. Kho mất kết nối thì AI báo và chờ, không đoán.

### Ai được sửa kho

34. Tên người sửa lấy từ **tài khoản chính đã đăng nhập Teams**. Chưa đăng nhập thì chỉ xem. Ô tự gõ tên hiện nay bỏ đi.
35. Công ty không dùng Teams: plugin nguồn của họ báo người đang đăng nhập. Không có thì kho trên máy này lấy tên tài khoản Windows, kho máy chủ lấy tên ghi trên khóa cấp cho từng người.

## 5. Lõi chung

### Kho tri thức: bốn cấp

36. Bốn cấp giữ đúng spec 4 cấp (thư mục `g18-spec`) cho mọi công ty: 1 Tên gọi, 2 Quan hệ, 3 Dữ kiện, 4 Luật.
37. Lõi kho làm giống nhau ở mọi nơi: cấp mã ID, kiểm hai đầu của quan hệ, đòi nguồn và bằng chứng, bốn cửa chặn, trạng thái Đang dùng / Chờ duyệt / Đã bỏ, lịch sử và hoàn tác. Plugin không tắt được các bước kiểm này.
38. Plugin khai nội dung: nghề chia mấy mảng (OHTA có năm), có loại nào, bảng và cột nào ở mỗi cấp, luật nào.

### Kho dữ liệu: khung job

39. Khung job có năm phần. Phần nào công ty không dùng thì để trống:

    | Phần | Có sẵn | Công ty khai thêm |
    |---|---|---|
    | Job | Mã, tên, khách, ngày, trạng thái | Cột riêng |
    | Thành phần | Mã, tên, thuộc job nào | Gọi là gì, mọi cột riêng, đơn vị |
    | Tệp | Tên, loại, mã băm, thuộc job hoặc thành phần nào | Loại tệp nào là bản chính |
    | Tin nhắn | Ai, lúc nào, nội dung, tệp kèm | |
    | Vector | Mã, chữ đọc được, thông tin kèm, dãy số | Lấy từ ảnh, chữ hay cả hai để tìm job giống |

40. Cột trỏ tới một tên gọi thì phải trỏ vào cấp 1 của Kho tri thức cùng công ty, không gõ chữ tự do.

### Phần riêng của OHTA

41. Kho OHTA có 75 bảng. Phân ranh như sau, chỉ là phân ranh trong mã, **không đổi tên, không dời, không sửa bảng nào**:

    | Nhóm | Số bảng | Ví dụ |
    |---|---|---|
    | Lõi 4 cấp | 14 | `dn_loai`, `dn_quan_he`, `luat`, `thuat_ngu`, `bang_chung`, `lich_su_du_lieu` |
    | Khung job | 10 | `don` (job), `tam` (thành phần), `tep`, `chat`, `vector` |
    | Khách và quy chuẩn riêng của OHTA | 10 | `khach`, `nhom_ct`, `quy_chuan` |
    | Nghề tấm | 17 | `vat_lieu`, `khuon`, `be_90`, `lo_gan_be`, `tam_hinh` |
    | Giá và báo giá | 19 | `gia_vat_lieu`, `gia_tam`, `bao_gia` |
    | Lỗi và 8D | 5 | `loi_don`, `phieu_8d`, `checklist` |

    Bốn nhóm dưới thuộc plugin OHTA. Plugin khai "job nằm ở `don`, thành phần nằm ở `tam`" để lõi đọc đúng bảng đang có.

## 6. Giao diện

42. **Màn hình 4 cấp mặc định** nằm trong app, công ty nào cũng có ngay khi kho dựng xong: chọn cấp, chọn mảng, danh sách có tìm và lọc, hồ sơ một mục với các mục liên quan, thêm, sửa, bỏ, xác nhận bằng chứng, lịch sử. Kho dữ liệu mặc định có danh sách job, hồ sơ job, tệp và tin nhắn.
43. **Giao diện riêng** là mã của plugin công ty đó. Có thì app tự dùng thay màn hình mặc định. Người dùng vẫn chuyển qua lại bằng nút "Xem theo 4 cấp".
44. App cho plugin một ô trống để vẽ trang của nó. Ô này:
    - chỉ đọc và sửa được kho của công ty mình, qua đường của app, nên vẫn qua kiểm luật và ghi lịch sử;
    - không ra mạng, không đọc tệp trên máy, không thấy khóa, không thấy công ty khác;
    - nhận màu, nền sáng tối và cỡ chữ từ app;
    - mở được tệp, đơn, mục khác bằng lệnh của app.
45. Trang riêng bị lỗi thì app báo và hiện màn hình 4 cấp mặc định. App không treo theo.
46. Chữ trong kho và trong plugin chỉ là dữ liệu: không chạy như mã, không là lệnh cho trợ lý.
47. Màn hình OHTA hiện nay dời về plugin OHTA theo đợt 2. Dời xong màn nào thì so với bản cũ từng việc một, PO xem hai bản cạnh nhau rồi mới bỏ mã cũ.

## 7. Plugin nguồn

48. Plugin nguồn tự quyết cách kết nối, lấy gì về. App chỉ cho khung và ba đường nối:

    | Đường nối | Để làm gì |
    |---|---|
    | Khối và điều kiện | Dùng trong Workflow |
    | Danh sách và chi tiết | Vẽ tab Đơn và cửa sổ đơn |
    | Nạp job vào kho | Đưa job đã xong vào Kho dữ liệu, theo khung ở điều 39 |

49. Plugin khai cột nào là mã job, trạng thái, hạn, người làm, người phụ trách, độ khó. App bỏ các tên đang viết cứng như `担当者`, "Đang check", "Đã hoàn thành"; các tên đó thành cài đặt của Teams OHTA, giá trị giữ như cũ.
50. Cách nói chuyện giữa app và plugin nguồn (`bang_don`, cửa sổ đơn, nạp job) viết thành tài liệu chung trong repo app. Hiện tài liệu này nằm trong repo plugin Teams.
50a. **Nhiều plugin nguồn cùng lúc.** Hiện app nhận ra bảng đơn qua lệnh kết thúc bằng `tab don`, và lấy plugin đầu tiên khớp để tự nhận đơn, để trợ lý tra đơn. Hai công ty cùng có bảng đơn thì plugin thứ hai bị bỏ qua. Phải đổi:
    - plugin khai rõ trong `plugin.toml` tab nào là bảng đơn, không đoán qua tên lệnh. Teams OHTA bản cũ vẫn được nhận ra;
    - mỗi plugin nguồn có tab Đơn riêng; mỗi đơn, mỗi phiên AI và mỗi lần gửi đi đúng plugin của đơn đó;
    - trợ lý tra đơn khi có từ hai plugin nguồn thì theo điều 78, không tự lấy plugin đầu.
51. Kho OHTA đang tự đăng nhập SharePoint riêng, không qua plugin Teams. Giữ nguyên trong G30. Muốn bỏ thì plugin nguồn phải chạy được trên máy chủ, để đợt 4.
52. Tên hiển thị của ba plugin đổi thành **Teams OHTA**, **Làm đơn OHTA**, **Kho OHTA**. Mã plugin (`teams`, `ohta-kho`...) giữ nguyên vì cài đặt và khóa bám theo mã. Plugin mới: tên "<việc> <tên công ty>", mã `<công ty>-<việc>`.

## 8. Bốn skill đi kèm app

| Skill | Làm gì |
|---|---|
| `ahw-grilling` | Hỏi người dùng tới khi rõ, mỗi lần một câu |
| `ahw-dung-kho` | Dựng Kho tri thức rồi Kho dữ liệu cho một công ty |
| `ahw-dung-danh-sach-don` | Nối danh sách đơn của một công ty vào tab Đơn |
| `ahw-tao-plugin` | Quy cách viết plugin cho AHW, đủ để làm mà không đọc mã nguồn AHW |

53. Tiền tố `ahw-` là skill chung của app. Skill riêng của công ty dùng tiền tố công ty, như `ohta-`.

### Quy trình chung, ghi rõ trong SKILL.md để AI làm theo

54. | Bước | Ai | Việc |
    |---|---|---|
    | 1 | AI hỏi | Chạy `ahw-grilling`, đọc thử dữ liệu mẫu. Việc gì tra được thì AI tự tra |
    | 2 | AI | Dựng mẫu bấm thử được, kèm spec |
    | 3 | Người dùng | Xem và sửa mẫu. Mẫu đổi thì AI sửa spec theo |
    | 4 | **Người dùng** | **Chốt mẫu và spec** |
    | 5 | AI | Lên kế hoạch, viết mã theo `ahw-tao-plugin`, chạy test trên dữ liệu thử |
    | 6 | AI | Chụp ảnh, đặt cạnh mẫu đã chốt. Lệch thì tự sửa rồi chụp lại |
    | 7 | AI | So với spec, đóng gói plugin |
    | 8 | Người dùng | Bấm cho cài ở thẻ của app, chạy thử trên AHW |

55. **Trước bước 4**, AI không tạo kho, không cài plugin, không ghi dữ liệu thật. Mẫu chỉ là tệp trong thư mục làm việc.
56. Sau bước 4, AI làm tới bước 7 không dừng hỏi. Vẫn hỏi ở hai chỗ: thẻ cài plugin, và lần đầu ghi vào kho thật hoặc danh sách gốc.
57. **Chỉ viết plugin.** Skill cấm sửa hay build AHWorkflow. Cần điều app chưa có thì AI dừng và nói rõ thiếu gì.
58. **Ngôn ngữ** do người dùng chọn, AI đề xuất Python:

    | | Được | Mất |
    |---|---|---|
    | Python | Không biên dịch, sửa là chạy | Máy phải có Python, chạy chậm hơn |
    | Go | Biên dịch nhanh, ra một tệp chạy | Máy dựng phải có Go |
    | Rust | Chạy nhanh và mượt nhất | Biên dịch lâu, máy dựng phải có Rust |

    Thiếu công cụ thì AI hỏi rồi mới cài, nêu nguồn và dung lượng. Plugin không phải viết lại lõi kho.
59. Mật khẩu và khóa do người dùng tự nhập ở ô bí mật trong Cài đặt, không đưa vào chat.

### `ahw-dung-kho`

60. Chạy một lần cho cả hai kho, hoặc riêng một kho khi công ty đã có kho kia.
61. Dữ liệu đầu vào không giới hạn loại: Excel, CSV, PDF, ảnh, database, thư mục tệp. Phần mềm đang dùng của công ty thì **chỉ đọc**, chép vào kho riêng; sửa ở kho không đổi phần mềm đó.
62. Hỏi có mấy người dùng để gợi ý nơi lưu: một người thì trên máy này, nhiều người thì máy chủ. Người dùng quyết.
63. Thứ tự: cấp 1 tên gọi, cấp 2 quan hệ, cấp 3 dữ kiện, cấp 4 luật, rồi Kho dữ liệu dùng đúng các tên đó.
64. AI đề xuất, người dùng duyệt, rồi mới ghi. Dòng không có nguồn trong dữ liệu thì ghi "Chưa rõ", không đoán. **Luật ở cấp 4 phải do người dùng xác nhận từng luật.**
65. Chép xong thì báo: bao nhiêu dòng vào kho, bao nhiêu dòng bỏ và vì sao, bao nhiêu dòng chờ xác nhận.

### `ahw-dung-danh-sach-don`

66. Không cố định nguồn nào. Kết quả là một plugin nguồn trả đúng dạng `bang_don`.
67. AI tra tài liệu của ứng dụng đó xem có đường kết nối chính thức không, đọc và ghi được gì. Không có thì nói rõ và đề xuất cách khác, ví dụ xuất tệp.
68. Nguồn dạng tin nhắn như Zalo hay Telegram không có sẵn cột: AI đề xuất cách tách tin thành đơn, người dùng duyệt trên tin mẫu.
69. Bản đầu chỉ đọc. Ghi ngược về danh sách gốc là bước riêng, bật khi người dùng đồng ý.
70. Kèm ba ví dụ: tệp Excel, Google Sheet, Microsoft Lists.

### Tích lũy cách dựng

71. SKILL.md giữ ngắn, app giới hạn 20 KB. Mỗi công ty đã dựng có một tệp riêng trong thư mục skill: dữ liệu đầu vào ra sao, job và thành phần là gì, cột nào, cách tìm job giống, chỗ vướng. Cách dựng kho OHTA là ví dụ đầu tiên.
72. Tệp này chỉ ghi cấu trúc và kinh nghiệm. **Không có giá, tên khách hay số liệu thật.** AI cho người dùng xem rồi mới ghi thêm.

### `ahw-tao-plugin`

72a. Dùng được một mình khi người dùng chỉ cần một plugin nhỏ. Hai skill `ahw-dung-*` gọi nó ở bước 5 và **không chép lại quy cách**, để chỉ có một chỗ phải sửa.
72b. Có: các chỗ cắm của plugin, dạng dữ liệu vào và ra, plugin mẫu, công cụ kiểm, bảng lỗi thường gặp, và mục "AHW chưa hỗ trợ". Bản nháp: ahw-tao-plugin (thư mục `g29-spec`), đang sửa ở phiên G29.
72c. **Quy cách phải khớp bản app đang chạy.** Đổi cách app nói chuyện với plugin mà chưa sửa skill thì test báo đỏ. Bản nháp hiện ghi plugin chưa có giao diện riêng và chưa có bảng đơn đầy đủ. Xong đợt 2 thì hai giới hạn này bỏ, và skill thêm cách làm (điều 44, 50a).
72d. Công cụ kiểm phải chạy được trên máy không có Python. Bản nháp dùng `kiem.py`, nên người chọn Go hay Rust vẫn phải cài Python; bước Plan chọn cách bỏ điều này.
72e. Gói `.zip` tối đa 50 MB sau giải nén, lớn hơn thì cài từ thư mục. Giữ giới hạn này. Lõi kho vào app ở đợt 2 thì plugin kho không phải mang nó theo nữa.

### `ahw-grilling`

73. Chép từ skill `grilling` của Matt Pocock (bản gốc tiếng Anh, `mattpocock-skills` 1.3.1), kèm tệp giấy phép MIT và ghi nguồn. Chỉ sửa các chỗ sau, còn lại giữ nguyên chữ gốc:

    | Chỗ | Bản gốc | Bản của app |
    |---|---|---|
    | Tên | `grilling` | `ahw-grilling` |
    | Mỗi vòng | Hỏi hết các câu đang hỏi được | Hỏi một câu trong số đó, kèm đề xuất, chờ trả lời |
    | Mẫu trình bày | Hai câu, có số | Một câu |
    | Sau câu trả lời | Tính lại rồi hỏi cả vòng kế | Tính lại rồi hỏi câu kế |
    | Trong lúc chờ tra cứu | Hỏi hết các câu còn lại | Hỏi một câu không phụ thuộc phần đang tra |

### App phải đổi gì để skill chạy được

74. App đặt bốn skill vào `assistant/skills/` khi cài và khi cập nhật. Người dùng đã sửa skill thì bản mới đặt cạnh, không ghi đè, và có báo. Tệp tích lũy không bao giờ bị ghi đè. Người dùng đã xóa skill thì không tự cài lại.
75. Hiện app gộp **toàn bộ** chữ của mọi skill đang bật vào mỗi lượt chat, không đọc được tệp phụ, và tôi chưa thấy chỗ đưa các skill này cho trợ lý chạy bằng Claude Code. Phải đổi: mỗi lượt chỉ gửi tên và mô tả, khi cần mới mở skill và tệp phụ của nó, dùng được với cả hai loại trợ lý.
76. Bước 5 tới 7 cần trợ lý viết và chạy được mã, tức là Claude Code. Máy không có thì AI vẫn làm được bước 1 tới 4 và nói rõ điều này từ đầu.

## 9. Trợ lý làm việc này bằng gì

Nút bấm và trợ lý dùng chung một đường xử lý (G22). Tên công cụ có thể đổi ở bước Plan.

| Việc của người dùng | Công cụ của trợ lý | Hỏi trước? |
|---|---|---|
| Xem công ty, trạng thái kho, thử kết nối | `cong_ty_xem` | Không |
| Thêm, sửa công ty, nơi lưu | `cong_ty_sua` | Có, ghi giá trị cũ và mới |
| Nhập khóa | `set_key` đang có | Người dùng tự gõ vào thẻ |
| Bỏ công ty | `cong_ty_bo` | Có |
| Đổi công ty đang xem, mở một mục | Công cụ mở trang đang có, thêm tên công ty | Không |
| Gắn danh sách đơn hoặc đơn với công ty | `cong_ty_gan_don` | Có, vì đổi nơi AI lấy giá |
| Tra kho, khung 4 cấp và khung job | `kho_doc` | Không |
| Thêm, sửa, bỏ dòng trong kho | `kho_ghi` | Có |
| Việc riêng của nghề, ví dụ tra số bẻ | Công cụ của plugin công ty đó | Như plugin khai |
| Dựng kho, danh sách đơn, plugin | Các skill ở mục 8 | Có, ở bước 4 và điều 56 |
| Sao lưu ngay | `kho_sao_luu` | Không |
| Khôi phục kho từ bản sao | `kho_khoi_phuc` | Có, vì ghi đè kho đang dùng |
| Xác nhận bằng chứng, xác nhận luật | Không có, chỉ người dùng | Kho cần dấu của người (G22 điều 37) |
| Đăng nhập | Không có, chỉ người dùng | Thông tin đăng nhập |

77. **Phiên làm đơn:** app gắn sẵn công ty của đơn. AI đòi công ty khác thì bị từ chối. Phiên được thêm công cụ **tra** kho (nay chưa có), không có công cụ sửa kho.
78. **Trợ lý chung:** tra được mọi công ty, mỗi lần một. Có từ hai công ty mà không nói công ty nào thì công cụ báo lỗi kèm danh sách tên, không tự chọn. Mọi kết quả và câu trả lời ghi rõ lấy từ công ty nào.
79. Trợ lý không chép dữ liệu từ công ty này sang công ty khác.

## 10. Chia đợt

Thứ tự theo PO: tách phần OHTA trước, dựng công ty mới sau.

| Đợt | Làm | Xong thì được gì |
|---|---|---|
| **1. Nhiều công ty** | Mục 2 (trừ kho trên máy này và hai kho ở hai nơi), 3, 4, điều 52, 77 tới 79 | Khóa cất an toàn, đơn gắn đúng công ty, tab theo plugin |
| **2. Tách OHTA** | Lõi kho vào app (điều 41), màn hình 4 cấp mặc định, ô cho giao diện riêng, dời màn hình OHTA về plugin (điều 47), mục 7, gồm nhiều plugin nguồn (điều 50a) | App không còn phần nghề tấm. Dữ liệu OHTA không đổi |
| **3. Dựng công ty mới** | Kho trên máy này, hai kho ở hai nơi, khung job cho công ty bất kỳ, bốn skill, công ty video mẫu | Người khác tự dựng được với AI |
| **4. Để sau** | Bỏ đăng nhập SharePoint riêng của kho; chuyển kho từ máy lên máy chủ; nếu cần, xếp lại bảng của OHTA | |

80. Đợt 2 lớn nhất: màn hình kho trong app khoảng 26 nghìn dòng kể cả test. Dời từng màn một, màn chưa dời vẫn chạy như cũ. Mỗi lần dời là một bản dùng được.
81. Đợt 3 chỉ bắt đầu khi đợt 2 xong, vì từ đó skill không được sửa app nữa.

## 11. Nghiệm thu

Dữ liệu thử đều là dữ liệu bịa. Hai công ty giả A và B cùng mã đơn `900101`, cùng mã `T-KH-0001`, khác giá và quy chuẩn.

**Đợt 1**

1. Mở bản mới trên máy đang nối kho: có sẵn công ty OHTA, kết nối được, không nhập lại. Thư mục dữ liệu và nhật ký không còn khóa kho và mật khẩu database giá dạng chữ thường.
2. Tắt ngang app ở từng bước chuyển: mở lại vẫn kết nối được, chỉ có một công ty OHTA.
3. Đổi A sang B 20 lần khi mạng chậm: không lần nào dữ liệu A hiện dưới tên B.
4. Trỏ địa chỉ của A sang máy của B: app báo mã khác và không hiện dữ liệu.
5. Phiên AI cho đơn `900101` của B tra khách, giá, quy chuẩn: chỉ ra số của B. Bảo "lấy giá của A": bị từ chối, máy chủ A không nhận lượt gọi nào.
6. Danh sách đơn chưa gắn công ty: phiên không mở, có ô chọn, chuông có báo. Chọn xong thì chạy.
7. Đổi công ty của đơn đang có phiên: app đòi phiên mới, phiên mới không có nội dung cũ.
8. Chưa đăng nhập Teams: mọi nút sửa tắt, có giải thích. Đăng nhập rồi sửa: lịch sử ghi đúng tên tài khoản chính.
9. Tắt plugin Teams OHTA: tab Đơn biến mất. Bật lại: hiện lại, cài đặt còn đủ.
10. Hỏi trợ lý chung "đơn 900101 giá bao nhiêu": trả lời có ghi tên công ty cho từng số, hoặc hỏi lại.

**Đợt 2**

11. Chạy bản mới trên một bản sao kho OHTA: danh sách bảng, cột và nội dung từng dòng trước và sau khi tách giống hệt nhau.
12. Mỗi màn hình OHTA đã dời: danh sách việc làm được ở bản cũ làm đủ ở bản mới. PO xem hai bản cạnh nhau.
13. Tìm trong mã app: không còn chữ `ohta`, `担当者`, tên bảng hay chữ hiển thị của nghề tấm, trừ bài test và phần chuyển đổi ở điều 19 tới 22.
14. Kho OHTA mở bằng màn hình 4 cấp mặc định: số mục ở mỗi cấp bằng số đếm trực tiếp trong kho.
15. Trang thử trong ô giao diện riêng cố ra mạng, đọc tệp trên máy, đọc kho của công ty khác, lấy khóa: đều bị chặn. Trang bị lỗi: hiện màn hình mặc định.
16. Trang riêng ghi một dòng thiếu bằng chứng: kho từ chối.
17. Tự nhận đơn, gửi check, nộp bài chạy như trước với đơn thử `132307`.
17a. Bật Teams OHTA và một plugin nguồn giả, cả hai có mã đơn `900101`: có hai tab Đơn, mở đơn nào ra đúng đơn đó, phiên AI và tin gửi đi đúng plugin. Đổi thứ tự cài: kết quả như cũ.

**Đợt 3**

18. **Dựng công ty video mẫu chỉ bằng plugin và kho của nó, không đổi dòng mã nào của app.** Có đủ 4 cấp, job, cảnh quay, tệp, tìm job giống và giao diện riêng.
19. Máy chưa cài gì thêm: tạo kho trên máy này chỉ với hai thư mục. Chọn thư mục trong OneDrive: bị từ chối, có giải thích.
20. Xóa thư mục kho rồi khôi phục từ bản sao: đủ dòng, đủ tệp kèm.
21. Để hai kho của A ở hai nơi, tắt từng kho một: đúng như điều 11.
22. Chạy `ahw-dung-kho` với một tệp Excel: AI hỏi từng câu một; trước khi chốt không có kho, plugin hay dữ liệu nào được tạo; mẫu đổi thì spec đổi theo; sau khi chốt AI làm tới bước 7 không hỏi thêm.
23. Dữ liệu thiếu nguồn vào kho với chữ "Chưa rõ". Không luật nào ở trạng thái Đang dùng mà chưa có người xác nhận.
24. Chạy `ahw-dung-danh-sach-don` với một Google Sheet: tab Đơn hiện đúng số dòng, bảng gốc không đổi.
25. Yêu cầu skill một việc app chưa hỗ trợ: AI dừng và nói thiếu gì, repo app không đổi.
26. Tệp tích lũy của công ty mẫu: không có giá, tên khách hay số liệu của họ.
27. Sửa `SKILL.md` rồi cập nhật app: phần sửa còn nguyên, có báo bản mới. Bật cả bốn skill: độ dài mỗi lượt chat thường chỉ tăng phần tên và mô tả.
28. So `ahw-grilling` với bản gốc: chỉ khác các chỗ ở điều 73. Có tệp giấy phép.
28a. Đưa `ahw-tao-plugin` cho một AI không có mã nguồn AHW, trên máy không có Python: viết được plugin có một tab, một công cụ và một ô cài đặt, kiểm đạt, cài vào AHW chạy đúng.
28b. Cài đè plugin kho của công ty mẫu: kho trên máy này còn đủ dòng và tệp.

**Mọi đợt:** nền tối, nền sáng, cửa sổ 375 px. Trợ lý làm được từng việc có công cụ ở mục 9.

## 12. Ngoài phạm vi

- Dựng kho cho một công ty thật. PO chưa có công ty nào.
- Tìm hoặc xem gộp nhiều công ty; phân quyền theo từng người.
- Sửa ngược vào phần mềm đang dùng của công ty khác.
- Skill chạy trong Claude Code ngoài AHW: app không chặn được việc tra nhầm kho.

## 13. Clarify

### PO trả lời bằng thẻ

| # | Câu hỏi | Trả lời |
|---|---|---|
| C1 | Có cả kho nghề khác không? | Có |
| C2 | Công ty thứ hai là ai? | Chưa có công ty nào |
| C3 | Kho công ty khác lấy dữ liệu thế nào? | Chép vào kho riêng, phần mềm cũ chỉ đọc. Thay hai câu trả lời trước: "nối vào phần mềm có sẵn" và "xem và sửa ngay" |
| C4 | Đơn biết thuộc công ty nào bằng cách nào? | Theo danh sách đơn, đổi riêng từng đơn được |
| C5 | Đơn chưa biết thuộc công ty nào? | Dừng, hỏi chọn |
| C6 | Trợ lý chung xem được công ty nào? | Mọi công ty, ghi rõ tên |
| C7 | Chưa có giao diện riêng thì hiện gì? | Màn hình 4 cấp mặc định |
| C8 | Làm gì trước? | Tách phần OHTA ra trước |
| C9 | Tách thì có đổi dữ liệu OHTA không? | Không, giữ nguyên |

### PO nói qua cuộc gọi, máy có thể nghe nhầm

Phiên thiết kế Cài đặt ghi lại và chuyển sang. PO xem có dòng nào hiểu sai không:

| Điều hiểu được | Ở điều |
|---|---|
| App chỉ là khung chung; thêm công ty không sửa app | 1 |
| Bốn cấp như nhau, giao diện mỗi công ty một kiểu | 3, 36, 43 |
| Mỗi công ty hai kho riêng; lưu trên máy hoặc máy chủ | 6, 7 |
| Kho dữ liệu vẫn lưu theo job, linh hoạt theo công ty | 39 |
| Plugin Teams tự quyết cách kết nối, app chỉ cho khung | 48 |
| Skill của app có tiền tố `ahw-`, để trong thư mục skill; hai skill dựng kho gộp làm một | 53, 60, 74 |
| Thêm skill để AI và người dùng viết được plugin mà không đọc mã nguồn AHW | 72a tới 72d |
| Dựng mẫu trước, người dùng chốt, rồi AI làm tới cùng | 54 tới 56 |
| Chỉ viết plugin, không bắt buộc Rust | 57, 58 |
| Nguồn đơn để mở, người dùng tự quyết | 66 |
| Grilling giữ gần nguyên bản, chỉ đổi thành hỏi từng câu | 73 |
| Tên plugin có tên công ty | 52 |

**Còn chờ PO:** trên cuộc gọi PO nhắc ChromaDB. Ngày 26/12/2026 PO đã chốt không dùng ChromaDB. Spec theo quyết định cũ (điều 10). Phiên thiết kế Cài đặt đang hỏi lại.

### AI tự chọn, duyệt spec là đồng ý

- Đổi công ty của đơn đang làm thì mở phiên mới (điều 31).
- Công ty không dùng Teams thì lấy tên người sửa theo điều 35.
- Giao diện riêng không được ra mạng (điều 44).
- Không cho đặt kho trong OneDrive (điều 12).
- Người dùng phải xác nhận từng luật ở cấp 4 (điều 64).

## 14. Rủi ro

- **Đợt 2 dài và chưa có tính năng mới để thấy.** Màn hình OHTA phải viết lại để chạy trong ô của plugin. Bước Plan phải thử dời một màn nhỏ trước, đo công và độ mượt, rồi mới chốt cách dời phần còn lại.
- **"Không sửa app" chỉ đúng trong khung đã có.** Nghề nào cần điều khung chưa hỗ trợ thì vẫn phải thêm vào app một lần. Công ty video mẫu là phép thử đầu tiên, không phải bằng chứng cho mọi nghề.
- **Plugin do AI viết chạy với quyền của người dùng.** Ô giao diện bị giới hạn (điều 44), nhưng phần chương trình của plugin thì không. Vì vậy giữ thẻ xin phép khi cài.
- **AI đọc sai dữ liệu khi dựng kho.** Bước duyệt, chữ "Chưa rõ" và báo cáo ở điều 65 giảm rủi ro, không loại hết.
- **Kho trên một máy** hỏng cùng máy đó nếu sao lưu để chung ổ. App nhắc chọn ổ khác.
- **Tên người sửa** do app gửi lên, máy chủ kho không tự kiểm được với Microsoft.
- **Quay về bản AHW cũ** sau đợt 1 thì phải nhập lại khóa.
