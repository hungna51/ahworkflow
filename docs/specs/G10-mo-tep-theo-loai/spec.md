# G10: Mở tệp theo loại bằng ứng dụng đã chọn, cho khung Files (bước 1)

Trạng thái: **PO duyệt bước 1 (Specify) ngày 16/12/2026. Bước 2 (Clarify): PO đã trả lời các câu hỏi và xác nhận các điểm chính ngày 16/12/2026. Tiếp theo: bước 3 (Plan).**

Nguồn: PO yêu cầu trong chat ngày 16/12/2026, nguyên văn: "mở bằng file của ahw. có cài đặt cho từng loại tệp ưu tiên mở bằng ứng dụng nào". G8 `spec.md` mục "Ngoài phạm vi" ghi việc này là tính năng của khung Files, spec riêng, và "Khi có, tệp mở từ tab plugin được hưởng theo".

Trong tài liệu này "đuôi tệp" là phần sau dấu chấm cuối cùng của tên tệp. "Luật mở" là một cặp gồm một đuôi tệp và một chương trình. "Module" là thứ đặt trên canvas, theo G6a.

## Mục tiêu

Người dùng đặt một lần: tệp đuôi nào thì mở bằng chương trình nào (ví dụ `.dxf` mở bằng một chương trình CAD). Từ đó, mọi chỗ khung Files mở tệp ra ngoài ứng dụng đều dùng chương trình đã đặt cho đuôi đó. Đuôi chưa đặt thì mở bằng ứng dụng mặc định của Windows như hôm nay.

Khung Files vẫn là nơi mở tệp trước tiên: bấm một lần vào một tệp vẫn ra tab xem nhanh. Bấm đúp một tệp có luật thì chạy chương trình của luật.

## Hiện trạng (đọc từ code, bản làm việc `D:\repos\ahworkflow` ngày 16/12/2026)

- **Bấm một tệp trong cây mở một tab xem nhanh** trong khung Files. Tệp đã có tab thì chỉ chuyển sang tab đó (`ahw-app/src/files_model.rs`, `open_file`, `open_ref`).
- **Dòng trong cây chỉ có xử lý bấm một lần.** Mỗi dòng là một nút có `onclick`: tệp thì gọi `open_file`, thư mục thì đổi mở hoặc đóng. `files_dock.rs` không có xử lý bấm đúp nào (`tree_row`). Suy từ mã, chưa chạy thử: bấm đúp hôm nay là hai lần bấm, nên tệp mở tab rồi chọn lại đúng tab đó, thư mục đổi mở hoặc đóng hai lần.
- **Enter trên dòng tệp mở tab xem nhanh, trên dòng thư mục đổi mở hoặc đóng** (`files_dock.rs`, `on_key`). Test khóa FL-19 giữ hành vi này. Cây chỉ nhận tám phím: bốn mũi tên, Home, End, Enter, Esc (`TreeKey`). Bộ xử lý phím của cây không xét Ctrl, Shift, Alt, nên hôm nay Ctrl+Enter làm y như Enter. Menu chuột phải mở bằng phím ContextMenu hoặc Shift+F10.
- **Dòng liên kết trỏ ra ngoài gốc không phải nút:** nó là một dòng chữ, không có xử lý bấm, phím hay menu (`tree_row`, `Kind::OutsideLink`).
- **Nút "Mở bằng ứng dụng mặc định" chỉ hiện ở ba trường hợp:** tệp không có xem nhanh (`Body::Other`), tệp nhị phân (`Body::Binary`), ảnh quá lớn (`Body::ImageTooBig`). Tab của tệp chữ, JSON, CSV và ảnh thường không có nút này (`ahw-app/src/files_dock.rs`, `PreviewView`).
- **Loại không có xem nhanh** là các đuôi `dxf`, `dwg`, `pdf`, `exe`, `dll`, `zip`, `7z`, `rar`, `docx`, `xlsx`, `pptx`. Đuôi được đổi sang chữ thường trước khi so (`ahw-core/src/files.rs`, `class_by_name`). Đuôi lạ thì 4 KB đầu quyết định chữ hay nhị phân (`classify`).
- **"Ứng dụng mặc định" là lệnh `explorer <đường dẫn>`** trên Windows. Nút gọi `open_external`, tới `OpenFolder::open_file`, mặc định gọi `open_folder` (`files_model.rs`, `ahw-app/src/tabs.rs`).
- **Mở ra ngoài hỏng thì người dùng không thấy gì:** lỗi chỉ được in ra stderr (`tabs.rs`, `open_folder`, có ghi chú `shortcut`).
- **Menu chuột phải của cây có đúng hai mục:** "Hiện trong thư mục" và "Chép đường dẫn", cho cả tệp và thư mục. Menu vẽ từ danh sách `items()`. Mỗi mục có phạm vi `File`, `Dir` hoặc `Both` (`ahw-app/src/files_menu.rs`). `run_menu` chỉ nhận hai mã đó (`files_model.rs`). Ba test khóa giữ đúng hai mục này cho tệp: `g6c_c1` và `g6c_c2` (`files_menu.rs`), `g6c_c8` (`files_dock.rs`, đếm đúng 2 `menuitem` trong menu của `note.txt`).
- **Chưa có cài đặt nào về chương trình mở tệp.** `Settings` (`settings.json`) không có trường nào về đuôi tệp. `FilesDockState` (`files-dock.json`) chỉ giữ khung mở hay đóng, tab, chia đôi, gốc, tệp gần đây, độ rộng, phóng to (`ahw-core/src/settings.rs`).
- **Cài đặt chưa có trang cho Files.** Các trang là `Appearance`, `Language`, `Storage`, `Models`, `Actions`, `Assistant`, `Update` và `Plugins` (`ahw-app/src/settings.rs`, `Page`).
- **Khung Files chỉ đọc.** G6b điều 29: việc duy nhất ra ngoài ứng dụng là "Mở bằng ứng dụng mặc định". G6c thêm "Hiện trong thư mục" (mở File Explorer) và "Chép đường dẫn".
- **Liên kết trỏ ra ngoài gốc không mở được** (`files.rs`, `Kind::OutsideLink`, G6b điều 30).
- **Hộp chọn của Windows đã có sẵn** qua `dialogs.rs` và `rfd`, theo G6b `spec.md` mục Hiện trạng. Tệp `dialogs.rs`: chưa kiểm.
- **Tệp kèm trong tab plugin mở thành tab của khung Files**, theo G8 điều 17. Phần mã của việc này: chưa kiểm.

## Phạm vi

### A. Luật mở và trang cài đặt

1. Cài đặt có một trang mới tên "Files" trong danh sách trang (đã chốt Q3) chứa danh sách luật mở. Mỗi luật có một đuôi tệp và một chương trình.
2. Người dùng thêm một luật bằng cách gõ đuôi tệp và chọn chương trình qua hộp chọn tệp của Windows. Hủy hộp chọn thì không thêm gì.
3. Đuôi tệp được chuẩn hóa khi lưu: bỏ khoảng trắng hai đầu, bỏ dấu chấm đầu, đổi sang chữ thường. Gõ `DXF`, `.dxf` hay ` .Dxf ` đều thành luật cho `dxf`.
4. Đuôi tệp bị từ chối kèm lý do tại ô nhập khi: rỗng sau chuẩn hóa, có dấu cách, có dấu chấm ở giữa, có `\`, `/` hoặc `:`, hoặc dài quá 20 ký tự.
5. Mỗi đuôi tệp có nhiều nhất một luật. Thêm luật cho đuôi đã có thì hỏi thay chương trình của luật đó, không tạo luật thứ hai.
6. Chương trình phải là một tệp `.exe` đang có trên máy, lưu bằng đường dẫn đầy đủ. Tệp không phải `.exe` bị từ chối kèm lý do (đã chốt Q4).
7. Danh sách hiện mỗi luật một dòng: đuôi tệp, tên tệp chương trình, đường dẫn đầy đủ của chương trình (ở `title` khi bị cắt). Mỗi dòng có nút Đổi chương trình và nút Xóa.
8. Xóa một luật: đuôi đó về mở bằng ứng dụng mặc định. Không tệp nào trên đĩa bị đụng tới.
9. Chưa có luật nào: chỗ đó hiện một dòng nói mọi tệp đang mở bằng ứng dụng mặc định của Windows.
10. Luật có chương trình không còn trên đĩa: dòng của nó có dấu báo "không tìm thấy chương trình". Luật không tự bị xóa.
11. Luật mở được nhớ chung cho cả ứng dụng và còn nguyên sau khi tắt mở lại.
12. Thêm, đổi, xóa luật có tác dụng ngay với các tab đang mở, không cần khởi động lại.

### B. Khung Files dùng luật mở

13. Bấm một lần vào một tệp trong cây vẫn mở tab xem nhanh như hôm nay, dù đuôi của nó có luật hay không. Bấm một lần không bao giờ chạy chương trình nào. Bấm đúp thì theo mục F (đã chốt Q1).
14. Tab của tệp **có luật**: luôn có một nút "Mở bằng <tên chương trình>", kể cả khi tệp có xem nhanh (chữ, JSON, CSV, ảnh). Tên chương trình là tên tệp `.exe` bỏ đuôi.
15. Tab của tệp **không có luật**: như hôm nay. Nút "Mở bằng ứng dụng mặc định" chỉ hiện ở tệp không có xem nhanh, tệp nhị phân và ảnh quá lớn.
16. Bấm nút ở điều 14, hoặc bấm đúp theo điều 33: chương trình của luật được chạy với đúng một tham số là đường dẫn đầy đủ của tệp. Ứng dụng không chờ chương trình đó thoát.
17. Tab của tệp có luật, ở ba trường hợp của điều 15, vẫn có thêm nút "Mở bằng ứng dụng mặc định" bên cạnh, để người dùng còn đường mở khi chương trình đã chọn hỏng.
18. So đuôi không phân biệt hoa thường: `BANVE.DXF` và `banve.dxf` cùng dùng luật `dxf`.
19. Chỉ phần sau dấu chấm cuối cùng được so: `a.tar.gz` dùng luật `gz`. Tệp không có dấu chấm, hoặc tên chỉ có dấu chấm ở đầu (`.gitignore`), không khớp luật nào.
20. Menu chuột phải của cây có thêm mục **Mở bằng ứng dụng**, chỉ ở dòng là tệp, đứng cuối menu, sau "Chép đường dẫn" (đã chốt Q2). Menu của tệp có đúng ba mục theo thứ tự: "Hiện trong thư mục", "Chép đường dẫn", "Mở bằng ứng dụng". Menu của thư mục vẫn có đúng hai mục như hôm nay. Chọn mục này: tệp có luật thì mở bằng chương trình của luật, không có luật thì mở bằng ứng dụng mặc định. Không mở tab.
21. Tệp mở từ nơi khác vào khung Files (nút "Xem trong khung Files" của module, tệp kèm trong tab plugin, danh sách Mở nhanh) hưởng đúng các điều 14 đến 19, vì chúng là tab của khung Files.

### C. Lỗi

22. Chương trình của luật không còn trên đĩa lúc mở (bấm nút, chọn mục menu, bấm đúp hoặc phím ở điều 38): không chạy gì, hiện dòng báo lỗi trong khung nêu tên chương trình và đuôi tệp. Ứng dụng không tự mở bằng chương trình khác (đã chốt Q5).
23. Chương trình có trên đĩa nhưng không khởi chạy được: hiện dòng báo lỗi trong khung kèm lý do của hệ thống. Ứng dụng không sập.
24. Tệp đã bị xóa lúc bấm mở: hiện dòng báo lỗi như mục menu "Hiện trong thư mục" đang làm, không chạy chương trình.
25. Phần cài đặt chứa luật mở bị hỏng hoặc có luật sai dạng: ứng dụng vẫn chạy, luật sai bị bỏ qua, các luật đúng vẫn dùng được, có một dòng cảnh báo trong log của ứng dụng.

### D. Giới hạn an toàn

26. Khung Files vẫn chỉ đọc: không thêm sửa, đổi tên, xóa hay tạo tệp. G6b điều 29 đổi thành: việc ra ngoài ứng dụng gồm mở tệp bằng ứng dụng mặc định, mở tệp bằng chương trình của luật, hiện trong thư mục và chép đường dẫn.
27. Mọi giới hạn của G6b điều 30 giữ nguyên. Liên kết trỏ ra ngoài gốc không mở được bằng bất kỳ đường nào ở trên.
28. Chỉ người dùng thêm, đổi, xóa được luật mở, qua trang cài đặt. Trợ lý AI, Phòng AI, công cụ và plugin không đọc và không đổi được luật mở.
29. Chương trình của luật chỉ chạy khi người dùng làm một trong bốn việc: bấm nút trên tab (điều 14), chọn mục menu (điều 20), bấm đúp dòng tệp trong cây (điều 33), nhấn phím ở điều 38. Bấm một lần, di chuột, đưa focus tới dòng hay nhấn Enter không chạy chương trình. Không có gì tự mở tệp ra ngoài: mở ứng dụng, khôi phục tab, plugin mở tệp vào khung Files đều chỉ ra tab xem nhanh.

### E. Giao diện và trợ năng

30. Mọi điều khiển mới (ô đuôi tệp, nút chọn chương trình, nút Đổi, nút Xóa, nút mở trên tab, mục menu) có tên truy cập, tới được bằng bàn phím, có vòng focus. Lỗi nhập hiện ngay tại ô và được đọc lên. Việc bấm đúp làm được thì bàn phím cũng làm được (điều 38).
31. Hiển thị đúng ở theme sáng, theme tối và cửa sổ rộng 375 px. Đường dẫn dài bị cắt bằng dấu ba chấm, không làm trang cuộn ngang.
32. Mọi chữ mới nằm trong `strings.rs`, tiếng Việt, dùng "module" khi nói về thứ trên canvas.

### F. Bấm đúp trong cây (thêm ở bước 2, theo Q1)

33. Bấm đúp một dòng tệp **có luật** trong cây: chương trình của luật chạy với tệp đó, đúng như điều 16. Một lần bấm đúp chạy chương trình đúng một lần.
34. Lần bấm đầu của một lần bấm đúp vẫn là một lần bấm theo điều 13. Vì vậy sau khi bấm đúp một tệp có luật, tab xem nhanh của tệp đó đang mở và đang được chọn, và chương trình đã chạy một lần.
35. Bấm đúp không mở tab thứ hai. Tệp chưa có tab thì có đúng một tab mới. Tệp đã có tab thì số tab không đổi, tab đó được chọn.
36. Bấm đúp một dòng tệp **không có luật**: như bấm một lần. Tab mở hoặc được chọn. Không chương trình nào chạy, kể cả ứng dụng mặc định của Windows.
37. Bấm đúp một dòng thư mục: giữ nguyên hành vi hôm nay, G10 không thêm gì cho thư mục. Bấm đúp một dòng liên kết trỏ ra ngoài gốc: không làm gì, như hôm nay (điều 27).
38. Bàn phím: **Ctrl+Enter** trên một dòng tệp làm đúng việc của bấm đúp (điều 33 đến 36). Enter giữ nguyên như hôm nay: tệp thì mở tab, thư mục thì đổi mở hoặc đóng. Ctrl+Enter trên dòng thư mục làm như Enter.
39. Lỗi khi mở bằng bấm đúp hoặc Ctrl+Enter theo điều 22, 23 và 24. Tab xem nhanh đã mở ở điều 34 vẫn ở lại khi chương trình không chạy được.
40. Bấm đúp chỉ có nghĩa mới ở dòng tệp trong cây. Ở dải tab, danh sách Mở nhanh, danh sách tệp gần đây và trang cài đặt, bấm đúp như hôm nay.

### G. Điều khác chốt ở bước 2

41. Không có danh sách đuôi bị cấm. Đặt luật cho đuôi `exe`, `bat`, `cmd` được như mọi đuôi khác, miễn qua điều 4 (đã chốt Q7). Chương trình của luật vẫn phải là tệp `.exe` (điều 6).
42. Lỗi khi mở bằng ứng dụng mặc định (không qua luật) giữ như hôm nay: không hiện cho người dùng (đã chốt Q6). Chỉ đường mở theo luật báo lỗi theo điều 22 và 23. Điều 24 vẫn đúng cho mục menu ở điều 20.

## Ngoài phạm vi

- Xem DXF, PDF hay loại tệp nào khác ngay trong tab của khung Files.
- Bấm một lần vào một tệp thì chạy thẳng chương trình ngoài. Chương trình chỉ chạy theo điều 29.
- Bấm đúp mà không mở tab xem nhanh, và việc chờ xem có lần bấm thứ hai rồi mới mở tab.
- Bấm đúp tệp không có luật thì mở bằng ứng dụng mặc định (điều 36).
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

- N1. Test khóa `g6c_c1_a_file_and_a_folder_both_get_show_and_copy_in_that_order` (`files_menu.rs`) sẽ được sửa ở bước 7 của G10, với sự cho phép của PO ngày 16/12/2026 (Q2). Chỉ sửa phần danh sách mục của tệp cho khớp điều 20. Phần của thư mục và phần kiểm chữ giữ nguyên. Mọi test đã khóa khác giữ nguyên và vẫn phải qua mà không sửa, gồm các test của G6b và G6c (`files_dock.rs`, `files_model.rs`, `files_menu.rs`, FL-15, FL-19, FL-20). FL-19 khóa Enter, nên điều 38 không đổi Enter.
- N1a. Đọc mã cho thấy điều 20 còn đụng hai test khóa mà PO **chưa** cho phép sửa. `g6c_c8_the_menu_is_at_the_pointer_with_two_named_items` (`files_dock.rs`) đếm đúng 2 `menuitem` trong menu của một tệp, nên chắc chắn hỏng khi tệp có ba mục. `g6c_c2_an_item_added_to_the_list_shows_only_where_it_applies` (`files_menu.rs`) so menu của tệp với `[SHOW, COPY, "plugin.y"]`, nên hỏng nếu mục mới nằm trong `items()`. Không tự sửa hai test này. PO quyết ở bước 3 (xem mục "Điểm AI tự điền").
- N2. Đường dẫn tệp tới chương trình như một tham số riêng. Không bao giờ ghép vào một chuỗi lệnh và không qua trình thông dịch lệnh. Tên tệp có dấu cách, dấu nháy, `&` hay `%` không đổi được lệnh.
- N3. Mở tệp ra ngoài không làm đứng giao diện, kể cả khi chương trình khởi động chậm.
- N4. Nội dung tệp không được ghi vào nhật ký và không gửi đi đâu, như G6b điều 32.
- N5. Người chưa đặt luật nào thấy khung Files y như trước, trừ mục menu mới ở điều 20. Bấm đúp và Ctrl+Enter với họ không đổi gì (điều 36).
- N6. Luật mở hỏng không làm mất các cài đặt khác của ứng dụng và không làm mất trạng thái của khung Files.

## Đã chốt với PO (bước 2, 16/12/2026)

- **Q1. Bấm một tệp có luật trong cây thì sao?** PO chọn **c**: bấm một lần mở tab xem nhanh, bấm đúp chạy chương trình của luật. PO chọn khác đề xuất của AI (AI đề xuất a). Ghi ở điều 13, 16, 29 và mục F.
- **Q2. Có thêm mục "Mở bằng ứng dụng" vào menu chuột phải không?** PO chọn **thêm**, chỉ cho tệp, đứng cuối menu, sau "Chép đường dẫn". PO cho phép sửa test khóa `g6c_c1_a_file_and_a_folder_both_get_show_and_copy_in_that_order` ở bước 7 của G10. PO chọn khác đề xuất của AI (AI đề xuất: đứng cuối nếu giữ test khóa, đứng đầu nếu mở khóa test; PO chọn đứng cuối và mở khóa test). Ghi ở điều 20, N1.
- **Q3. Luật mở nằm ở đâu trong Cài đặt?** PO chọn **a**: một trang mới "Files" trong danh sách trang Cài đặt. Ghi ở điều 1.
- **Q4. Chương trình được chọn là loại tệp nào?** PO chọn **a**: chỉ `.exe`. Ghi ở điều 6.
- **Q5. Chương trình của luật không còn trên đĩa lúc mở?** PO chọn **a**: báo lỗi, không tự mở bằng ứng dụng khác. Ghi ở điều 22.
- **Q6. Lỗi khi mở bằng ứng dụng mặc định có hiện cho người dùng không?** PO chọn **b**: giữ như hôm nay, không hiện. Ghi ở điều 42.
- **Q7. Có cho đặt luật với đuôi `exe`, `bat`, `cmd` không?** PO chọn **a**: cho. Ghi ở điều 41.

## Điểm AI tự điền, cần PO xác nhận ở bước 3

**PO xác nhận ngày 16/12/2026:** nhận P1, P2, P3. Về P5: PO cho phép sửa cả ba test đã khóa `g6c_c1`, `g6c_c2`, `g6c_c8` ở bước 7 của G10, chỉ phần đếm và so các mục menu của tệp (từ hai thành ba mục); không đổi gì khác của ba test đó. P4 và P6 chưa hỏi PO, để bước 3.

PO chưa nói tới các điểm dưới đây. AI điền để spec kiểm được. Điểm nào PO không đồng ý thì sửa điều tương ứng trước khi sang bước 4.

- **P1. Bấm đúp tệp không có luật: như bấm một lần** (điều 36). Lý do: Q1 chỉ nói "chạy chương trình của luật". Tự mở bằng ứng dụng mặc định là hành vi PO không yêu cầu, và lỗi của đường đó không hiện cho người dùng (Q6).
- **P2. Bấm đúp vẫn mở tab xem nhanh** (điều 34, 35). Lý do: lần bấm đầu đã là một lần bấm, đúng với cách cây xử lý bấm hôm nay. Muốn bấm đúp không mở tab thì phải cho bấm một lần chờ một nhịp, làm mọi lần bấm chậm đi.
- **P3. Bàn phím tương đương của bấm đúp là Ctrl+Enter** (điều 38). Lý do: Enter bị test khóa FL-19 giữ cho việc mở tab. Hôm nay Ctrl+Enter làm y như Enter, nên đổi nó không lấy mất việc gì. Lựa chọn khác nếu PO không muốn phím mới: bỏ điều 38, bàn phím đi qua menu (Shift+F10 rồi "Mở bằng ứng dụng") và nút trên tab.
- **P4. Bấm đúp thư mục và dòng liên kết ngoài gốc không đổi** (điều 37). Bấm đúp ở nơi ngoài cây không có nghĩa mới (điều 40).
- **P5. Hai test khóa nữa bị điều 20 đụng: `g6c_c8` và `g6c_c2`** (N1a). PO mới cho phép sửa `g6c_c1`. Cần PO chọn một trong hai: cho phép sửa thêm `g6c_c8` (đổi số mục từ 2 thành 3) và, nếu bước 3 đặt mục mới trong `items()`, cả `g6c_c2`; hoặc bỏ mục menu khỏi G10. AI không thấy cách nào thêm mục thứ ba cho tệp mà `g6c_c8` vẫn qua.
- **P6. Trang "Files" và test của trang Cài đặt** (điều 1). Test `e05_language_page_sits_second_with_zone_box_manual_box_and_no_language_or_unit` so toàn bộ nhãn của `Page::ALL` với đúng 7 nhãn, và một test khác đòi trang cuối của `Page::ALL` là Cập nhật (`ahw-app/src/settings.rs`). Thêm trang "Files" vào `Page::ALL` sẽ làm `e05` hỏng. Bước 3 phải đặt trang mới ngoài `Page::ALL`, như trang Plugins đang làm, hoặc xin PO cho sửa. Hai test này có thuộc bộ test đã khóa hay không: chưa kiểm.
