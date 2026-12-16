# G10: Mở tệp theo loại bằng ứng dụng đã chọn, cho khung Files (bước 1)

Trạng thái: **PO duyệt bước 1 (Specify) ngày 16/12/2026, qua việc gộp PR 434. Tiếp theo: bước 2 (Clarify), các câu hỏi mở ở cuối tài liệu chưa có câu trả lời.**

Nguồn: PO yêu cầu trong chat ngày 16/12/2026, nguyên văn: "mở bằng file của ahw. có cài đặt cho từng loại tệp ưu tiên mở bằng ứng dụng nào". G8 `spec.md` mục "Ngoài phạm vi" ghi việc này là tính năng của khung Files, spec riêng, và "Khi có, tệp mở từ tab plugin được hưởng theo".

Trong tài liệu này "đuôi tệp" là phần sau dấu chấm cuối cùng của tên tệp. "Luật mở" là một cặp gồm một đuôi tệp và một chương trình. "Module" là thứ đặt trên canvas, theo G6a.

## Mục tiêu

Người dùng đặt một lần: tệp đuôi nào thì mở bằng chương trình nào (ví dụ `.dxf` mở bằng một chương trình CAD). Từ đó, mọi chỗ khung Files mở tệp ra ngoài ứng dụng đều dùng chương trình đã đặt cho đuôi đó. Đuôi chưa đặt thì mở bằng ứng dụng mặc định của Windows như hôm nay.

Khung Files vẫn là nơi mở tệp trước tiên: bấm một tệp vẫn ra tab xem nhanh.

## Hiện trạng (đọc từ code, bản làm việc `D:\repos\ahworkflow` ngày 16/12/2026)

- **Bấm một tệp trong cây mở một tab xem nhanh** trong khung Files. Tệp đã có tab thì chỉ chuyển sang tab đó (`ahw-app/src/files_model.rs`, `open_file`, `open_ref`).
- **Nút "Mở bằng ứng dụng mặc định" chỉ hiện ở ba trường hợp:** tệp không có xem nhanh (`Body::Other`), tệp nhị phân (`Body::Binary`), ảnh quá lớn (`Body::ImageTooBig`). Tab của tệp chữ, JSON, CSV và ảnh thường không có nút này (`ahw-app/src/files_dock.rs`, `PreviewView`).
- **Loại không có xem nhanh** là các đuôi `dxf`, `dwg`, `pdf`, `exe`, `dll`, `zip`, `7z`, `rar`, `docx`, `xlsx`, `pptx`. Đuôi được đổi sang chữ thường trước khi so (`ahw-core/src/files.rs`, `class_by_name`). Đuôi lạ thì 4 KB đầu quyết định chữ hay nhị phân (`classify`).
- **"Ứng dụng mặc định" là lệnh `explorer <đường dẫn>`** trên Windows. Nút gọi `open_external`, tới `OpenFolder::open_file`, mặc định gọi `open_folder` (`files_model.rs`, `ahw-app/src/tabs.rs`).
- **Mở ra ngoài hỏng thì người dùng không thấy gì:** lỗi chỉ được in ra stderr (`tabs.rs`, `open_folder`, có ghi chú `shortcut`).
- **Menu chuột phải của cây có đúng hai mục:** "Hiện trong thư mục" và "Chép đường dẫn", cho cả tệp và thư mục. Menu vẽ từ danh sách `items()`. Mỗi mục có phạm vi `File`, `Dir` hoặc `Both` (`ahw-app/src/files_menu.rs`). `run_menu` chỉ nhận hai mã đó (`files_model.rs`).
- **Chưa có cài đặt nào về chương trình mở tệp.** `Settings` (`settings.json`) không có trường nào về đuôi tệp. `FilesDockState` (`files-dock.json`) chỉ giữ khung mở hay đóng, tab, chia đôi, gốc, tệp gần đây, độ rộng, phóng to (`ahw-core/src/settings.rs`).
- **Cài đặt chưa có trang cho Files.** Các trang là `Appearance`, `Language`, `Storage`, `Models`, `Actions`, `Assistant`, `Update` và `Plugins` (`ahw-app/src/settings.rs`, `Page`).
- **Khung Files chỉ đọc.** G6b điều 29: việc duy nhất ra ngoài ứng dụng là "Mở bằng ứng dụng mặc định". G6c thêm "Hiện trong thư mục" (mở File Explorer) và "Chép đường dẫn".
- **Liên kết trỏ ra ngoài gốc không mở được** (`files.rs`, `Kind::OutsideLink`, G6b điều 30).
- **Hộp chọn của Windows đã có sẵn** qua `dialogs.rs` và `rfd`, theo G6b `spec.md` mục Hiện trạng. Tệp `dialogs.rs`: chưa kiểm.
- **Tệp kèm trong tab plugin mở thành tab của khung Files**, theo G8 điều 17. Phần mã của việc này: chưa kiểm.

## Phạm vi

### A. Luật mở và trang cài đặt

1. Cài đặt có một chỗ tên "Files" (xem Q3) chứa danh sách luật mở. Mỗi luật có một đuôi tệp và một chương trình.
2. Người dùng thêm một luật bằng cách gõ đuôi tệp và chọn chương trình qua hộp chọn tệp của Windows. Hủy hộp chọn thì không thêm gì.
3. Đuôi tệp được chuẩn hóa khi lưu: bỏ khoảng trắng hai đầu, bỏ dấu chấm đầu, đổi sang chữ thường. Gõ `DXF`, `.dxf` hay ` .Dxf ` đều thành luật cho `dxf`.
4. Đuôi tệp bị từ chối kèm lý do tại ô nhập khi: rỗng sau chuẩn hóa, có dấu cách, có dấu chấm ở giữa, có `\`, `/` hoặc `:`, hoặc dài quá 20 ký tự.
5. Mỗi đuôi tệp có nhiều nhất một luật. Thêm luật cho đuôi đã có thì hỏi thay chương trình của luật đó, không tạo luật thứ hai.
6. Chương trình phải là một tệp `.exe` đang có trên máy, lưu bằng đường dẫn đầy đủ. Tệp không phải `.exe` bị từ chối kèm lý do (xem Q4).
7. Danh sách hiện mỗi luật một dòng: đuôi tệp, tên tệp chương trình, đường dẫn đầy đủ của chương trình (ở `title` khi bị cắt). Mỗi dòng có nút Đổi chương trình và nút Xóa.
8. Xóa một luật: đuôi đó về mở bằng ứng dụng mặc định. Không tệp nào trên đĩa bị đụng tới.
9. Chưa có luật nào: chỗ đó hiện một dòng nói mọi tệp đang mở bằng ứng dụng mặc định của Windows.
10. Luật có chương trình không còn trên đĩa: dòng của nó có dấu báo "không tìm thấy chương trình". Luật không tự bị xóa.
11. Luật mở được nhớ chung cho cả ứng dụng và còn nguyên sau khi tắt mở lại.
12. Thêm, đổi, xóa luật có tác dụng ngay với các tab đang mở, không cần khởi động lại.

### B. Khung Files dùng luật mở

13. Bấm một tệp trong cây vẫn mở tab xem nhanh như hôm nay, dù đuôi của nó có luật hay không (xem Q1).
14. Tab của tệp **có luật**: luôn có một nút "Mở bằng <tên chương trình>", kể cả khi tệp có xem nhanh (chữ, JSON, CSV, ảnh). Tên chương trình là tên tệp `.exe` bỏ đuôi.
15. Tab của tệp **không có luật**: như hôm nay. Nút "Mở bằng ứng dụng mặc định" chỉ hiện ở tệp không có xem nhanh, tệp nhị phân và ảnh quá lớn.
16. Bấm nút ở điều 14: chương trình của luật được chạy với đúng một tham số là đường dẫn đầy đủ của tệp. Ứng dụng không chờ chương trình đó thoát.
17. Tab của tệp có luật, ở ba trường hợp của điều 15, vẫn có thêm nút "Mở bằng ứng dụng mặc định" bên cạnh, để người dùng còn đường mở khi chương trình đã chọn hỏng.
18. So đuôi không phân biệt hoa thường: `BANVE.DXF` và `banve.dxf` cùng dùng luật `dxf`.
19. Chỉ phần sau dấu chấm cuối cùng được so: `a.tar.gz` dùng luật `gz`. Tệp không có dấu chấm, hoặc tên chỉ có dấu chấm ở đầu (`.gitignore`), không khớp luật nào.
20. Menu chuột phải của cây có thêm mục **Mở bằng ứng dụng**, chỉ ở dòng là tệp, đứng trước "Hiện trong thư mục" (xem Q2). Chọn mục này: tệp có luật thì mở bằng chương trình của luật, không có luật thì mở bằng ứng dụng mặc định. Không mở tab.
21. Tệp mở từ nơi khác vào khung Files (nút "Xem trong khung Files" của module, tệp kèm trong tab plugin, danh sách Mở nhanh) hưởng đúng các điều 14 đến 19, vì chúng là tab của khung Files.

### C. Lỗi

22. Chương trình của luật không còn trên đĩa lúc bấm mở: không chạy gì, hiện dòng báo lỗi trong khung nêu tên chương trình và đuôi tệp. Ứng dụng không tự mở bằng chương trình khác (xem Q5).
23. Chương trình có trên đĩa nhưng không khởi chạy được: hiện dòng báo lỗi trong khung kèm lý do của hệ thống. Ứng dụng không sập.
24. Tệp đã bị xóa lúc bấm mở: hiện dòng báo lỗi như mục menu "Hiện trong thư mục" đang làm, không chạy chương trình.
25. Phần cài đặt chứa luật mở bị hỏng hoặc có luật sai dạng: ứng dụng vẫn chạy, luật sai bị bỏ qua, các luật đúng vẫn dùng được, có một dòng cảnh báo trong log của ứng dụng.

### D. Giới hạn an toàn

26. Khung Files vẫn chỉ đọc: không thêm sửa, đổi tên, xóa hay tạo tệp. G6b điều 29 đổi thành: việc ra ngoài ứng dụng gồm mở tệp bằng ứng dụng mặc định, mở tệp bằng chương trình của luật, hiện trong thư mục và chép đường dẫn.
27. Mọi giới hạn của G6b điều 30 giữ nguyên. Liên kết trỏ ra ngoài gốc không mở được bằng bất kỳ đường nào ở trên.
28. Chỉ người dùng thêm, đổi, xóa được luật mở, qua trang cài đặt. Trợ lý AI, Phòng AI, công cụ và plugin không đọc và không đổi được luật mở.
29. Chương trình của luật chỉ chạy khi người dùng bấm nút hoặc chọn mục menu. Không có gì tự mở tệp ra ngoài: mở ứng dụng, khôi phục tab, plugin mở tệp vào khung Files đều chỉ ra tab xem nhanh.

### E. Giao diện và trợ năng

30. Mọi điều khiển mới (ô đuôi tệp, nút chọn chương trình, nút Đổi, nút Xóa, nút mở trên tab, mục menu) có tên truy cập, tới được bằng bàn phím, có vòng focus. Lỗi nhập hiện ngay tại ô và được đọc lên.
31. Hiển thị đúng ở theme sáng, theme tối và cửa sổ rộng 375 px. Đường dẫn dài bị cắt bằng dấu ba chấm, không làm trang cuộn ngang.
32. Mọi chữ mới nằm trong `strings.rs`, tiếng Việt, dùng "module" khi nói về thứ trên canvas.

## Ngoài phạm vi

- Xem DXF, PDF hay loại tệp nào khác ngay trong tab của khung Files.
- Bấm một tệp thì chạy thẳng chương trình ngoài, không qua tab (xem Q1).
- Nhiều chương trình cho một đuôi và menu "Mở bằng…" để chọn giữa chúng.
- Tham số dòng lệnh riêng cho chương trình, mẫu tham số, biến môi trường, thư mục làm việc tùy chọn.
- Luật theo tên tệp, theo thư mục, theo gốc, theo workflow hoặc theo plugin. Chỉ theo đuôi tệp.
- Chương trình là tệp `.bat`, `.cmd`, `.ps1`, `.lnk`, hoặc một ứng dụng Store không có tệp `.exe`.
- Đổi ứng dụng mặc định của Windows cho một đuôi tệp. Luật mở chỉ có tác dụng trong AHWorkflow.
- Gợi ý chương trình từ danh sách ứng dụng đã cài trên máy.
- Plugin khai luật mở hoặc thêm mục vào menu chuột phải (G6c điều 10 vẫn để spec riêng).
- Dùng luật mở ở nơi ngoài khung Files (ví dụ module mở tệp kết quả).
- Nhập, xuất, đồng bộ luật mở giữa các máy.
- macOS và Linux. Ứng dụng hiện chỉ chạy Windows.

## Yêu cầu không chức năng

- N1. Mọi test đã khóa vẫn qua mà không sửa, gồm các test của G6b và G6c (`files_dock.rs`, `files_model.rs`, `files_menu.rs`, FL-15, FL-19, FL-20). Nếu bước Plan thấy một test khóa buộc phải đổi vì điều 20 (thứ tự mục menu trong `g6c_c1`) thì nêu tên test và xin PO duyệt trước, không tự sửa.
- N2. Đường dẫn tệp tới chương trình như một tham số riêng. Không bao giờ ghép vào một chuỗi lệnh và không qua trình thông dịch lệnh. Tên tệp có dấu cách, dấu nháy, `&` hay `%` không đổi được lệnh.
- N3. Mở tệp ra ngoài không làm đứng giao diện, kể cả khi chương trình khởi động chậm.
- N4. Nội dung tệp không được ghi vào nhật ký và không gửi đi đâu, như G6b điều 32.
- N5. Người chưa đặt luật nào thấy khung Files y như trước, trừ mục menu mới ở điều 20.
- N6. Luật mở hỏng không làm mất các cài đặt khác của ứng dụng và không làm mất trạng thái của khung Files.

## Câu hỏi mở (bước 2), kèm đề xuất của AI

- **Q1. Bấm một tệp có luật trong cây thì chuyện gì xảy ra?** Câu của PO có hai vế: "mở bằng file của ahw" và "ưu tiên mở bằng ứng dụng nào".
  - a. Vẫn mở tab xem nhanh. Chương trình của luật chạy khi bấm nút trên tab hoặc chọn mục menu (điều 13, 14, 20).
  - b. Bấm là chạy thẳng chương trình của luật, không mở tab.
  - c. Bấm một lần mở tab, bấm đúp chạy chương trình.
  - Đề xuất: **a**. Lý do: khớp vế "mở bằng file của ahw", không đổi thói quen bấm hiện có, và không có chương trình nào tự bật khi người dùng chỉ đang dò cây. (b) làm mất xem nhanh của CSV, JSON khi người dùng đặt luật cho chúng. Nếu PO muốn `.dxf` bấm là vào CAD ngay thì chọn (b) hoặc (c).

- **Q2. Có thêm mục "Mở bằng ứng dụng" vào menu chuột phải không (điều 20)?**
  - a. Có, cho dòng là tệp, đứng đầu menu.
  - b. Có, nhưng đứng cuối menu, sau "Chép đường dẫn".
  - c. Không. Chỉ có nút trên tab.
  - Đề xuất: **b** nếu `g6c_c1` khóa thứ tự `[SHOW, COPY]` là hai mục đầu và duy nhất cho tệp, **a** nếu PO chấp nhận mở khóa test đó. Lý do: test `g6c_c1_a_file_and_a_folder_both_get_show_and_copy_in_that_order` so danh sách mục của tệp với đúng `[SHOW, COPY]`, nên thêm bất kỳ mục nào cho tệp vào `items()` cũng đụng test này. Cần PO quyết: bỏ mục menu khỏi vòng này (chọn c), hay duyệt đổi test đó ở bước 7.

- **Q3. Luật mở nằm ở đâu trong Cài đặt?**
  - a. Một trang mới "Files" trong danh sách trang Cài đặt.
  - b. Một mục trong trang "Lưu trữ".
  - c. Một nút bánh răng ngay trong khung Files.
  - Đề xuất: **a**. Lý do: dễ tìm, và sau này khung Files có thêm cài đặt thì đã có chỗ. Lưu ý: test trong `ahw-app/src/settings.rs` có kiểm `Page::ALL` (ví dụ trang cuối là Cập nhật). Bước Plan phải đặt trang mới sao cho các test đó vẫn qua.

- **Q4. Chương trình được chọn là loại tệp nào?**
  - a. Chỉ `.exe`.
  - b. `.exe`, `.bat`, `.cmd`.
  - c. Bất kỳ tệp nào, giao cho Windows chạy.
  - Đề xuất: **a**. Lý do: `.bat` và `.cmd` chạy qua trình thông dịch lệnh, nơi tên tệp có ký tự đặc biệt có thể thành lệnh, trái N2. Các chương trình CAD và văn phòng đều có `.exe`.

- **Q5. Chương trình của luật không còn trên đĩa lúc mở?**
  - a. Báo lỗi, không mở gì. Người dùng sửa luật hoặc bấm "Mở bằng ứng dụng mặc định" nếu tab có nút đó (điều 22).
  - b. Báo lỗi rồi tự mở bằng ứng dụng mặc định.
  - c. Tự mở bằng ứng dụng mặc định, không báo.
  - Đề xuất: **a**. Lý do: người dùng đã chọn một chương trình. Âm thầm mở bằng chương trình khác làm họ tưởng luật vẫn đúng. Dòng báo lỗi kèm dấu báo ở trang cài đặt (điều 10) chỉ đúng chỗ cần sửa.

- **Q6. Lỗi khi mở bằng ứng dụng mặc định (không qua luật) có cần hiện cho người dùng không?** Hôm nay lỗi này chỉ in ra stderr.
  - a. Có: sửa luôn trong vòng này, cùng dòng báo với điều 23.
  - b. Không: giữ như hôm nay, chỉ đường mở theo luật mới báo lỗi.
  - Đề xuất: **b**. Lý do: không ai yêu cầu, và `explorer` gần như luôn khởi chạy được dù tệp không mở được, nên báo lỗi ở đây ít giá trị. Ghi lại để PO biết hai đường mở báo lỗi khác nhau.

- **Q7. Đặt luật cho đuôi `exe`, `bat`, `cmd` (mở tệp chạy được bằng một chương trình khác) có cho không?**
  - a. Cho. Luật chỉ là "mở tệp này bằng chương trình kia".
  - b. Không cho.
  - Đề xuất: **a**. Lý do: không thêm rủi ro nào so với ứng dụng mặc định, và cấm thì phải giữ một danh sách đuôi bị cấm.
