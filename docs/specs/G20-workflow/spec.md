# G20: Tab Workflow mới

Trạng thái: **PO đã duyệt ngày 24/12/2026, cùng bản mẫu 4.**
Mẫu bấm thử: [mau-workflow-4.html](mau-4.html).

Phần SKILL sửa ngày 26/12/2026 theo [bản mẫu 5](mau-5-ngang.html), PO duyệt cùng ngày: sơ đồ nằm ngang, danh sách đơn đang chạy và chờ, tiến độ của một đơn. Các điều 8, 11, 11a, 23, 33t đã sửa theo; điều mới là 11j đến 11l và mục 6b.

## 0. Vì sao làm lại

- Quy trình `ohta-lam-don` cũ có 29 khối, chỉ 2 khối là việc AI làm thật; 14 khối chỉ để chạy lệnh và rẽ nhánh. Lần chạy gần nhất dừng giữa chừng.
- Skill `ohta-lamdon` đã tả đủ các bước cho AI. Sơ đồ cũ tả lại lần nữa, sửa một bên thì bên kia sai.

Hướng mới, theo lời PO: AI chạy theo **skill**. Sơ đồ khối để **người xem hiểu** quy trình và sửa được. Trợ lý đọc skill để vẽ sơ đồ, và đọc sơ đồ để viết skill.

## 1. Tab mặc định

1. Thanh trái luôn có: **Workflow, Kho tri thức, Kho dữ liệu, Đơn**. Cài AHW là có, không phải bật.
2. **Kho dữ liệu** là tên mới của Kho hoàn thành.
3. Máy không nối được kho thì hai tab kho vẫn hiện, ghi rõ chưa nối được và nút thử lại.

## 1b. Workflow chia hai phần

3a. **SKILL**: các quy trình AI chạy thật. Ở đây hẹn giờ, đặt điều kiện, bấm Chạy.
3b. **Mô tả**: sơ đồ để đọc và lưu làm tài liệu, ví dụ công cụ `ohta-ve` vẽ một đơn thế nào, hay quan hệ giữa các khái niệm trong kho. Phần này không chạy gì.
3c. Hai phần nối nhau: một khối ở SKILL gắn được một sơ đồ mô tả, bấm là mở. Sơ đồ mô tả ghi rõ bước nào đang dùng nó, bấm là quay lại.

## 2. Quy trình gồm gì

4. Một quy trình có ba phần:

| Phần | Lưu ở đâu | Ai dùng |
|---|---|---|
| Skill (`SKILL.md`) | Thư mục skill, như hiện nay | AI chạy theo đây. Đây là bản gốc |
| Sơ đồ | Tệp `so-do.json` cạnh `SKILL.md` | Người xem và sửa |
| Điều kiện mở phiên | Cài đặt AHW của máy này | AHW tự mở phiên |

5. Điều kiện mở phiên không nằm trong skill. Skill được chép sang nhiều máy; để trong đó thì máy nào cũng tự mở phiên.
6. Ba quy trình có sẵn khi cài: **Làm đơn** (`ohta-lamdon`), **Check hằng ngày** (`ohta-check`), **Báo giá** (`ohta-baogia`). Các bước trong mẫu là bản nháp; bản thật vẽ từ skill đang dùng.

## 3. Bốn loại khối

7. Chỉ còn bốn loại, không có cổng vào ra:

| Khối | Màu | Nghĩa |
|---|---|---|
| Khi nào mở phiên | Vàng | Mỗi quy trình đúng một khối, đứng đầu |
| AI làm trong phiên chính | Xanh dương | Một việc AI tự làm |
| Dừng chờ bạn | Hồng | Phiên dừng, báo chuông, chờ trả lời hoặc duyệt |
| Việc tách ra phiên riêng | Xanh ngọc, viền đứt | Chạy ở phiên phụ, xong báo kết quả về phiên chính |

8. Điều kiện ghi ở dòng cuối của khối, ví dụ "Khi: Có chỗ chưa rõ". Không có khối rẽ nhánh.
9. Mỗi khối có: tên, việc cần làm, chỉ làm khi, skill dùng, đọc gì ở Kho tri thức, ghi gì vào Kho dữ liệu.
10. Liên kết với hai kho vẽ thẳng trên sơ đồ, theo Điều 3b.
11. Khối được xếp tự động, theo hàng ngang như điều 11a. Mỗi khối ghi số bước.

## 3b. Liên kết với Kho tri thức và Kho dữ liệu

11a. Sơ đồ của một quy trình nằm ngang: **Kho tri thức** ở trên, **Kho dữ liệu** ở dưới, các bước ở giữa. Bước đi hàng đầu từ trái sang phải, hàng sau từ phải sang trái. Hai kho chỉ hiện các mục mà quy trình đó dùng.
11b. Đường liền, mũi tên vào khối: bước đó **đọc** kho. Đường đứt, mũi tên ra khỏi khối: bước đó **ghi** vào kho. Màu đường theo kho.
11c. Mỗi đường nối có ba điều: lấy gì hoặc ghi gì, kho chưa có thì làm sao, và lượt chạy gần nhất đã dùng dòng nào (kèm mã ID).
11d. Bấm một khối: các đường của khối đó sáng lên, phần khác mờ đi, bên phải liệt kê từng liên kết. Bấm một mục của kho: hiện mọi bước ở mọi quy trình đang đọc hoặc ghi mục đó, kèm nút mở trong kho.
11e. Trong kho, hồ sơ mỗi mục có phần **Quy trình đang dùng**. Bấm thì về đúng khối trên sơ đồ.
11f. Thêm hoặc bỏ liên kết trên sơ đồ là sửa skill, nên theo Điều 5: xem phần đổi rồi mới lưu.
11g. Trang **Toàn cảnh** mở đầu tiên, vẽ cả vòng: kho cho AI làm đơn, đơn đạt check hằng ngày vào Kho dữ liệu, điều mới gặp vào Chờ xác nhận, bạn xác nhận thì quay lại Kho tri thức.
11h. Quy trình Làm đơn không ghi thẳng vào Đơn hoàn thành. Nó ghi vào **Đơn đang làm**, tức thư mục đơn, viền đứt. Check hằng ngày đạt mới vào kho, như PO đã chốt.
11i. Dòng nào của kho đã dùng lấy từ dấu vết "Dựa vào" của kho 4 cấp. Lượt chạy không có dấu vết thì ghi "Chưa có lượt chạy nào ghi lại".

11j. AHW tự chọn số cột và cỡ hình để cả quy trình nằm vừa khung, không phải cuộn. Khung quá nhỏ thì hình rộng bằng khung và cuộn xuống.
11k. Đường nối với kho đi qua khe giữa các khối, không đè lên khối.
11l. **Toàn cảnh** vẫn vẽ ba cột, thu cho vừa khung. Phần **Mô tả** giữ nguyên.

## 4. Từ skill ra sơ đồ

12. Nút **Vẽ lại từ skill**: trợ lý đọc `SKILL.md` và các tệp nó dẫn tới, rồi vẽ. Chỗ không chắc thì ghi "Chưa rõ" trên khối, không đoán.
13. Mỗi khối nhớ đoạn nào của skill sinh ra nó. Bấm khối thì đoạn đó sáng lên, bấm đoạn thì khối sáng lên.
14. Skill đổi mà sơ đồ chưa vẽ lại: hiện "Skill đã đổi, sơ đồ là bản cũ". Không tự vẽ lại, vì vẽ tốn lượt AI.

## 5. Từ sơ đồ ra skill

15. Nút **Tạo skill từ sơ đồ**: trợ lý chỉ sửa đoạn ứng với khối đã đổi, phần khác của skill giữ nguyên.
16. Trước khi lưu, hiện phần bỏ và phần thêm cạnh nhau. Bấm đồng ý mới ghi. Bản cũ được giữ để quay lại.
17. Skill bị sửa ở nơi khác trong lúc đang sửa sơ đồ: không ghi đè, báo và cho xem lại.
18. Lưu là ghi vào thư mục skill trên máy. Đẩy OHTA_TOOL lên GitHub vẫn chờ PO bảo.
19. **Thêm quy trình** có ba cách: từ skill đang có, nói với trợ lý, hoặc sơ đồ trống.

## 6. Phiên làm việc

20. Một đơn một phiên chính, chạy từ đầu tới cuối. Đơn đã có phiên thì vào tiếp phiên đó.
21. Khối "Việc tách ra phiên riêng" mở phiên phụ. Phiên phụ chỉ nhận phần việc được giao, xong thì gửi kết quả về phiên chính. Nó không nhắn Teams.
22. Phiên phụ hỏng hoặc quá giờ: phiên chính nhận tin báo lỗi rồi dừng hỏi bạn, không tự coi là đạt.
23. Khi phiên đang chạy, khối đang làm sáng lên; khối xong có dấu ✓ cạnh số bước. Phiên không báo bước thì ghi "Không rõ đang ở bước nào".
23a. Phiên được nhắc báo bước khi sơ đồ còn khớp với skill: skill chưa đổi, hoặc đã đổi nhưng đoạn nguồn của mọi khối vẫn còn nguyên trong skill.
24. Giữ mức tối đa 5 phiên đơn chạy cùng lúc, đơn khác xếp hàng. Phiên phụ không tính vào 5.

## 6b. Đơn đang chạy và chờ

Bỏ đơn khỏi danh sách, đánh dấu hoàn thành và tự bỏ đơn đã xong: xem [G24](../G24-bo-don-khoi-danh-sach/spec.md).

24a. Danh sách **Đơn đang chạy và chờ** nằm trên cùng cột phải, trên khung Chi tiết. Đầu danh sách ghi "N chạy, M chờ". Danh sách này thay các dòng trạng thái phiên phía trên sơ đồ.
24b. Ba nhóm, theo thứ tự:

| Nhóm | Gồm | Ghi | Nút |
|---|---|---|---|
| Chờ bạn | Phiên có thẻ câu hỏi, có tin chờ duyệt gửi hoặc chờ kiểm, hoặc đã dừng ở khối "Dừng chờ bạn" | Bước mấy, chờ bạn trả lời | Mở |
| Chờ bạn | Đơn khớp điều kiện mà chưa mở phiên | Khớp điều kiện, chưa mở phiên | Chạy |
| Đang chạy | Phiên đang có lượt chạy | Bước mấy, tên bước | Mở |
| Chờ tới lượt | Đơn xếp hàng, đơn chờ hết hạn mức | Thứ mấy trong hàng, hoặc chạy tiếp lúc mấy giờ | Mở, nếu là việc của một đơn (G24) |

24c. Trang của một quy trình chỉ hiện đơn của skill đó. Toàn cảnh hiện mọi đơn, tên quy trình nằm sau tình trạng (G24). Không có đơn nào thì ghi rõ là không có.
24d. Nhóm "Khớp điều kiện" lấy từ chuông, nên tắt mở AHW vẫn còn. Đơn đã có phiên của skill đó, hoặc không còn trong danh sách đơn đang theo dõi, thì không hiện.
24e. Bấm một đơn để xem tiến độ, bấm lần nữa để thôi. Ở Toàn cảnh, bấm đơn thì sang quy trình của đơn đó.
24f. Sơ đồ khi đang xem một đơn: bước đã qua có ✓, bước đang làm viền sáng, phần khác mờ đi.
24g. Khung Chi tiết liệt kê đủ các bước: ✓ kèm giờ bắt đầu, ● đang làm hoặc chờ bạn, – "Không báo" với bước nằm trước bước hiện tại mà phiên không báo, ○ chưa tới. AHW không tự coi bước không báo là đã xong. Bấm một bước thì mở chi tiết bước đó.
24h. Giờ bắt đầu lấy từ dòng "▶ Bước n" của phiên. Phiên làm lại một bước thì lấy giờ lần sau.

**Trợ lý làm việc này bằng gì** (G22)

| Việc của người dùng | Công cụ của trợ lý |
|---|---|
| Xem đơn nào đang chạy, đang chờ, tới bước nào | `process_orders` |
| Mở phiên của một đơn | `order_open` |
| Chạy đơn đã khớp điều kiện | `process_run` |
| Bấm chọn một đơn để sơ đồ sáng theo | Chỉ người dùng: đây là cách xem trên màn hình, trợ lý trả lời bằng chữ |

## 7. Điều kiện mở phiên

25. Năm kiểu: đơn mới giao cho AI, đơn đổi trạng thái, bạn nhắn lệnh trên Teams, theo giờ, bạn bấm Chạy.
26. Lọc thêm theo công ty, độ khó, hạn giao.
27. **Tự mở** mặc định **tắt**. Tắt thì đủ điều kiện chỉ báo chuông, bạn bấm mới mở.
28. Bật thì AHW mở phiên và làm tới khối "Dừng chờ bạn" đầu tiên.
29. Nút **Chạy thử** cho biết đơn nào sẽ khớp, không mở phiên nào.
30. Một đơn chỉ khớp một lần cho mỗi điều kiện. Hai quy trình cùng khớp một đơn thì hỏi bạn chọn.
31. Lệnh trên Teams chỉ nhận từ người trong danh sách được phép, như G19. Hiện chỉ có PO.
32. Gửi hoặc sửa trên Teams giữ đúng bảng quyền theo độ khó của G19. Sơ đồ không nới được quyền đó.
33. Các luật ở nút Auto vẫn chạy như cũ, kể cả luật chuyển tiếp tin. Luật có hành động gọi workflow cũ thì ngừng hành động đó và báo để chọn quy trình mới.

33a. Một quy trình có được **nhiều điều kiện**, khớp một cái là đủ. Mỗi điều kiện có nút Tự mở riêng.
33b. **Hẹn giờ**: chọn giờ và các ngày trong tuần, hiện sẵn lần chạy tới.
33c. AHW đang tắt lúc tới giờ thì không chạy. Mở lại trong ngày thì chuông báo "Lỡ lượt 17:00", bấm mới chạy.
33d. Dòng lọc chọn cột, phép so và giá trị. Các dòng lọc trong một điều kiện phải khớp hết.
33e. Tóm tắt các điều kiện nằm ngay trên sơ đồ của quy trình.

## 7b. Phần Mô tả

33f. Bên trái là danh sách tài liệu theo nhóm, có ô tìm. Ở giữa là sơ đồ, bên phải là bài viết của sơ đồ đó.
33g. Năm loại khối: Bước, Chỗ rẽ, Dữ liệu hoặc tệp, Khái niệm, Ghi chú. Kéo để xếp, nối hai khối, ghi chữ trên mũi tên, thêm, bỏ.
33h. Một khối mở được **sơ đồ nhỏ hơn**, ví dụ khối "Vẽ tấm bẻ" mở sơ đồ "Tấm bẻ được tính thế nào".
33i. Ba cách tạo: nhờ trợ lý đọc skill, tệp mã, tài liệu hoặc mục trong kho rồi vẽ; tả bằng lời; tự vẽ. Trợ lý không chắc thì ghi "Chưa rõ".
33j. Mỗi sơ đồ ghi nguồn. Nguồn đổi thì hiện "Nguồn đã đổi, sơ đồ là bản cũ", không tự vẽ lại.
33k. Sơ đồ của kho vẽ thẳng từ bảng Quan hệ, chỉ xem, luôn theo kho. Muốn ghi chú thì chép thành bản riêng.
33l. Lưu mỗi sơ đồ một tệp trong `AHWorkflow\mo-ta` trên máy này. Giữ các bản cũ. Xuất được ảnh PNG và trang HTML.
33m. AI đọc được phần Mô tả để tham khảo, nhưng không coi đó là lệnh phải làm. Lệnh nằm ở skill.

## 7c. Kho dữ liệu gồm những gì

33n. Đầu tab Kho dữ liệu có bảng nói rõ từng phần, lưu ở đâu, đang có bao nhiêu. Số đếm lấy từ kho, không viết cứng.

| Phần | Chứa gì | Lưu ở |
|---|---|---|
| Đơn, tấm | Mã, công ty, ngày xong, kích thước, vật liệu, công đoạn từng tấm | DuckDB |
| Tin nhắn | Chữ trong chuỗi Teams của đơn | DuckDB |
| Lỗi, trường hợp | Lỗi đã gặp, cách đã xử lý | DuckDB |
| Tệp của đơn | Bản vẽ khách, DXF từng tấm, tệp S, CSV, PDF, ảnh | Thư mục KhoDon trên máy chủ. DuckDB chỉ ghi tên, mã băm, chỗ để |
| Vector | Dãy số để tìm đơn giống nhau | DuckDB, bảng `vector`. Đang trống |

33o. Không dùng ChromaDB. DuckDB đã lưu và so được vector; thêm một kho nữa thì phải giữ hai nơi khớp nhau và sao lưu hai lần.
33p. Kho tri thức và Kho dữ liệu nằm chung tệp DuckDB, khác bảng. Nhờ vậy nối thẳng được bằng mã ID.

## 7d. Kiểu vẽ sơ đồ

Theo mẫu PO gửi: [open-motion, node connections](https://github.com/yogupro/open-motion/tree/main/demos/11-anuar-node-connections) (giấy phép MIT). Chỉ theo kiểu dáng, không chép mã của mẫu.

33q. Khối là thẻ phẳng, nền trầm, có chấm màu nhỏ phát sáng cho biết loại. Màu loại không tô cả viền khi khối đang nghỉ.
33r. Đường nối là dây cong phát sáng, có điểm cắm sáng ở đầu đi. Nét liền là đọc, nét đứt là ghi, mũi tên chỉ chiều.
33s. Bấm một khối: khối sáng viền, dây của nó sáng lên và có một gói sáng chạy một lượt theo chiều đọc, ghi. Phần không liên quan mờ đi.
33t. Nút **Xem chạy** nằm ở thanh chú giải dưới sơ đồ, cho gói sáng đi lần lượt qua các bước và ghi bằng chữ đang ở bước nào. Đây chỉ là minh họa, không mở phiên, không chạy skill. Bấm lần nữa là dừng.
33u. Khi có phiên chạy thật, sơ đồ dùng cùng kiểu sáng đó để chỉ bước đang làm.
33v. Không có chuyển động chạy mãi. Máy đặt giảm chuyển động thì bỏ gói sáng, chỉ sáng viền khối.

## 8. Phần cũ

34. Bỏ khối khởi động, tool, điều phối, cổng vào ra, bảng khối, bộ chạy workflow và các chỗ chỉ phục vụ chúng.
35. Ba quy trình cũ `234`, `lam-don`, `ohta-lam-don` chuyển vào `workflows\cu`, không xóa. Lịch sử chạy cũ giữ nguyên tệp.
36. Chuông giữ thẻ câu hỏi và thẻ duyệt, bỏ phần xem sơ đồ của workflow cũ.
37. Làm hai đợt. Đợt 1: màn hình mới, cất tệp cũ, chạy thật quy trình Làm đơn. Đợt 2, sau khi đợt 1 chạy ổn: gỡ mã cũ.

## 9. Kiểm nhận

1. Cài mới: bốn tab có ngay, không phải bật gì.
2. Vẽ `ohta-lamdon` từ skill ra đủ các bước; mỗi khối chỉ đúng đoạn của skill.
3. Sửa một khối rồi tạo skill: chỉ đoạn đó đổi, phần còn lại giống từng chữ.
4. Không bấm đồng ý thì `SKILL.md` không đổi. Quay lại bản cũ được.
5. Sửa `SKILL.md` ở ngoài: AHW báo sơ đồ là bản cũ, và không ghi đè.
6. Tự mở đang tắt: đơn khớp chỉ có chuông, không có phiên.
7. Tự mở đang bật, trên đơn thử: mở đúng một phiên, dừng ở khối "Dừng chờ bạn" đầu tiên.
8. Phiên phụ xong thì kết quả hiện ở phiên chính. Tắt ngang phiên phụ thì phiên chính báo và dừng.
9. Người ngoài danh sách nhắn lệnh: không có phiên nào mở.
10. Luật chuyển tiếp tin ở nút Auto vẫn có lượt chạy sau khi cài.
11. Ba tệp cũ còn đủ trong `workflows\cu`.
12. Mọi đường nối trên sơ đồ khớp với skill. Bấm mục kho ra đúng chỗ trong kho, và từ kho về đúng khối.
12a. Chạy một đơn thử: liên kết của từng khối hiện đúng các dòng kho mà lượt đó đã dùng.
12b. Làm đơn thử xong, Đơn hoàn thành không có đơn đó cho tới khi check hằng ngày ghi đạt.
12c. Hẹn giờ trên đơn thử: tới giờ đúng một phiên mở. Tắt AHW qua giờ hẹn rồi mở lại: chỉ có chuông báo lỡ lượt.
12d. Tự vẽ một sơ đồ mô tả, tắt AHW, mở lại: còn đủ khối, vị trí, chữ, bài viết.
12e. Sửa sơ đồ mô tả không làm đổi tệp skill nào.
12f. Từ khối Vẽ mở sơ đồ `ohta-ve`, vào sơ đồ tấm bẻ, rồi quay về đúng khối.
12g. Số ở bảng "Gồm những gì" bằng số đếm trực tiếp trong kho.
12h. Bấm Xem chạy ở mọi quy trình và sơ đồ mô tả: đi hết các bước, dừng được giữa chừng, không có phiên nào mở.
12i. Quy trình Làm đơn (9 bước) nằm vừa khung ở cửa sổ 1600×900 và 1920×1000, không phải cuộn.
12j. Đơn thử đang chạy có trong nhóm Đang chạy, đúng bước. Bấm vào thì sơ đồ và danh sách bước khớp với phiên.
12k. Tắt AHW rồi mở lại: đơn khớp điều kiện mà chưa chạy vẫn còn trong danh sách.
13. Nền tối, nền sáng, màn hình 375px: không tràn, không lỗi.

## 10. Không làm

- Nhiều người cùng sửa một sơ đồ.
- Kéo thả khối ở phần SKILL. Khối ở đó tự xếp; phần Mô tả thì kéo được.
- Chạy quy trình bằng bộ máy khác Claude Code.
- Cho đồng nghiệp giao việc cho AI.
- Bật tìm đơn giống nhau bằng vector. Việc này tốn tiền Gemini và gửi dữ liệu đơn ra ngoài, nên là việc riêng.
