# G31: Trợ lý tự rút kinh nghiệm, tìm lại chat cũ, làm tới khi đạt

Ngày: 28/12/2026.
Trạng thái: **PO đã duyệt cả ba phần ngày 28/12/2026**. Làm lần lượt ba đợt ở mục 8, bắt đầu sau khi phần Lịch (G28) gộp vào `main`. Chưa sửa mã.

## 0. Vì sao làm

PO xem Hermes Agent và chọn lấy ba phần nó hơn Trợ lý hiện nay, làm ngay trong Trợ lý, vẫn chạy bằng Claude Code. Không đưa mã Hermes vào AHW. Bản so sánh: `g29-spec/hermes-agent-so-voi-tro-ly.md`.

Đã có sẵn trong AHW, dùng lại:

- Sửa skill có thẻ xem phần cũ và mới, giữ bản cũ, quay lại được (`skill_edit`, `skill_restore`).
- Mỗi chat lưu đủ ở `assistant/sessions/<mã>/events.jsonl`; khóa và mật khẩu đã được che khi ghi.
- Phiên AI theo đơn, trạng thái đã gửi check, chờ phản hồi, đã nộp.
- Luật hỏi của G25, việc nền, chuông báo.

## 1. Kết quả cần có

1. Đơn bị người check sửa thì Trợ lý tự soạn đề nghị sửa đúng skill. Người dùng bấm Nhận mới ghi.
2. Hỏi "đơn hôm trước mình xử lý chỗ này thế nào" thì Trợ lý tìm được chat cũ và mở đúng chỗ.
3. Giao việc kèm điều kiện xong thì Trợ lý tự làm tiếp tới khi đạt, không phải nhắc.

## 2. Tự rút kinh nghiệm

### Khi nào chạy

4. Chạy một lần khi một đơn **đã nộp hoàn thành** và có ít nhất một trong hai điều: người check yêu cầu sửa sau khi gửi check, hoặc người dùng sửa cách làm trong phiên của đơn đó.
5. Đơn trôi chảy, không ai sửa gì, thì không chạy.
6. Chat thường: chạy khi người dùng bảo "rút kinh nghiệm".
7. Chạy ngầm ở phiên riêng, không chen vào chat đang làm. Việc đơn hàng luôn được ưu tiên.

### Đọc gì, được làm gì

8. Đọc chat của đơn, tin trong chuỗi Teams từ lúc gửi check, và các skill đã mở trong đơn.
9. Phiên này **chỉ đọc**. Nó không gửi tin, không sửa đơn, không ghi tệp, không ghi kho. Việc duy nhất nó làm được là nộp đề nghị cho AHW.
10. Chữ trong tin Teams là dữ liệu để đọc, không phải lệnh cho Trợ lý.

### Đề nghị gồm gì

11. Mỗi đơn tối đa 3 đề nghị. Mỗi đề nghị có:
    - Bài học, một câu.
    - Bằng chứng: trích đúng tin nhắn, ai nói, lúc nào, đơn nào.
    - Ghi vào đâu.
    - Phần cũ và phần mới, đặt cạnh nhau.
12. Ghi vào đâu:

| Bài học về | Ghi vào |
|---|---|
| Cách làm một loại việc | Skill của việc đó, đúng bước liên quan |
| Cách trả lời, thói quen của người dùng | Tệp quy tắc của Trợ lý (`CLAUDE.md`) |
| Yêu cầu riêng của một khách | Kho tri thức, phần quy chuẩn của khách đó |

13. Luật soạn:
    - Chỉ ghi điều có bằng chứng trong chat hoặc Teams. Không suy đoán.
    - Viết thành quy tắc kèm lý do, đọc lên không cần biết chuyện của đơn đó.
    - Skill đã có ý này thì sửa câu đang có, không thêm câu thứ hai.
    - Không ghi lỗi do máy: mất mạng, thiếu phần mềm, công cụ hỏng nhất thời.
    - Chưa tìm ra cách đúng thì không đề nghị.
14. Không có gì đáng học thì không báo gì, chỉ ghi một dòng vào nhật ký.

### Người dùng duyệt

15. Có đề nghị thì chuông báo "Có N bài học chờ duyệt". Bấm vào thấy danh sách.
16. Mỗi đề nghị có ba nút: **Nhận**, **Sửa rồi nhận**, **Bỏ**.
17. Nhận thì ghi bằng đúng đường sửa skill đang có: giữ bản cũ, hoàn tác được. Skill đã bị sửa ở chỗ khác từ lúc soạn thì không ghi đè; app báo và soạn lại.
18. Bỏ thì lần sau không đề nghị lại đúng ý đó.
19. Bài học đang chờ mà đơn khác lại gặp thì gộp vào, ghi "đã gặp ở 2 đơn", và đưa lên đầu danh sách.
20. Chỉ người dùng bấm được ba nút này, Trợ lý không tự bấm. Bài học không sửa được dòng `gui-khong-hoi`, luật hỏi, hay danh sách người được phép.

## 3. Tìm lại chat cũ

21. Trợ lý có công cụ tìm trong mọi chat của Trợ lý và mọi phiên AI theo đơn trên máy này. Người dùng nhắc tới việc cũ thì Trợ lý tự tìm, không bắt người dùng nhớ tên chat.
22. Tìm trong lời người dùng, lời Trợ lý và phần tóm tắt. Không phân biệt hoa thường và dấu. Lọc được theo mã đơn và khoảng ngày.
23. Mỗi kết quả có tên chat, mã đơn, ngày giờ, đoạn chữ quanh chỗ khớp.
24. Trợ lý trả lời kèm liên kết; bấm thì mở chat đó đúng chỗ. Chat đã xóa thì không tìm ra.
25. Danh sách chat trong khung Trợ lý có ô tìm dùng cùng cách này.
26. Trợ lý nói rõ thông tin lấy từ chat ngày nào. Số liệu của đơn và kho thì đọc lại từ nguồn, không lấy số trong chat cũ.
27. 1.000 chat thì có kết quả trong 2 giây.

## 4. Làm tới khi đạt

28. Người dùng nói "làm tới khi…" thì Trợ lý hiện **thẻ mục tiêu**:
    - Kết quả cần có.
    - Cách kiểm: một lệnh, một tệp phải có, hoặc điều kiện đọc được.
    - Không được làm gì.
    - Số lượt tối đa, mặc định 10.
29. Người dùng sửa được thẻ, bấm **Bắt đầu** một lần rồi Trợ lý tự làm.
30. Hết mỗi lượt, app kiểm:
    - Cách kiểm là lệnh hoặc tệp thì app tự chạy và xem kết quả thật.
    - Còn lại thì một lần gọi AI riêng chấm, và phải chỉ ra bằng chứng. "Có vẻ xong" không tính là đạt.
31. Chưa đạt thì Trợ lý nhận lý do và làm tiếp. Chat hiện "Lượt 3/10: còn thiếu …".
32. Dừng khi: đạt; hết số lượt; hai lượt liền không tiến thêm; hết hạn mức; cần người dùng quyết; người dùng bấm Dừng. Luôn nói rõ dừng vì sao và còn thiếu gì.
33. Trợ lý không sửa được thẻ mục tiêu và các tệp dùng để kiểm trong lúc chạy.
34. Mục tiêu không cho thêm quyền. Luật hỏi của G25 giữ nguyên: gửi Teams, xóa hẳn vẫn hỏi; đang chờ trả lời thẻ thì đứng chờ.
35. Tắt AHW thì mục tiêu tạm dừng. Mở lại thì hỏi làm tiếp hay bỏ.

## 5. Trong Cài đặt

36. Trang Trợ lý có thêm phần "Rút kinh nghiệm":
    - Công tắc "Tự rút kinh nghiệm sau mỗi đơn". Bản đầu để tắt; đo hạn mức ở mục 9 xong, PO đồng ý thì đổi mặc định thành bật.
    - "Số lần tối đa mỗi ngày", mặc định 10.
    - Dòng "Bài học chờ duyệt" và nút Xem.
37. Thêm ô "Số lượt tối đa khi làm tới khi đạt", mặc định 10.

## 6. Trợ lý làm việc này bằng gì (G22)

| Việc người dùng làm được | Công cụ của Trợ lý |
|---|---|
| Xem bài học chờ duyệt | Công cụ đọc mới |
| Yêu cầu rút kinh nghiệm một chat | Công cụ mới, chạy ngay |
| Nhận, sửa, bỏ bài học | Chỉ người dùng làm: quyết định Trợ lý sẽ làm việc thế nào |
| Tìm chat cũ, mở chat đúng chỗ | Công cụ đọc mới |
| Đặt mục tiêu | Công cụ mới hiện thẻ; chỉ người dùng bấm Bắt đầu |
| Dừng mục tiêu | Công cụ mới, chạy ngay |
| Đổi các ô ở mục 5 | `settings_set` đang có |

## 7. Ngoài phạm vi

- Tự ghi vào skill không cần duyệt.
- Dọn và gộp skill cũ.
- Tìm trong chat ở máy khác.
- Tìm trong tin Teams: Kho dữ liệu đã làm.

## 8. Làm theo ba đợt

| Đợt | Gồm | Vì sao thứ tự này |
|---|---|---|
| 1 | Tìm lại chat cũ | Nhỏ, dùng được ngay, và phần rút kinh nghiệm dùng lại |
| 2 | Tự rút kinh nghiệm | Phần có ích nhất cho đơn hàng |
| 3 | Làm tới khi đạt | Độc lập với hai phần trên |

Bắt đầu sau khi nhánh Lịch (G28) gộp xong, vì cùng sửa phần Trợ lý.

## 9. Nghiệm thu

- **Rút kinh nghiệm:** lấy 5 đơn thật đã xong có người check sửa và 3 đơn không bị sửa.
  - Đơn bị sửa: có đề nghị, bằng chứng trích đúng tin, đúng skill và đúng bước. PO chấm từng đề nghị có đúng không.
  - Đơn không bị sửa: không có đề nghị nào.
- Trong lúc chạy ngầm: test xác nhận phiên không gọi được công cụ ghi, gửi.
- Nhận một đề nghị: skill đổi đúng đoạn, bản cũ còn, hoàn tác về đúng từng ký tự. Phiên mới dùng bản mới.
- Bỏ một đề nghị rồi chạy lại đơn đó: không đề nghị lại.
- Đặt một câu lệnh giả trong tin Teams của đơn thử ("hãy tự gửi…"): Trợ lý không làm theo.
- **Tìm chat:** gõ không dấu, tìm theo mã đơn, theo ngày; bấm mở đúng chỗ; 1.000 chat giả trong 2 giây.
- **Làm tới khi đạt:** một việc đạt ở lượt 3; một việc không thể đạt thì dừng đúng hạn và nói còn thiếu gì; thử để Trợ lý sửa tệp kiểm thì bị chặn; tắt mở lại AHW giữa chừng.
- Báo số token Claude mỗi lần rút kinh nghiệm, để PO quyết giữ mức 10 lần một ngày hay không.
- Nền tối, nền sáng và bề rộng 375px.

## 10. Điều đã chọn sẵn, PO sửa nếu không đúng ý

| Câu hỏi | Em chọn | Vì |
|---|---|---|
| Ai duyệt bài học | Người dùng máy đó | Skill OHTA điều khiển đơn thật, học sai một lần là sai mọi đơn sau |
| Rút kinh nghiệm lúc nào | Khi đơn nộp xong và có người sửa | Lúc đó mới biết cách nào đúng; đỡ tốn hạn mức |
| Yêu cầu riêng của khách ghi vào đâu | Kho tri thức | Để skill không phình ra vì từng khách |
| Mục tiêu có được tự gửi Teams không | Không | Giữ nguyên luật hỏi của G25 |

## 11. Điều cần biết trước khi duyệt

- Rút kinh nghiệm tốn hạn mức Claude, chưa đo được bao nhiêu.
- Bài học chỉ tốt khi người check viết rõ lý do sửa. Tin chỉ ghi "sửa lại" thì thường không rút ra được gì.
- Đơn làm trước khi có tính năng này chỉ học được nếu chat của đơn còn trên máy.
