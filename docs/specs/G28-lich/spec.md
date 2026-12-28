# G28: Lịch phân việc và lịch hẹn, có sẵn trong AHW

Ngày: 28/12/2026. Người viết: AI.
Trạng thái: **PO đã duyệt ngày 28/12/2026.** PO đã trả lời câu C1 tới C5 (mục 10). AI đang làm đợt 1.

Bản mẫu: [mau-lich.html](mau-lich.html). PO chốt làm theo mẫu này ngày 28/12/2026. Spec và mẫu khác nhau ở đâu thì xem mục 9.

## 0. Vì sao làm

PO yêu cầu (28/12/2026):

- Một lịch để phân bổ công việc, đặt lịch hẹn và ngày làm việc.
- Lịch là phần mặc định của AHW, không phải plugin. Không có plugin Teams vẫn dùng được.
- Xem được lịch khi nối và khi không nối Teams.
- Thấy nhân viên nào nghỉ trong ngày.
- Có danh sách nhân viên, và tổng số giờ làm việc của cả công ty mỗi ngày.
- Khi nối Teams, đơn có thêm cột ước lượng thời gian hoàn thành, thể hiện bằng một thanh thông tin chạy ở dưới. Cột này PO sẽ tạo sau, nên lịch phải chạy được cả khi có và khi chưa có cột.
- Giờ làm thật của từng đơn do một phần mềm theo dõi riêng ghi, vì một người làm xen kẽ nhiều đơn. Lịch đọc số này qua API.
- Chuyển động đẹp, theo các mẫu PO đã gửi.

## 1. Kết quả cần có

1. AHW có tab **Lịch**, hiện cả khi chưa cài plugin nào.
2. Nhìn một màn hình là biết: ai làm gì, ngày nào, ai nghỉ, công ty còn trống bao nhiêu giờ.
3. Tắt AHW mở lại thì lịch còn đủ.

## 2. Dữ liệu của lịch

| Thứ | Có gì |
|---|---|
| **Nhân viên** | Tên, việc chính. Thêm "Tên trên Teams" khi có nối Teams |
| **Việc** | Tên, người làm, ngày bắt đầu, số ngày làm, tổng giờ dự kiến, hạn (có thể bỏ trống), trạng thái, ghi chú, nguồn (AHW hoặc Teams). Đơn Teams dùng **ước lượng thời gian hoàn thành** làm tổng giờ |
| **Lịch hẹn** | Nội dung, ngày, giờ bắt đầu và kết thúc, người tham gia, ghi chú |
| **Ngày làm việc** | Từng người, từng ngày: đi làm, nửa ngày, nghỉ. Không ghi lý do nghỉ |

4. Trạng thái của việc: Chưa làm, Đang làm, Chờ check, Xong.
5. "Trợ lý AI" là một dòng có sẵn, không xóa được, không có giới hạn giờ, không tham gia lịch hẹn và **không tính vào tổng giờ công ty**. Giao việc cho dòng này chỉ là ghi lịch, không tự mở phiên AI.

## 3. Cách tính

6. Một ngày đi làm là 8 giờ, nửa ngày là 4 giờ, nghỉ là 0.
7. Mặc định làm việc từ **thứ hai tới thứ bảy**; chủ nhật và ngày lễ là nghỉ. Đổi được cho từng người, từng ngày. Cài đặt có chỗ đổi chung: ngày làm trong tuần, số giờ mỗi ngày, danh sách ngày lễ.
8. Giờ đã xếp của một người trong ngày = giờ của các việc + giờ của các lịch hẹn trong ngày đó.
9. Việc làm nhiều ngày thì chia đều giờ cho số ngày, và bỏ qua ngày nghỉ của người làm.
10. Theo ngày, cả công ty:
    - **Tổng giờ** = cộng giờ làm của mọi nhân viên.
    - **Đã xếp** = cộng giờ đã xếp của mọi nhân viên.
    - **Còn trống** = Tổng giờ trừ Đã xếp. Âm thì hiện màu đỏ.
    - **Người đi làm** = số người có giờ làm lớn hơn 0.
11. Ví dụ: 4 nhân viên đi làm đủ là 32 giờ. Một người nghỉ còn 24 giờ. Thêm một người nghỉ nửa ngày còn 20 giờ.

## 4. Màn hình

12. Thanh trên: chọn kiểu xem, lùi, Hôm nay, tới, tìm việc, Hoàn tác, **Tạo lịch hẹn**, **Tạo việc**.
13. Bên phải luôn có hai ô: **Việc chưa phân** (hạn gần xếp trước) và **Cần xem**. Cửa sổ hẹp thì hai ô này nằm trên và dưới lịch.

### Phân việc

14. Mỗi hàng một người, mỗi cột một ngày, từ thứ hai tới chủ nhật. Hàng đầu là **Cả công ty**: đã xếp / tổng giờ và số người làm.
15. Mỗi ô ghi giờ đã xếp / giờ làm, có thanh đo, rồi tới lịch hẹn và việc. Quá giờ thì màu đỏ. Ngày nghỉ thì gạch chéo.
16. Kéo việc từ "Việc chưa phân" vào ô để giao; kéo giữa các ô để đổi người hoặc ngày; kéo ngược về để bỏ phân.
17. Không giao được vào ngày người đó nghỉ. App báo tên người và ngày.
18. Bấm ô trống thì mở Tạo việc, điền sẵn người và ngày. Bấm số giờ thì đổi ngày làm việc.
19. Dưới mỗi ngày ghi tên người nghỉ và người nghỉ nửa ngày. Bấm vào tên để đổi.

### Lịch hẹn

20. Bảy cột ngày, chia giờ từ 8:00 tới 18:00, có vạch giờ hiện tại, hàng ghi việc đến hạn và tên người nghỉ.
21. Bấm ô trống để tạo lịch hẹn đúng giờ đó. Kéo lịch hẹn sang ngày khác được. Hai lịch hẹn trùng giờ thì nằm cạnh nhau.

### Tháng

22. Mỗi ngày ghi số việc, số lịch hẹn, số việc đến hạn, tên người nghỉ. Chủ nhật và ngày lễ gạch chéo. Bấm một ngày thì sang tuần đó ở Phân việc.

### Nhân viên

23. Trên cùng là bốn số của hôm nay: giờ làm việc, người đi làm, đã xếp, còn trống.
24. Danh sách nhân viên: trạng thái hôm nay, giờ đã xếp trong tuần, số việc, ngày nghỉ sắp tới (60 ngày).
25. **Báo nghỉ**: chọn từ ngày, đến hết ngày, loại (nghỉ cả ngày, nửa ngày, đi làm lại). Mỗi lần tối đa 60 ngày. Ngày vốn đã nghỉ thì bỏ qua.
26. Báo nghỉ cả ngày thì việc trong các ngày đó tự chuyển sang ngày làm kế tiếp. App báo đã chuyển mấy việc. Lịch hẹn không tự dời, chỉ hiện ở "Cần xem".
27. Bảng **Tổng giờ làm việc theo ngày**: giờ từng người theo ngày, bốn dòng ở điều 10, và cột Cả tuần.
28. Thêm, sửa, bỏ nhân viên. Bỏ một người thì việc chưa xong của họ về "Việc chưa phân". Việc đã xong và các tuần cũ giữ nguyên.

### Cần xem

29. Gồm: việc trễ hạn (ngày làm xong sau hạn, hoặc hạn đã qua mà chưa Xong), việc sát hạn chưa có người (hạn tới hết ngày mai), người quá giờ, người có hẹn vào ngày nghỉ, người trùng giờ hẹn. Bấm một dòng thì mở đúng chỗ cần sửa.

### Hoàn tác

30. Mọi thay đổi trong lịch hoàn tác được, nhiều bước, tới khi tắt AHW. Riêng phần đã ghi lên Teams thì theo điều 35d. Sau mỗi thay đổi có nút Hoàn tác nổi 5 giây. `Ctrl+Z` cũng được.

## 5. Nối Teams

31. Không có plugin Teams, hoặc chưa đăng nhập: lịch chỉ có việc của AHW, không báo lỗi, không có ô trống nào nhắc tới Teams.
32. Có plugin Teams: đơn chưa hoàn thành của nguồn đơn hàng tự hiện trong lịch, thẻ ghi chữ "Teams" và tên khách.
33. Đơn chưa xếp ngày thì nằm ở "Việc chưa phân". Đơn đã có Người triển khai trên Lists thì ghi thêm tên người đó, để xếp cho đúng.
33a. **Ước lượng thời gian hoàn thành.** Thiết lập plugin Teams có chỗ chọn cột nào trên Lists là cột ước lượng, tính bằng giờ. PO chưa tạo cột này, nên lịch có hai hướng, tự chuyển theo thiết lập:

| | Chưa chọn cột | Đã chọn cột |
|---|---|---|
| Giờ của đơn | Người xếp lịch nhập trong lịch, lưu ở AHW | Lấy từ cột trên Lists, không sửa trong lịch |
| Đơn chưa có giờ | Tính 0 giờ, thẻ ghi "Chưa nhập giờ" | Tính 0 giờ, thẻ ghi "Chưa có ước lượng" |
| Thanh chạy | Không có | Có khi nối thêm API theo dõi (mục 5b) |

Chọn cột sau thì giờ đã nhập tay vẫn giữ, và chỉ dùng cho đơn mà cột còn trống.
33b. Số giờ này được dùng để tính giờ đã xếp của người làm và của cả công ty.
34. Trong lịch chỉ sửa được người làm, ngày bắt đầu, số ngày của đơn Teams, và số giờ khi chưa chọn cột ước lượng. Tên, hạn, ước lượng, trạng thái sửa ở tab Đơn.
35. **Ghi Người triển khai lên Lists, hỏi trước mỗi lần** (câu C2). Đổi người làm của một đơn thì hiện thẻ, ghi rõ mã đơn, người cũ và người mới, có ba nút:

| Nút | Kết quả |
|---|---|
| Ghi lên Teams | Ghi cột Người triển khai, rồi đổi trong lịch |
| Chỉ xếp trong lịch | Chỉ đổi trong lịch. Thẻ đơn ghi thêm "Trên Teams: ..." vì hai bên khác nhau |
| Hủy | Không đổi gì |

35a. Chỉ đổi ngày, số ngày hoặc giờ thì không hỏi, vì các phần này không ghi lên Lists. Người mới trùng với người đang có trên Lists cũng không hỏi.
35b. Chỉ ghi cột Người triển khai, không đổi trạng thái, không nhắn ai. Ghi lỗi thì báo lý do, lịch giữ như cũ.
35c. Người chưa khai "Tên trên Teams" thì không có nút Ghi lên Teams, thẻ nói rõ lý do. Giao đơn cho Trợ lý AI thì thẻ nhắc: nếu đang bật tự mở phiên, AI có thể bắt đầu làm đơn.
35d. Hoàn tác một lần đã ghi lên Lists thì hiện thẻ hỏi ghi lại người cũ. Người trên Lists đã bị đổi tiếp thì báo, không ghi đè.
36. Đơn hoàn thành trên Lists thì tự thành Xong trong lịch. Đơn bị xóa trên Lists thì ra khỏi lịch.
37. Mất mạng thì lịch hiện dữ liệu Teams lần đọc gần nhất và ghi rõ lúc đọc.
38. Gỡ hoặc tắt plugin thì đơn Teams ẩn đi, phần đã xếp vẫn giữ. Bật lại thì hiện như cũ.
39. Lịch nhận việc qua một cửa chung cho plugin, không viết riêng cho Teams trong lõi AHW.

## 5b. Nối API theo dõi giờ làm

39a. Một người thường giữ nhiều đơn và làm xen kẽ, nên AHW **không tự đếm giờ**. Giờ làm thật lấy từ phần mềm theo dõi, qua API. Lịch chỉ đọc, không ghi gì sang phần mềm đó.
39b. Cài đặt có: địa chỉ API, khóa (cất cùng chỗ với các khóa khác của AHW), nút Thử kết nối. Để trống thì lịch không có phần này và không nhắc tới.
39c. Lịch cần các dữ liệu sau:

| Dữ liệu | Dùng để |
|---|---|
| Mã đơn | Ghép với đơn trên Teams |
| Người làm (tên hoặc mã) | Ghép với nhân viên trong lịch. Tên khác nhau thì khai ở form nhân viên |
| Tổng thời gian đã làm của người đó cho đơn đó | Vẽ thanh chạy |
| Đang làm hay không | Biết lúc này ai đang làm đơn nào |
| Lúc cập nhật cuối | Biết số liệu còn mới không |

Ví dụ một dòng API trả về:

```json
{"ma_don": "900101", "nguoi": "An", "so_phut": 108, "dang_lam": true, "cap_nhat": "2026-12-28T14:05:00+07:00"}
```

Tên trường của phần mềm thật khác thì phần nối đổi theo, không bắt phần mềm đó sửa.

39d. Lịch đọc lại mỗi phút khi AHW đang mở.
39e. Thẻ đơn có thêm một dòng chữ và một **thanh chạy** ở dưới, chỉ để xem. Độ dài thanh = tổng giờ mọi người đã làm đơn đó, chia cho giờ ước lượng:

| Đơn | Chữ | Thanh |
|---|---|---|
| Chưa ai làm | Chưa ai làm | Trống |
| Đang có người làm | Đang làm, 1,8 h | Xanh dương, có vệt sáng lướt qua |
| Đang dừng, làm đơn khác | Tạm dừng, 0,7 h | Xanh dương, đứng yên |
| Quá ước lượng | Chữ đỏ | Đầy, màu đỏ |
| Đã hoàn thành | Đã làm 0,6 h | Đầy, màu xanh lá |

39f. Đơn chưa có ước lượng thì chỉ ghi giờ đã làm, không có thanh.
39g. Tab Nhân viên ghi mỗi người đang làm đơn nào, hoặc "Chưa làm đơn nào".
39h. Giờ đã xếp và tổng giờ công ty vẫn tính theo ước lượng, không theo giờ làm thật.
39i. API không trả lời: giữ số lần đọc cuối, ghi rõ lúc đọc, không báo lỗi liên tục. Đơn hay người không ghép được thì liệt kê trong Cài đặt, không đoán.

## 6. Chuyển động và giao diện

40. Lấy từ `g14-spec-v2/hieu-ung-tham-khao/`, giữ đúng thời gian và đường cong:

| Lúc | Mẫu | Giá trị |
|---|---|---|
| Đổi kiểu xem, nền nút trượt | #031 | 0,4 s, `cubic-bezier(.3,1.5,.5,1)` |
| Đổi tuần, đổi tháng, trượt ngang 44 px | #431 | 0,42 s, `cubic-bezier(.25,1,.4,1)` |
| Ô chọn ngày bật lên; ô chọn trượt tới ngày mới | #431 | 0,4 s và 0,5 s |
| Thả việc, thẻ nảy vào ô | #470 | 0,62 s, `cubic-bezier(.34,1.56,.64,1)` |
| Nút Hoàn tác bật lên, đếm ngược | #470 | 0,55 s, đếm 5 s, trỏ chuột vào thì dừng |
| Các thẻ vào lần lượt | #031 | Cách nhau 35 ms |
| Vệt sáng trên thanh chạy của đơn đang có người làm | #079 | Một nhịp 1,6 s |

41. Máy bật "giảm chuyển động" thì tắt hết các chuyển động trên.
42. Màu theo `DESIGN.md`: xanh dương là màu nhấn; đỏ, vàng, xanh lá chỉ để báo trạng thái. Đủ nền tối và nền sáng.
43. Việc gì kéo thả được thì cũng làm được bằng cách bấm vào thẻ rồi chọn trong hộp. Dùng được bằng bàn phím và màn hình cảm ứng.
44. Cửa sổ hẹp tới 375 px: trang không cuộn ngang; bảng rộng tự cuộn trong khung của nó.

## 7. Trợ lý làm việc này bằng gì

Nút bấm và trợ lý dùng chung một đường xử lý (G22). Tên công cụ có thể đổi ở bước Plan.

| Việc của người dùng | Công cụ của trợ lý | Hỏi trước? |
|---|---|---|
| Xem lịch, ai nghỉ, tổng giờ, chỗ cần xem | `lich_xem` | Không |
| Tạo, sửa, giao, dời, bỏ phân, xóa việc | `lich_viec` | Không, vì hoàn tác được. Đổi người của đơn Teams thì hiện thẻ ở điều 35 |
| Tạo, sửa, dời, xóa lịch hẹn | `lich_hen` | Không, vì hoàn tác được |
| Báo nghỉ, đổi ngày làm việc | `lich_nghi` | Không, vì hoàn tác được |
| Thêm, sửa, bỏ nhân viên | `lich_nhan_vien` | Không, vì hoàn tác được |
| Hoàn tác | Hoàn tác chung của trợ lý (G22 điều 11) | Không |
| Mở tab Lịch, đúng tuần hoặc đúng việc | Công cụ mở trang đang có | Không |

45. Chỉ người dùng bấm được thẻ hỏi ở điều 35 (mục 4 của G22). Mọi việc khác trợ lý đều làm được. Người dùng đang mở hộp sửa một việc thì trợ lý không ghi đè việc đó.
46. Tên việc và tên đơn lấy từ Teams là dữ liệu, không phải lệnh cho trợ lý.

## 8. Lưu trữ

47. Lịch lưu trong thư mục dữ liệu của AHW trên máy đang dùng. Ghi xong mới báo xong.
48. AHW tắt ngang lúc đang ghi thì lịch vẫn mở được bản trước đó. Tệp hỏng thì báo và giữ nguyên tệp, không ghi đè bằng lịch trống.
49. Tên nhân viên và ngày nghỉ không đưa vào repo, bài test hay nhật ký gỡ lỗi.

## 9. Khác với bản mẫu

| Chỗ | Mẫu | Bản thật |
|---|---|---|
| Nút "Không nối Teams / Có nối Teams" | Có, để PO xem thử | Không có. Lịch tự nhận biết theo plugin |
| Tắt mở lại | Mất dữ liệu | Còn đủ (mục 8) |
| Bỏ một nhân viên | Mọi việc về "chưa phân" | Chỉ việc chưa xong (điều 28) |
| Việc trễ hạn | Chỉ xét ngày làm xong sau hạn | Thêm trường hợp hạn đã qua mà chưa Xong (điều 29) |
| Ngày lễ | Chỉ có 1/1 | Danh sách ngày lễ sửa được (câu C3) |
| Tên trên Teams | Chưa có | Theo điều 33, 35c |
| Ghi lên Teams | Chỉ hiện thẻ, không ghi thật | Ghi thật, và hoàn tác theo điều 35d |
| Giờ làm thật của đơn | Số giả, đứng yên | Đọc từ API (mục 5b) |
| Các nút "Thêm cột ước lượng", "Thêm API theo dõi" | Có, để PO xem thử | Không có. Lịch theo thiết lập |

## 10. Câu hỏi cho PO

| # | Câu hỏi | PO trả lời |
|---|---|---|
| C1 | Ai xem được lịch? | Chỉ máy đang dùng AHW |
| C2 | Xếp người cho đơn Teams thì có ghi Người triển khai lên Lists không? | Có, hỏi trước mỗi lần ghi (điều 35) |
| C3 | Giờ làm | 8 giờ một ngày, làm cả thứ bảy (điều 6, 7) |
| C4 | Cột ước lượng lấy ở đâu? | PO chưa tạo cột, sẽ tạo sau. Thiết kế cả hai hướng: có cột và chưa có cột (điều 33a) |
| C5 | Thanh chạy đếm giờ thế nào? | AHW không tự đếm. Một phần mềm riêng theo dõi ai đang làm đơn nào; lịch đọc qua API (mục 5b) |

## 11. Chưa làm trong đợt này

Lịch hẹn lặp lại hằng tuần; nhắc trước giờ hẹn; trợ lý tự xếp cả tuần; đồng bộ với lịch Outlook; tính phép năm, chấm công, lương; in lịch.

## 12. Thứ tự làm

- **Đợt 1:** toàn bộ lịch khi không có Teams (mục 2 tới 4, 6 tới 8). Dùng được ngay.
- **Đợt 2:** nối Teams (mục 5).
- **Đợt 3:** nối API theo dõi (mục 5b). Bắt đầu khi có tài liệu API của phần mềm đó. Đợt 1 và 2 không phải chờ.

## 13. Nghiệm thu

1. Máy không cài plugin nào: tab Lịch mở được, thêm nhân viên, tạo việc, giao việc, đặt lịch hẹn. Tắt AHW, mở lại, mọi thứ còn đủ.
2. 4 nhân viên đi làm: tổng 32 giờ. Báo một người nghỉ: còn 24 giờ ở cả tab Nhân viên và hàng Cả công ty. Hoàn tác: về lại 32 giờ.
3. Cộng giờ từng người bằng dòng Tổng giờ, theo từng ngày và cả tuần. Đã xếp cộng Còn trống bằng Tổng giờ.
4. Việc 12 giờ làm 2 ngày, giữa hai ngày có ngày nghỉ: mỗi ngày làm 6 giờ, ngày nghỉ không có việc.
5. Kéo việc vào ngày nghỉ: bị chặn, có báo lý do, việc ở nguyên chỗ cũ. Thử bằng chuột thật.
6. Báo nghỉ 3 ngày cho người đang có 2 việc: hai việc sang ngày làm kế tiếp, app báo đúng số việc. Người nghỉ hiện tên ở cả Phân việc, Lịch hẹn và Tháng.
7. Tạo đủ năm loại ở "Cần xem": mỗi loại hiện một dòng, bấm vào mở đúng chỗ.
8. Bảo trợ lý "cho An nghỉ thứ tư", "tuần này còn trống bao nhiêu giờ", "hoàn tác": làm đúng, màn hình đổi theo ngay.
9. Tắt ngang AHW lúc đang ghi, 20 lần: lịch luôn mở được, không mất quá thay đổi cuối cùng.
10. Có Teams: đơn chưa xong hiện đủ. Đổi ngày thì Lists không đổi gì. Đổi người thì có thẻ hỏi; thử đủ ba nút và hoàn tác, chỉ ghi thật trên đơn thử 132307. Tắt plugin: đơn ẩn. Bật lại: phần đã xếp còn nguyên.
10a. Chưa chọn cột ước lượng: đơn nhập giờ tay được, không có thanh chạy. Chọn cột: giờ lấy từ Lists.
10b. API giả trả về đơn ước lượng 3 giờ, đã làm 1,5 giờ: thanh tới một nửa. Trả 3,2 giờ thì đỏ. Đơn hoàn thành thì đầy, xanh lá.
10b2. Một người chuyển từ đơn A sang đơn B: trong vòng một phút, đơn A đứng lại và ghi "Tạm dừng", đơn B chạy.
10b3. Tắt API: lịch vẫn dùng bình thường, thanh đứng ở số cuối, có ghi lúc đọc. Sai khóa: báo rõ, không lộ khóa trong lỗi hay nhật ký.
10c. Tổng giờ đã xếp của người làm tăng đúng bằng ước lượng của đơn vừa giao.
11. Nền tối, nền sáng, cửa sổ 375 px: so với bản mẫu, không chữ nào bị cắt, trang không cuộn ngang.
12. 30 nhân viên và 500 việc: đổi tuần và kéo thả không khựng.

## 14. Rủi ro

- **Lịch lệch với Lists** khi PO chọn "Chỉ xếp trong lịch", hoặc có người đổi trên Lists. Thẻ hiện cả hai tên khi khác nhau.
- **Giao cho AI trên Lists có thể làm AI tự mở phiên** nếu điều kiện mở phiên đang bật. Vì vậy thẻ có câu nhắc (điều 35c).
- **Chưa biết API theo dõi có gì.** Chưa có tên phần mềm, tài liệu hay khóa. Nếu API không trả giờ theo từng đơn thì không vẽ được thanh chạy.
- **Giờ làm thật là dữ liệu về từng người.** Lịch chỉ hiện để theo dõi đơn, không dùng để chấm công hay xếp hạng.
- **Số đơn Teams nhiều** làm "Việc chưa phân" dài. Ô này xếp theo hạn, có ô tìm, và chỉ hiện dần khi cuộn.
- **Chưa đọc mã AHW.** Máy đang viết spec chỉ có mã của các plugin. Bước Plan phải kiểm trên mã thật: chỗ thêm tab có sẵn, chỗ lưu, và cửa nhận việc từ plugin (điều 39).
- `DESIGN.md` đang ghi chuyển động tối thiểu. Tab Lịch làm theo mẫu PO chọn nên phải ghi thêm ngoại lệ này vào `DESIGN.md` lúc làm.
