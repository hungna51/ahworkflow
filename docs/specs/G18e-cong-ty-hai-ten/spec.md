# G18e: công ty khách hiện dạng cây, có tên Nhật và phiên âm, lấy thêm từ database giá

Ngày: 22/12/2026. Người viết: AI. Tên công ty trong ví dụ là tên bịa.
Trạng thái: **PO đã duyệt (22/12/2026), gồm đề xuất E1–E8.**
Nền: [G18c](../G18c-kho-tri-thuc/spec.md) (đã duyệt, đang dùng) và [G18d](../G18d-vat-lieu-tu-bang/spec.md) (đã duyệt, đang làm). Làm sau khi G18d xong, vì hai việc sửa chung nhiều tệp.

PO yêu cầu (22/12/2026): tên công ty trong danh sách bị lệch sang một bên; mỗi công ty phải hiện đủ tên tiếng Nhật và phiên âm; lấy thêm công ty từ nguồn mà tab CSV của OHTA Tool đang dùng.

## 1. Hiện trạng đã kiểm

- ハマテック bị lùi vào vì là công ty cấp 2 của ウミノン ở dòng ngay trên. Màn hình chỉ lùi chữ, không có mũi tên hay đường nối, nên trông như lỗi.
- Kho chỉ có một tên chính và các tên khác cho mỗi công ty, chưa có ô phiên âm.
- Tab CSV lấy công ty từ bảng `CongTy` trong database Postgres của web tính giá: cột `tenCongTy` là tên phiên âm (dạng `TNM NANTO`), cột `tiengNhat` là tên tiếng Nhật và có thể trống. Bảng không phân cấp 1 và cấp 2.
- Tab CSV khi so tên thì bỏ 株式会社, 有限会社, 合同会社, ㈱, 御中, 様, khoảng trắng, dấu nối, và không phân biệt hoa thường hay toàn / nửa độ rộng.
- Đọc database này cần chuỗi kết nối có mật khẩu. Plugin `ohta` đã có phần đọc bằng Rust (tài khoản chỉ đọc, bắt buộc TLS). Kho chưa có.
- Chưa kiểm: bảng thật có bao nhiêu công ty và bao nhiêu dòng thiếu tên Nhật. AI không đọc database vì không được dùng chuỗi kết nối.

## 2. PO đã chọn (22/12/2026)

| Câu hỏi | Trả lời |
|---|---|
| Công ty cấp 2 hiện thế nào | Dạng cây, có mũi tên thu gọn, giống cây thư mục của VS Code |
| Lúc mở tab | Thu gọn, nhớ nhánh đã mở lần trước |
| Tên trong kho và trong bảng khác nhau | Máy gợi ý, người bấm xác nhận |
| Công ty không có trong bảng thì phiên âm lấy đâu | Người gõ; tên katakana có gợi ý sẵn |

## 3. Yêu cầu

### Điều 1. Danh sách dạng cây

```
›  ウミノン  (1)            Cấp 1
   UMINON
   ドローイング                Cấp 1
   DOROINGU

⌄  ウミノン  (1)            Cấp 1
   UMINON
   │  ハマテック             Cấp 2
   │  HAMATEKKU
```

1. Công ty cấp 1 có công ty con thì có mũi tên ở đầu dòng và số công ty con. Công ty không có con thì không có mũi tên, nhưng tên vẫn thẳng cột với các công ty cấp 1 khác.
2. Bấm mũi tên thì mở hoặc thu nhánh. Bấm tên thì mở khung chi tiết như hiện nay.
3. Công ty con lùi vào một bậc, có đường dọc nối với công ty cấp 1.
4. Lần đầu mở tab thì mọi nhánh thu gọn. App nhớ nhánh nào đang mở trên từng máy, tắt app mở lại vẫn còn.
5. Khi tìm kiếm, nhánh có công ty con khớp thì tự mở. Xóa ô tìm thì các nhánh trở lại như trước khi tìm.
6. Mũi tên dùng được bằng bàn phím, và trình đọc màn hình đọc được là đang mở hay đang thu.

### Điều 2. Hai tên của một công ty

1. Mỗi công ty có tên tiếng Nhật và phiên âm. Tên tiếng Nhật là tên chính (chữ đậm), phiên âm ở dòng dưới, chữ nhỏ và nhạt hơn. (E1)
2. Công ty chỉ có phiên âm thì phiên âm là dòng chính, dòng dưới ghi "chưa có tên tiếng Nhật". Công ty chỉ có tên Nhật thì dòng dưới ghi "chưa có phiên âm".
3. Tìm bằng tên Nhật, phiên âm hoặc tên khác đều ra, theo đúng cách bỏ chữ như tab CSV ở mục 1.
4. Cấp 1 xếp theo phiên âm A–Z như tab CSV; công ty chưa có phiên âm xếp cuối. Cấp 2 xếp như vậy trong nhánh của nó. (E2)
5. Hai tên cũng hiện ở khung chi tiết công ty. Các ô chọn công ty khác trong tab Kho tri thức tìm được bằng cả hai tên.
6. Tên hay phiên âm mới chỉ để hiện, tìm và khớp công ty. Các quy chuẩn, đơn và công ty đã gộp giữ nguyên.

### Điều 3. Lấy từ database giá

1. Máy chủ kho đọc bảng `CongTy` khi khởi động, rồi mỗi ngày một lần; lỗi thì thử lại sau mỗi giờ và giữ dữ liệu đang có. Tab Công ty khách có nút "Cập nhật công ty". (E3)
2. Chỉ đọc hai cột `tenCongTy` và `tiengNhat`. Không đọc giá, hệ số hay cờ ưu đãi, và không ghi gì vào database.
3. Mọi công ty trong bảng đều vào kho, kể cả công ty chưa có đơn hay quy chuẩn. Công ty mới vào là cấp 1. (E4)
4. Khớp với công ty đã có trong kho:
   - Trùng hẳn tên Nhật, phiên âm hoặc một tên khác (sau khi bỏ chữ như mục 1) với **đúng một** công ty: nối vào công ty đó, ở cấp 1 hay cấp 2 đều được. Kho chỉ điền tên còn thiếu.
   - Gần giống, hoặc trùng với từ hai công ty trở lên: không tự nối và chưa thêm vào danh sách. Công ty vào nhóm "Cần xác nhận" ở đầu tab, với câu "TNM NANTO / ティーナミ南東 có phải là TNM không?" và ba nút: "Đúng", "Không, thêm công ty mới", "Để sau".
   - Không giống ai: thêm mới.
5. Câu trả lời ở nhóm "Cần xác nhận" được nhớ; các lần cập nhật sau không hỏi lại.
6. Tên người đã sửa trong kho không bị bảng ghi đè. Tên lấy từ bảng mà bảng đổi thì kho đổi theo; tên cũ chuyển thành tên khác để đơn cũ vẫn khớp. (E5)
7. Công ty không còn trong bảng thì giữ nguyên trong kho, không đánh dấu. (E6)
8. Bảng trống, hoặc mất từ một nửa số công ty so với lần trước: không ghi, và bấm nút thì phải xác nhận mới ghi, như G18d.
9. Có thay đổi thì ghi một dòng lịch sử, tên máy là "database giá", nêu số công ty thêm và đổi. Không đổi gì thì không tạo bản mới. Lần cập nhật này không có Hoàn tác. Câu trả lời xác nhận của người thì hoàn tác được.

### Điều 4. Phiên âm do người gõ

1. Khung sửa và khung thêm công ty có ô "Tên tiếng Nhật" và ô "Phiên âm".
2. Tên toàn katakana mà chưa có phiên âm thì ô phiên âm điền sẵn gợi ý, ví dụ ハマテック → `HAMATEKKU`. Gợi ý ghi rõ là "gợi ý" và chỉ được lưu khi người bấm Lưu.
3. Tên có kanji hoặc hiragana thì máy không đoán.

### Điều 5. Dòng nguồn trên tab

```
Nguồn: database giá · 120 công ty · lấy lúc 08:00 23/12              [Cập nhật công ty]
```

(Số 120 chỉ là ví dụ.) Lỗi thì ghi rõ lý do và đang dùng dữ liệu của lúc nào. Chưa đặt chuỗi kết nối thì ghi "Chưa đặt database giá"; danh sách, thêm và sửa công ty vẫn dùng bình thường.

### Điều 6. Chuỗi kết nối và an toàn

1. Chuỗi kết nối là một cài đặt trên **máy chủ kho**. Người tự dán vào; AI không đọc và không điền thay. Máy trạm không cần có.
2. Bắt buộc TLS và kiểm chứng chỉ máy chủ, không nối nếu thiếu. Giới hạn 30 giây mỗi lần lấy.
3. Chuỗi kết nối và mật khẩu không xuất hiện ở màn hình, thông báo lỗi, nhật ký, lịch sử, repo hay test.
4. Nên dùng một tài khoản riêng chỉ đọc được bảng `CongTy`, vì tài khoản của tab CSV đọc được cả bảng giá. (E7)

### Điều 7. Giao diện

Đúng ở nền sáng, nền tối và màn hình 375px. Mũi tên bấm được bằng ngón tay ở 375px. Không thêm mẫu mới; ảnh app thật được gửi PO xem khi xong. (E8)

## 4. Đề xuất (PO đã duyệt)

E1, E3 và E4 là các câu trong thẻ hỏi đầu tiên mà PO chưa bấm; AI ghi theo phương án đã đề xuất.

| Mã | Đề xuất |
|---|---|
| E1 | Tên Nhật là tên chính, phiên âm ở dòng dưới. Đơn trên Teams ghi tên Nhật |
| E2 | Xếp danh sách theo phiên âm A–Z |
| E3 | Tự lấy mỗi ngày và có nút bấm. PO dán chuỗi kết nối một lần |
| E4 | Đưa tất cả công ty trong bảng vào kho, không chỉ công ty đã có đơn |
| E5 | Khác với vật liệu: tên công ty sửa được trong kho, và tên người đã sửa thắng bảng |
| E6 | Công ty bị xóa khỏi bảng thì kho giữ nguyên, không đánh dấu |
| E7 | Tạo tài khoản database riêng chỉ đọc bảng `CongTy` cho kho. Không tạo thì vẫn chạy được bằng tài khoản chỉ đọc của tab CSV |
| E8 | Không làm mẫu HTML riêng, xem thẳng trên app |

## 5. Kiểm nhận

Tên công ty giả, database giả trong test; test không nối database thật.

| Mã | Đạt khi |
|---|---|
| KT-E1 | Công ty có con có mũi tên và đúng số con; mở, thu đúng; tên cấp 1 thẳng một cột |
| KT-E2 | Lần đầu thu gọn hết; mở một nhánh, tắt app rồi mở lại: nhánh đó vẫn mở |
| KT-E3 | Tìm tên công ty con: nhánh tự mở; xóa ô tìm: trở lại như cũ |
| KT-E4 | Hiện đủ hai tên; thiếu tên nào thì ghi đúng câu ở Điều 2.2; xếp đúng thứ tự |
| KT-E5 | Tìm bằng tên Nhật, phiên âm, tên có ㈱ hoặc 御中, chữ thường, nửa độ rộng: đều ra đúng công ty |
| KT-E6 | Lấy bảng lần đầu: công ty trùng được điền tên thiếu, công ty lạ được thêm ở cấp 1, công ty gần giống vào "Cần xác nhận" |
| KT-E7 | "Đúng", "Không, thêm công ty mới", "Để sau" làm đúng; cập nhật lại không hỏi lại câu đã trả lời |
| KT-E8 | Tên người đã sửa không bị ghi đè; tên bảng đổi thì kho đổi và đơn ghi tên cũ vẫn khớp |
| KT-E9 | Bảng không đổi: số bản và lịch sử giữ nguyên |
| KT-E10 | Bảng trống hoặc mất từ một nửa: không ghi, bấm nút và xác nhận mới ghi |
| KT-E11 | Mất mạng, sai mật khẩu, không có TLS, quá 30 giây: kho không đổi, báo đúng lý do, không lộ chuỗi kết nối ở màn hình hay nhật ký |
| KT-E12 | Chưa đặt chuỗi kết nối: tab vẫn dùng được, ghi "Chưa đặt database giá" |
| KT-E13 | ハマテック gợi ý `HAMATEKKU`, chưa Lưu thì chưa ghi; tên kanji không có gợi ý |
| KT-E14 | Quy chuẩn, đơn, công ty đã gộp và 49 quy chuẩn đang có không đổi sau khi nâng cấp kho |
| KT-E15 | App thật: nền sáng, nền tối, 375px, dùng được mũi tên bằng bàn phím |

## 6. Không làm

- Ghi ngược công ty, cấp 2 hay phiên âm lên database giá.
- Lấy giá, hệ số, công ty đặc biệt hay cờ ưu đãi vào kho.
- Tự đoán công ty nào là cấp 2 của công ty nào.
- Đổi tab CSV của OHTA Tool.
