# G18d: tự cập nhật vật liệu từ bảng FNAME DATA

Ngày: 22/12/2026. Người viết: AI.
Trạng thái: **PO đã duyệt (22/12/2026), gồm đề xuất D1–D3.**
Nền: G18b và [G18c](../G18c-kho-tri-thuc/spec.md) (đã duyệt). Spec này đổi Điều 1.2 của G18b: nguồn vật liệu là bảng trên Google, không còn là tệp `catalog.csv`.

PO yêu cầu (22/12/2026): vật liệu trong kho lấy nguồn từ bảng Google Sheet FNAME DATA.

## 1. Hiện trạng đã kiểm

- Tab `catalog` của bảng có các cột `M, Loai, Z, T_list`. Ngày 22/12/2026 tab có 27 vật liệu và đã được nạp tay một lần vào kho.
- Công cụ Fname trên các máy cũng dùng bảng này. Tệp `catalog.csv` trên máy đã cũ (16/12, 13 vật liệu).
- Bảng đang mở cho "bất kỳ ai có đường link xem". Máy chủ kho đọc được mà không cần khóa hay đăng nhập.
- Hỏi Google một tên tab không có thì Google **không báo lỗi** mà trả về tab đầu tiên. Vì vậy phải kiểm tên cột trước khi nhận.
- Hiện nay sửa bất cứ ô nào của một vật liệu trong kho là vật liệu đó tách khỏi danh mục và không được cập nhật nữa.

## 2. PO đã chọn (22/12/2026)

| Câu hỏi | Trả lời |
|---|---|
| Lấy lại bảng lúc nào | Mỗi ngày, và có nút bấm |
| Kho và bảng ghi khác nhau | Theo bảng; khóa phần đó trong kho |
| Vật liệu bị xóa khỏi bảng | Giữ trong kho và đánh dấu |

## 3. Yêu cầu

### Điều 1. Khi nào lấy

1. Máy chủ kho lấy bảng khi khởi động, rồi mỗi ngày một lần khi còn chạy.
2. Tab Vật liệu có nút "Cập nhật từ bảng" để lấy ngay.
3. Lấy không được thì thử lại sau mỗi giờ. Trong lúc đó kho giữ nguyên vật liệu đang có và mọi việc khác vẫn chạy.
4. Việc này không phụ thuộc SharePoint hay Gemini: chưa cài hai thứ đó vẫn cập nhật được.
5. Hai lần lấy không chạy chồng nhau. Bấm nút khi đang lấy thì báo "đang cập nhật".

### Điều 2. Bảng là nguồn của những gì

1. Với vật liệu **có trong bảng**, tên, loại và danh sách độ dày luôn theo bảng. Bảng bớt một độ dày thì kho cũng bớt.
2. Mác và các cách viết khác là của kho: người sửa trong kho, lần cập nhật sau không ghi đè.
3. Trong kho không sửa được loại và độ dày của vật liệu có trong bảng, dù qua màn hình hay qua công cụ của AI. Thông báo nói rõ phải sửa ở bảng.
4. Vật liệu do người thêm trong kho mà bảng chưa có thì vẫn sửa được mọi ô. Khi bảng có tên đó, vật liệu chuyển sang theo bảng.
5. Vật liệu không còn trong bảng thì giữ nguyên trong kho, kèm nhãn "không còn trong bảng", và lại sửa được trong kho. Bảng ghi lại tên đó thì bỏ nhãn và theo bảng.
6. Cột `Z` (mã phôi) không lưu vào kho, như hiện nay.

### Điều 3. Kiểm trước khi ghi

1. Chỉ nhận khi dòng đầu có cột `M` và `T_list`. Trang lỗi, trang đăng nhập hoặc tab khác đều bị từ chối.
2. Một lần cập nhật được ghi trọn vẹn hoặc không ghi gì. Có dòng sai (ví dụ độ dày không phải số) thì không ghi, và báo tên vật liệu của dòng đó.
3. Bảng trống, hoặc mất **từ một nửa** số vật liệu trở lên so với lần trước, thì không ghi và báo để người kiểm bảng. Bấm nút lần nữa và xác nhận thì mới ghi.
4. Một tên có hai dòng cùng loại thì gộp độ dày. Khác loại thì tính là dòng sai.
5. Tên trong bảng đang là "cách viết khác" của một vật liệu khác trong kho thì bỏ qua riêng dòng đó và báo để người xử lý.

### Điều 4. Lịch sử và hoàn tác

1. Bảng không đổi gì so với kho thì không tạo bản mới, không ghi lịch sử.
2. Có thay đổi thì ghi một dòng lịch sử, tên máy là "bảng FNAME DATA", nêu số vật liệu thêm, đổi và không còn trong bảng. Các tấm đã có được chuẩn hóa lại theo G18b.
3. Lần cập nhật từ bảng **không có nút Hoàn tác**, vì lần lấy sau sẽ ghi lại y như cũ. Muốn đổi thì sửa ở bảng.

### Điều 5. Màn hình tab Vật liệu

Thêm một dòng trên đầu danh sách, còn lại giữ như mẫu G18c:

```
Nguồn: bảng FNAME DATA · 27 vật liệu · lấy lúc 08:00 23/12     [Mở bảng]  [Cập nhật từ bảng]
```

1. Lần lấy gần nhất bị lỗi thì dòng này nói rõ lý do và dữ liệu đang dùng là của lúc nào. Ví dụ: "Không lấy được bảng lúc 08:00 (không có mạng). Đang dùng bản 22/12."
2. Bấm "Cập nhật từ bảng" xong thì báo kết quả, ví dụ "Thêm 2, đổi 1" hoặc "Bảng không có gì mới".
3. Trong ô sửa vật liệu có trong bảng, loại và độ dày chỉ để xem, kèm chữ "Sửa ở bảng FNAME DATA".
4. "Mở bảng" mở đúng link trong trình duyệt.
5. Đúng ở nền sáng, nền tối và màn hình 375px.

### Điều 6. Cài đặt và an toàn

1. Link bảng là một cài đặt trên máy chủ kho. Chưa điền thì không tự lấy, tab Vật liệu ghi "Chưa đặt bảng nguồn".
2. Chỉ nhận link Google Sheet (`https://docs.google.com/spreadsheets/…`), và luôn đọc tab tên `catalog` dù link đang trỏ vào tab nào.
3. Chỉ đọc. Kho không ghi gì lên bảng và không gửi dữ liệu đơn, tấm hay công ty ra ngoài.
4. Giới hạn 30 giây và 1 MB cho mỗi lần lấy.

## 4. Đề xuất (PO đã duyệt)

| Mã | Đề xuất |
|---|---|
| D1 | Chặn khi bảng mất từ một nửa số vật liệu trở lên (Điều 3.3), để lỡ tay xóa bảng không làm hỏng kho |
| D2 | Lần cập nhật từ bảng không hoàn tác được trong kho (Điều 4.3) |
| D3 | Giữ bảng ở chế độ "ai có link đều xem được" như Fname đang dùng. Đổi sang riêng tư thì cả Fname và kho đều ngừng cập nhật |

## 5. Kiểm nhận

Dữ liệu giả, máy chủ bảng giả trong test; test không gọi Google.

| Mã | Đạt khi |
|---|---|
| KT-D1 | Khởi động thì lấy bảng; sau một ngày lấy lại; không cần cài SharePoint hay Gemini |
| KT-D2 | Bảng thêm vật liệu, thêm và bớt độ dày, đổi loại: kho theo đúng bảng |
| KT-D3 | Bảng không đổi: số bản và lịch sử giữ nguyên |
| KT-D4 | Sửa mác hoặc thêm cách viết khác, rồi cập nhật: phần đã sửa còn nguyên, độ dày vẫn theo bảng |
| KT-D5 | Sửa loại hoặc độ dày của vật liệu có trong bảng, qua màn hình và qua công cụ: bị từ chối, có câu chỉ sang bảng |
| KT-D6 | Vật liệu biến khỏi bảng: còn trong kho, có nhãn; tấm cũ vẫn tra được; ghi lại vào bảng thì hết nhãn |
| KT-D7 | Vật liệu người thêm trong kho: giữ nguyên khi bảng không có, theo bảng khi bảng có |
| KT-D8 | Mất mạng, quá 30 giây, trang HTML, sai tab, bảng quá 1 MB: kho không đổi, trạng thái nêu đúng lý do, thử lại sau một giờ |
| KT-D9 | Một dòng sai: không ghi dòng nào, báo đúng tên vật liệu |
| KT-D10 | Bảng trống hoặc mất từ một nửa: không ghi; bấm nút và xác nhận mới ghi |
| KT-D11 | Tên trùng cùng loại thì gộp độ dày; trùng với cách viết khác thì bỏ qua và báo |
| KT-D12 | Hai lần lấy cùng lúc: chỉ một lần chạy |
| KT-D13 | Link không phải Google Sheet bị từ chối; link trỏ vào tab `README` vẫn đọc đúng `catalog` |
| KT-D14 | Dòng cập nhật từ bảng trong lịch sử không có nút Hoàn tác |
| KT-D15 | Tab Vật liệu đúng Điều 5 ở hai nền và 375px, có ảnh chụp |

## 6. Ngoài phạm vi

- Ghi từ kho lên bảng.
- Lấy các tab khác (`trav_90`, `tam`, `trav_nho90`, `trav_thu`…).
- Tự sửa lỗi trong bảng, ví dụ `SUS304片面#400` thiếu dấu cách. Những dòng này sửa ở bảng, lần sau kho theo.
- Cập nhật `catalog.csv` của Fname và `ohta-doc`.
