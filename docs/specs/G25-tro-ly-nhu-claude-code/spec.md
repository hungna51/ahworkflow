# G25: Trợ lý làm việc như Claude Code, chỉ hỏi khi thật cần

Ngày: 26/12/2026.
Trạng thái: **PO đã duyệt ngày 26/12/2026**. Sửa mục 2 của G22 (ba mức quyền) và luật "chỉ hỏi việc nguy hiểm" ngày 26/12/2026.

## 0. Vì sao làm

PO muốn dạy và giao việc cho Trợ lý trong AHW như đang làm với Claude Code: nó tự làm, chỉ dừng hỏi ở những việc PO đã dặn trước.

Trợ lý chạy cùng chương trình Claude Code, nên phần đọc, sửa tệp, chạy lệnh, dùng skill và agent con đã có. Nhật ký và mã nguồn ngày 26/12/2026 cho thấy còn các chỗ sau:

- Mọi lượt gọi công cụ Teams trong nhật ký đều lỗi (sửa đơn, đọc đơn, tải tệp, liệt kê đơn). AHW gửi và chờ một kiểu dữ liệu, plugin trả kiểu khác.
- Công cụ của plugin hỏng thì Trợ lý chỉ thấy "exited with exit code: 1", không biết lý do.
- Còn hỏi ở nhiều việc PO không cần hỏi: đẩy mã, cài plugin, sửa kho, sửa dữ liệu AHW, ghi vào thư mục mạng.
- Tin nhắn lúc Trợ lý đang làm phải chờ tới hết lượt.
- Có việc chạy nền thì lượt chat bị giữ tới khi việc đó xong. Hết lượt thì Claude Code tắt, lịch hẹn mất theo.
- Bộ nhớ riêng của Trợ lý đang trống, và nó không có tệp ghi các quy tắc PO đã dạy.

## 1. Kết quả cần có

1. Ở chế độ Auto, Trợ lý chỉ hiện thẻ hỏi cho các việc ở mục 2.
2. Gửi hoặc sửa trên Teams, Lists: skill cho phép thì làm luôn.
3. Công cụ Teams dùng được. Công cụ nào hỏng thì Trợ lý đọc được lý do.
4. Nhắn chen được, chạy việc nền được, hẹn giờ được, nhớ được điều đã dạy.

## 2. Khi nào hỏi

5. Ở chế độ Auto, Trợ lý hỏi trước đúng các việc sau:

| Việc | Gồm |
|---|---|
| **Xóa không khôi phục được** | Xóa đơn, tệp trên đơn, dữ liệu kho. Xóa hẳn tệp trên máy hoặc thư mục mạng. Lệnh git làm mất phần chưa lưu hoặc ghi đè lịch sử đã đẩy. Gỡ plugin, xóa model, xóa khóa |
| **Mật khẩu và khóa đăng nhập** | Đọc, chép, gửi hoặc đổi khóa API, mật khẩu, phiên đăng nhập |
| **Gửi, sửa trên Teams và Lists khi skill không cho phép** | Theo mục 3 |

6. Không hỏi nữa:
   - Đẩy mã, tạo PR, gọi mạng, tải về, cài hoặc cập nhật plugin và chương trình.
   - Ghi vào thư mục mạng, thư mục dữ liệu của AHW, thư mục plugin.
   - Thêm và sửa dữ liệu trong kho. Xem dữ liệu kho, kể cả bốn công cụ `cho_duyet`, `tu_vung`, `quan_he`, `bang_chung`.
   - Trong app: mở phiên làm đơn, chạy quy trình, sửa skill, sửa luật Auto, chế độ xem, sơ đồ.
7. Xóa tệp trong thư mục tạm không hỏi, như hiện nay.
8. Trợ lý có công cụ bỏ tệp vào Thùng rác của Windows. Việc này lấy lại được nên không hỏi. Nơi không có Thùng rác (thư mục mạng) thì vẫn hỏi.
9. App không hiểu chắc lệnh làm gì thì chỉ hỏi khi trong lệnh có dấu hiệu của một việc ở bảng trên. Còn lại cho chạy.
10. Những điều PO từng dặn riêng vẫn giữ: gửi dữ liệu đơn sang Gemini phải hỏi; công tắc "Tự nhận và gửi đơn", danh sách người được phép, chế độ quyền và việc tự bấm thẻ của chính nó vẫn chỉ người dùng làm (mục 4 của G22).
11. Các chế độ quyền khác Auto giữ như hiện nay.

## 3. Skill cho phép gửi

12. Mỗi skill ghi việc được gửi ngay trong phần đầu của `SKILL.md`:

```
---
name: phanloai
description: ...
gui-khong-hoi: sua-don
---
```

13. Các giá trị dùng được:

| Giá trị | Cho phép |
|---|---|
| `gui-check` | Gửi check vào chuỗi đơn, đổi trạng thái đi kèm |
| `gui-hoan-thanh` | Gửi hoàn thành, đổi trạng thái đi kèm |
| `gui-tin` | Gửi tin, câu hỏi, ảnh và tệp vào chuỗi đơn |
| `sua-don` | Sửa cột của đơn trên Lists |

14. AHW bỏ thẻ hỏi khi đủ hai điều: skill đó đã được mở trong chính cuộc chat này, và việc sắp làm nằm trong dòng `gui-khong-hoi`. Thiếu một điều thì hiện thẻ.
15. Áp dụng như nhau cho công cụ `teams_…` của AHW và cho lệnh gửi mà skill chạy trong cửa sổ lệnh.
16. Xóa trên Teams, Lists luôn hỏi, skill không cho phép được.
17. Skill không ghi dòng này thì Trợ lý gọi thẳng việc gửi, và **thẻ của AHW là lần hỏi duy nhất**. Thẻ hiện nguyên nội dung tin, người nhận và tệp. Các skill đang dặn "cho người dùng duyệt rồi mới gửi" được sửa câu chữ theo ý này, để không phải duyệt hai lần.
18. Mỗi lần gửi không hỏi có một dòng trong chat: gửi gì, đơn nào, cho ai, theo skill nào.
19. Thêm hoặc sửa dòng `gui-khong-hoi` thì vẫn hiện thẻ. Nếu không, Trợ lý có thể tự cho phép mình gửi.

20. Giá trị ban đầu, lấy theo những gì skill đang viết:

| Skill | Không hỏi | Vì skill đang ghi |
|---|---|---|
| `phanloai` | `sua-don` | Bảo ghi Độ khó lên Lists, không đòi duyệt |
| `dieuphoi` | `gui-check` | Luật chạy thẳng 02/12/2026: đơn hết câu hỏi thì gửi check luôn. Skill vẫn hỏi một lần đầu lô: gửi ngay hay chờ duyệt |
| `baogia` | `gui-tin` | Chỉ gửi khi người dùng bảo gửi, cho ai |
| `lamdon`, `gui`, `hoi`, `check`, `sua` | không có | Chỉ gửi khi người dùng bảo, hoặc cho người dùng duyệt tin trước |

## 4. Sửa phần đang hỏng

21. Tất cả công cụ của plugin Teams gọi được từ Trợ lý và trả đúng dữ liệu.
22. Công cụ của plugin bất kỳ báo lỗi thì Trợ lý nhận nguyên lý do plugin đưa ra. Khóa và mật khẩu trong lý do được che.

## 5. Làm việc liên tục

23. **Nhắn chen.** Gửi tin lúc Trợ lý đang làm thì nó đọc ngay sau bước đang chạy, không phải chờ hết lượt. Tin chưa được đọc có nút bỏ, như hàng chờ hiện nay.
24. **Việc nền.** Trợ lý chạy việc lâu ở nền rồi trả lời xong lượt. Người dùng nhắn tiếp được. Việc nền xong thì Trợ lý tự báo và làm tiếp.
25. Chat có việc nền hiện một dòng "Đang chạy nền: …" và nút dừng.
26. **Hẹn giờ.** Người dùng bảo "30 phút nữa xem lại" hoặc "mỗi sáng 8 giờ" thì Trợ lý đặt lịch và tự làm khi tới giờ. Chat hiện các lịch đang có và nút hủy từng lịch.
27. Lịch chỉ chạy khi AHW đang mở. Lịch vẫn còn sau khi tắt và mở lại AHW; lịch đã lỡ thì chạy một lần khi mở lại.
28. Việc nền và lịch theo đúng luật hỏi ở mục 2 và 3. Không có ai trả lời thẻ thì việc đó dừng chờ, không tự làm.
29. Claude Code của chat tắt sau 30 phút không có việc gì, để khỏi tốn bộ nhớ máy. Nhắn tiếp thì chat mở lại như hiện nay.
30. Tắt AHW lúc còn việc nền thì app báo việc nào sẽ dừng.

## 6. Nhớ điều đã dạy

31. AHW có một tệp quy tắc của Trợ lý, `CLAUDE.md` trong thư mục dữ liệu AHW. Mọi chat Trợ lý mới đều đọc tệp này.
32. Người dùng bảo "từ giờ…" hoặc "nhớ là…" thì Trợ lý ghi vào đó hoặc vào bộ nhớ của nó, rồi nói đã ghi gì. Bảo quên thì nó xóa dòng đó.
33. Lần đầu tôi chép sang các quy tắc PO đã dạy ở Claude Code mà dùng được cho việc hằng ngày: cách trả lời, đơn thử, loại đơn làm khác thường lệ, chỗ sửa skill, máy build, kho ở máy chủ. Danh sách chép sẽ gửi PO xem trong báo cáo, không chép mật khẩu hay khóa.
34. Giao việc trong một dự án có `CLAUDE.md` riêng thì Trợ lý đọc tệp đó trước khi sửa.

## 7. Trợ lý làm việc này bằng gì (G22)

| Việc người dùng làm được | Công cụ của Trợ lý |
|---|---|
| Bỏ tệp vào Thùng rác | Công cụ mới của AHW |
| Xem, dừng việc nền | Công cụ sẵn có của Claude Code |
| Xem, đặt, hủy lịch | Công cụ của Claude Code hoặc của AHW, chọn ở bước Plan |
| Sửa điều đã nhớ | Sửa tệp quy tắc và bộ nhớ |
| Sửa dòng `gui-khong-hoi` | `skill_edit`, có thẻ hỏi |
| Trả lời thẻ hỏi | Chỉ người dùng làm |

## 8. Làm theo ba đợt

| Đợt | Gồm |
|---|---|
| 1 | Mục 2, 3, 4: bớt thẻ hỏi, skill cho phép gửi, sửa công cụ Teams |
| 2 | Mục 6 và nhắn chen |
| 3 | Việc nền và hẹn giờ |

Đợt nào test xanh thì gộp và cài đợt đó.

## 9. Nghiệm thu

- Chạy lại các lệnh thật trong nhật ký qua luật mới: thẻ chỉ còn ở việc thuộc mục 5. Báo số thẻ trước và sau.
- Có test cho từng loại ở bảng mục 5: xóa hẳn, xóa kho, git làm mất dữ liệu, đọc khóa, gửi Teams không có skill. Tất cả phải hỏi.
- Mở skill có `sua-don` rồi sửa Độ khó: không hỏi. Cũng skill đó mà gửi tin: hỏi. Chưa mở skill mà sửa đơn: hỏi.
- Thêm dòng `gui-khong-hoi` vào một skill: hỏi.
- Trong app thật: đọc đơn, liệt kê đơn, tải tệp bằng công cụ Teams. Sửa đơn và gửi tin chỉ thử ở đơn thử.
- Gọi công cụ Teams với đơn không có: Trợ lý nói được lý do.
- Nhắn chen lúc đang chạy lệnh; chạy việc nền 5 phút rồi nhắn tiếp; đặt lịch 2 phút; tắt và mở lại AHW khi còn lịch.
- Dạy một quy tắc ở chat này, mở chat mới, quy tắc còn hiệu lực.
- Xem app ở nền tối, nền sáng và bề rộng 375px.

## 10. Điều cần biết trước khi duyệt

- Trợ lý sẽ đẩy mã, cài chương trình, sửa dữ liệu AHW và gửi tệp ra ngoài mà không hỏi. Làm sai thì chỉ biết sau.
- Tin trên Teams và tệp của khách là nội dung người khác viết. Trợ lý được dặn không làm theo lệnh nằm trong đó, nhưng khi skill cho gửi luôn thì không còn thẻ để chặn nếu nó hiểu nhầm.

## 11. Clarify: PO quyết khi duyệt

| Câu | Tôi chọn sẵn | Nếu đổi |
|---|---|---|
| Q1. Skill nào được gửi không hỏi | Bảng ở mục 20 | Nói thêm hoặc bớt skill nào, việc nào |
| Q2. Sửa dòng `gui-khong-hoi` | Vẫn hỏi | Không hỏi thì Trợ lý tự cho phép mình gửi được |
| Q3. Phiên làm đơn và chat Điều phối | Giữ như hiện nay | Áp luật này cho cả hai loại |
| Q4. Gộp và cài | Mỗi đợt test xanh thì tự gộp và cài AHW, plugin Teams, plugin kho, lúc không có phiên chạy | Hỏi trước từng lần |

## 12. Ngoài phạm vi

- Trình duyệt, điều khiển máy tính, trang chia sẻ, mở phiên làm việc riêng.
- Đọc thẳng tệp PDF (máy thiếu chương trình `pdftoppm`) và vẽ bảng trong câu trả lời.
- Nội dung nghiệp vụ của các skill, ngoài dòng `gui-khong-hoi` và câu chữ về việc duyệt tin.

## 13. Chưa đo

- Claude Code có nhận tin chen giữa lượt và tự chạy lịch khi được AHW mở hay không. Đợt 2 và 3 phải thử trước; không được thì AHW tự giữ lịch.
- Một Claude Code để mở tốn bao nhiêu bộ nhớ.
