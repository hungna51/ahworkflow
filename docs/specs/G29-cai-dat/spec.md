# G29: Cài đặt bố trí mới

Ngày: 28/12/2026.
Trạng thái: **PO đã chốt mẫu** [mau-cai-dat.html](mau-cai-dat.html) và bảo làm ngày 28/12/2026. Spec này chỉ ghi lại mẫu. Chỗ mẫu không vẽ thì giữ cách app đang làm, ghi ở mục 8.

## 1. Kết quả cần có

Người dùng tìm được một cài đặt trong vài giây: menu chia nhóm, tìm không cần gõ dấu, mỗi hàng một dạng thống nhất, đổi là lưu ngay và hoàn tác được. Cài đặt cũ vẫn đọc được sau khi cập nhật.

## 2. Khung trang

1. Cài đặt phủ hết phần cửa sổ dưới thanh tiêu đề: menu bên trái, nội dung bên phải, cột nội dung rộng tối đa 720px.
2. Menu có 4 nhóm:

| Nhóm | Trang |
|---|---|
| Ứng dụng | Chung, Tệp và lưu trữ, Nhật ký thao tác |
| AI | Trợ lý, Model và API, Skill và công cụ |
| Kho và đơn hàng | (chừa chỗ: Các kho, G30), Tự nhận đơn |
| Plugin | Quản lý plugin, rồi một trang cho mỗi plugin có cài đặt |

3. Biểu tượng trang Chung là bánh răng đang dùng ở thanh trái. Trang "Tự nhận đơn" ghi "Bật" hoặc "Tắt" ở cuối dòng menu.
4. Tên trang và nút X đứng yên khi cuộn, dưới tên trang có một vạch mảnh. X hoặc Esc thì đóng. Đang mở hộp hỏi lại thì Esc chỉ đóng hộp đó. Đang ở ô tìm thì Esc không đóng Cài đặt.
5. Ô "Tìm cài đặt" ở đầu menu: tìm theo tên hàng, mô tả, tên trang; không phân biệt hoa thường và dấu. Bấm kết quả thì mở đúng trang, đúng hàng, hàng đó sáng lên chốc lát. Ctrl+F đưa con trỏ vào ô tìm.
6. Đổi xong hiện "Đã lưu" kèm nút **Hoàn tác** ở đáy, 6 giây. Hoàn tác xong hiện "Đã hoàn tác". Khóa bí mật thì không có Hoàn tác.
7. Dưới 700px: mở ra thấy menu; bấm một trang thì trang chiếm cả khung, có nút lùi "Cài đặt". Không trang nào cuộn ngang ở 375px.

## 3. Nhóm Ứng dụng

**Chung**
8. Giao diện: nút Sáng tối và bộ chọn Màu nhấn, kiểu như app đang có, đặt cạnh nhau. Bỏ "Hiện lưới canvas"; lưới luôn hiện.
9. Ngôn ngữ và định dạng: Múi giờ (Theo máy, UTC, UTC+07:00, UTC+09:00, Tự nhập) kèm dòng "Bây giờ: …"; chọn Tự nhập thì hiện ô Lệch múi giờ; Định dạng ngày.
10. Phiên bản: dòng "AHWorkflow <số bản>" kèm trạng thái và nút Kiểm tra ngay; có bản mới thì có nút Cập nhật như đang có; công tắc Tự kiểm tra bản mới.

**Tệp và lưu trữ**
11. Thư mục dữ liệu kèm nút Mở thư mục.
12. "Dọn job cũ" gộp thời hạn giữ và nút dọn: Giữ tất cả, Cũ hơn 7, 30, 90 ngày. Chọn số ngày thì có nút Dọn ngay, hỏi lại trước khi chuyển vào Thùng rác. App không tự dọn.
13. Mở tệp bằng chương trình khác: danh sách đuôi, nút Đổi, Xóa, ô thêm đuôi mới.

**Nhật ký thao tác**
14. Lọc theo người và ngày; bảng Thời gian, Ai làm, Lệnh, Đối tượng, Tóm tắt. Màn hình hẹp thì mỗi việc xếp dọc.

## 4. Nhóm AI

**Trợ lý**
15. Trả lời: Ngôn ngữ trả lời, Số bước tối đa mỗi lượt (1 tới 50). Bỏ hàng Model (chọn ngay trong bảng Trợ lý) và bỏ "Hiện nút Trợ lý" (nút luôn hiện).
16. Claude Code trên máy này: trạng thái và nút Kiểm lại.
17. Giữ ấm hội thoại: Số chat Claude Code cùng lúc (0 tới 10), Giữ chat Claude Code tối đa (giờ) (1 tới 24), Số hội thoại của module AI cùng lúc (từ 1).
18. Chừa chỗ cho G31: "Số lượt tối đa khi làm tới khi đạt" trong phần Trả lời, và phần "Rút kinh nghiệm" ngay sau đó.

**Model và API**
19. "Model đã thêm": mọi model của mọi nhà cung cấp, mỗi model một dòng gồm tên, nhà cung cấp, trạng thái khóa. Mở ra có Tên hiển thị, Mã model, Khóa API (Hiện, Xóa khóa hoặc ô nhập và Lưu khóa), Nâng cao, Thử kết nối, Xóa model.
20. Nút Thêm model.
21. "CLI AI trên máy": Claude Code, Codex, Antigravity, đã cài hay chưa; nút Quét lại.

**Skill và công cụ**
22. Skill đang có thật trong thư mục skill: tên, mô tả lấy trong SKILL.md, công tắc; nút Mở thư mục.
23. Quyền của từng công cụ: mô tả trước, tên kỹ thuật chữ nhỏ bên dưới; ô tìm và ô lọc theo mức. Công cụ khóa mức ghi "Luôn hỏi trước", không có ô chọn.

## 5. Tự nhận đơn

24. Đủ các phần của mẫu: công tắc tự nhận (hỏi lại khi bật) và giữ ấm đơn đang chờ; Quyền theo độ khó; Người được giao việc cho AI; Trạng thái và người phụ trách; Thư mục AI được dùng; Lệnh nhanh trên Teams. Trang này tách khỏi trang Trợ lý.

## 6. Nhóm Plugin

25. Quản lý plugin: danh sách, mỗi plugin có Cài đặt (nếu có trang), Gỡ, công tắc bật; nút "Cài plugin…"; câu nhắc chỉ cài plugin tin cậy.
26. Trang của plugin chia phần và gập được theo khai báo của plugin. Tên trang là tên plugin, không có chữ "Plugin:" ở trước. Tên hiện: Teams OHTA, Làm đơn OHTA, Kho OHTA.
27. Plugin khai cách hiện một ô trong `plugin.toml` bằng khóa `view` của `[[setting]]`, đều không bắt buộc: `group` (tên phần), `sub` (tên phần con), `wide` (chiếm cả dòng), `hint` (chữ mờ trong ô), `number`, `options` (danh sách giá trị và chữ hiện), `switch` (giá trị khi bật và khi tắt), `hide_when` (ẩn khi ô khác đang bật), `show_when` (chỉ hiện khi ô khác đang bật). Một phần gập được thì khai `[[setting_group]]` với `title`, `note`, `fold`. Kiểu dữ liệu của ô **không đổi**, nên giá trị cũ giữ nguyên và AHW bản cũ vẫn đọc được `plugin.toml` mới.
28. Bí mật chỉ hiện "Đã lưu trong Windows" và nút Xóa khóa; xóa thì hỏi lại.

## 7. Trợ lý làm việc này bằng gì

| Việc người dùng làm được | Công cụ của Trợ lý |
|---|---|
| Đổi các mục ở Chung, Tệp và lưu trữ, Trợ lý | `settings_get`, `settings_set`; hoàn tác bằng `undo_change` |
| Mở một trang Cài đặt | `open_page` với tên trang mới; tên cũ vẫn mở đúng trang |
| Dọn job cũ, kiểm bản mới, đọc nhật ký | `purge`, `app_update`, `read_log` |
| Thêm, sửa, xóa, thử model; đặt, xóa khóa | `model_save`, `model_remove`, `model_test`, `set_key`, `delete_key` |
| Bật tắt, cài, gỡ plugin; đổi cài đặt plugin | `set_plugin_enabled`, `install_plugin`, `remove_plugin`, `settings_set` |
| Xem khóa đã lưu | Chỉ người dùng: thông tin đăng nhập |
| Đổi quyền công cụ, mọi mục ở Tự nhận đơn | Chỉ người dùng: Trợ lý không tự nới quyền cho mình |
| Tìm cài đặt | Không cần công cụ: `settings_get` đã trả đủ tên và trang |

Hai mục "Hiện lưới" và "Dùng bảng trợ lý" không còn trên trang nên cũng bỏ khỏi `settings_get`, `settings_set`.

## 8. Chỗ mẫu không vẽ, giữ cách app đang làm

- **Model, phần Nâng cao:** đủ các ô như trang cũ: địa chỉ kết nối, biến khóa, thử lại, cửa sổ ngữ cảnh, token ra, kiểu đầu vào, mức suy luận, giá, giá cache, song song.
- **Thêm model:** vẫn chọn nhà cung cấp, nhập khóa, chọn model trong danh sách hoặc tự gõ mã.
- **Khóa theo nhà cung cấp:** lưu hoặc xóa khóa áp cho mọi model cùng nhà cung cấp như hiện nay; riêng nhóm Tùy chỉnh áp cho từng model.
- **Nhật ký:** giữ nút "Hoàn tác việc này".
- **Luật mở tệp:** thêm đuôi đã có thì hỏi đổi chương trình, báo khi không thấy chương trình.
- **Người được giao việc:** phải Tìm rồi mới Thêm, vì cần đúng tài khoản Teams.
- **Plugin có tiến trình nghe, và tab plugin đặt trong trang cài đặt** (Tài khoản, Thiết lập của Teams): giữ nguyên, nằm dưới các hàng.
- **Skill quá 20 KB, plugin lỗi:** vẫn báo như cũ.
- Tắt "Hiện lưới" hay "Hiện nút Trợ lý" từ trước: giá trị cũ còn trong tệp nhưng app không dùng, nên không ai mất nút.

## 9. Không làm ở đây

- Trang "Các kho", nút "Mở Các kho", bỏ "Tên của bạn", người sửa kho lấy từ tài khoản Main: G30.
- Phần chạy và ô cài đặt của Rút kinh nghiệm, Làm tới khi đạt: G31.
- Skill `ahw-*` mới: G30 đợt 3.

## 10. Nghiệm thu

- Mọi hàng ở mục 3 tới 6 có trong app, đổi được, đóng mở lại vẫn còn.
- `settings.json`, `assistant/settings.json`, `donai/settings.json`, `models.json` của bản cũ đọc được, không mất mục nào.
- Tìm "mui gio" ra Múi giờ và mở đúng hàng.
- Tên trang và nút X không dịch khi cuộn; Esc đóng; Esc khi có hộp hỏi chỉ đóng hộp.
- Nền sáng, nền tối, khung 375px: không cuộn ngang, có ảnh chụp.
