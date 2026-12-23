# G19 đợt 2b: hình trong câu hỏi, Markdown, công cụ cho model CLI

Theo `spec.md` điều 13a (hình) và hai việc bổ sung cho bảng trợ lý: câu trả lời hiện đúng định dạng Markdown; model chạy bằng dòng lệnh (CLI) dùng được công cụ của AHW.

## A. Hình trong `ask_user`

- Mỗi câu hỏi và mỗi lựa chọn có thêm `image` (không bắt buộc): đúng một trong `path` hoặc `svg`, bắt buộc `alt`, thêm được `label` hoặc `source` làm ghi chú. `path` là png, jpg, gif, webp, bmp, hoặc pdf kèm `page` và `crop` `[x, y, rộng, cao]` (tỉ lệ 0 đến 1).
- Đối số sai dạng thì báo lỗi cho model, không hiện thẻ. Hình không mở được thì thẻ vẫn hiện, báo tại chỗ; kết quả công cụ cũng nói hình nào hỏng.
- Thư mục được phép: thư mục dữ liệu, thư mục workflow đang mở, thư mục người dùng đã thêm (`claude_dirs`), thư mục của lượt Claude Code. So sau khi đã giải đường dẫn thật (liên kết, `..`). Không lấy tệp trong thư mục con bắt đầu bằng dấu chấm. Đường dẫn mạng chỉ nhận khi nằm trong thư mục được phép.
- Loại tệp kiểm bằng byte đầu tệp. Ảnh tối đa 5 MB, svg 200 KB, tệp pdf 50 MB (ảnh cắt ra vẫn tối đa 5 MB).
- Svg chỉ hiện qua thẻ `<img>`. Vẫn từ chối `<script`, `<foreignObject`, tham chiếu ra ngoài.
- Trang pdf vẽ bằng `Windows.Data.Pdf` (crate `windows` đã có sẵn trong cây phụ thuộc). Ngoài Windows thì báo không mở được.
- Hình được chép vào `files/` của cuộc chat. Thẻ chỉ giữ tên tệp, `alt` và dòng nguồn (tên tệp và trang, hoặc "Hình minh hoạ"). Nhật ký thêm dòng `ask_pictures` để mở lại vẫn thấy; lịch sử gửi model giữ nguyên đối số model đã gửi.
- Claude Code nhận `ask_user` qua máy chủ MCP `ahw`; `AskUserQuestion` của nó giữ nguyên.
- Thẻ: hình của câu ở trên lựa chọn, hình của lựa chọn ở bên phải, ngoài vùng bấm chọn. Bấm để phóng to; `Esc` đóng hình trước.

## B. Markdown

Câu trả lời của trợ lý dựng thành phần tử Dioxus (không chèn HTML): tiêu đề, đậm, nghiêng, danh sách, liên kết, mã trong dòng, khối mã, trích dẫn. HTML trong câu trả lời hiện thành chữ. Liên kết `https://` mở theo luật mở trang web có sẵn; `file:///` mở theo luật mở tệp có sẵn (chương trình người dùng đặt theo đuôi tệp, không có thì xem trong khung Tệp). Loại khác chỉ hiện thành chữ.

## C. Model CLI

Chỉ trong trợ lý. Khi model thuộc loại CLI và có công cụ, câu gửi đi mô tả công cụ và yêu cầu trả lời bằng khối ```` ```ahw-tool {"name":…,"arguments":{…}} ```` . Khối trong câu trả lời thành lời gọi công cụ, chạy qua đúng vòng lặp của trợ lý (mức quyền, thẻ, bản nháp). Chỉ tính khối đúng tên đó; JSON sai thành lỗi công cụ. Module AI của workflow và `provider.rs` không đổi.

## Bộ test

Lõi: `crates/ahw-core/tests/g19_hinh.rs`. App: `crates/ahw-app/src/assistant/g19c_tests.rs`.

| Mã | Kiểm |
|---|---|
| G19-51 | Mô tả công cụ bắt câu về hình dạng phải có hình; lược đồ có `image` ở câu và lựa chọn |
| G19-52 | Hình sai dạng (hai nguồn, không nguồn, thiếu `alt`, crop sai): lỗi cho model, không hiện thẻ; gọi không hình vẫn như cũ |
| G19-53 | Ảnh png được chép vào cuộc chat; thẻ giữ tên tệp và dòng nguồn; mở lại vẫn thấy |
| G19-54 | Ngoài thư mục, `..`, thư mục ẩn, sai loại, quá lớn, không có: báo tại chỗ, vẫn trả lời được |
| G19-55 | Thư mục người dùng thêm thì được; đường dẫn tương đối tính từ workflow đang mở |
| G19-56 | Liên kết thư mục trỏ ra ngoài thì từ chối (Windows) |
| G19-57 | Svg hợp lệ được giữ, ghi "Hình minh hoạ"; svg có script, foreignObject, tham chiếu ngoài hoặc quá lớn bị từ chối |
| G19-58 | Trang pdf được vẽ và cắt đúng vùng; trang không có thì báo tại chỗ (Windows) |
| G19-59 | Claude Code thấy `ask_user` qua MCP và gọi được kèm hình |
| G19-60 | Model CLI: khối `ahw-tool` chạy công cụ, kết quả quay lại câu gửi sau |
| G19-61 | Model CLI: công cụ cần hỏi vẫn hiện thẻ |
| G19-62 | Model CLI: JSON sai thành lỗi công cụ; khối khác tên, khối lồng, câu gửi bị chép lại không tính |
| G19-63 | Yêu cầu không có công cụ của CLI giữ nguyên |
| G19-65 | Thẻ: hình của câu, hình của lựa chọn ngoài vùng chọn, `alt`, dòng nguồn, báo hình hỏng |
| G19-66 | Dòng thời gian hiện lại hình của câu đã hỏi |
| G19-67 | Markdown: định dạng hiện đúng, HTML thành chữ, tên tệp có gạch dưới giữ nguyên |
| G19-68 | Liên kết: chỉ `https://` và `file:///` mở được |
