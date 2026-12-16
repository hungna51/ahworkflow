# G9: Cài đè một plugin đã có, giữ cài đặt (bước 1)

Trạng thái: **bước 1 (Specify), nháp của AI, chờ PO duyệt.**

Nguồn: G8 `spec.md` mục "Ngoài phạm vi" ghi "Cài đè một plugin đã có và giữ cài đặt (KH7 của plugin Teams): spec riêng". Nhu cầu: hôm nay muốn lên bản mới của một plugin thì phải gỡ rồi cài lại, mất `settings.json` và khóa bí mật.

Trong tài liệu này "module" là thứ đặt trên canvas (trong code là `block`), theo G6a. "Bản cũ" là plugin đang cài. "Bản mới" là thư mục hoặc tệp `.zip` người dùng đưa vào. "Cài đè" là thay bản cũ bằng bản mới dưới cùng một tên thư mục.

## Mục tiêu

Người dùng lên bản mới của một plugin bằng một thao tác:

- cài đặt thường và khóa bí mật của plugin **còn nguyên**;
- trạng thái bật hoặc tắt của plugin còn nguyên;
- workflow đang dùng module của plugin **không phải sửa** và chạy được với bản mới;
- bản mới hỏng thì bản cũ còn nguyên và vẫn chạy.

Cài một plugin chưa có vẫn như hôm nay.

## Hiện trạng (đọc từ code, bản làm việc `D:\repos\ahworkflow` ngày 16/12/2026)

- **Trùng tên thư mục thì từ chối.** `install_from` và `preview_from` trả `InstallError::Exists` khi `plugins/<tên>` đã có (`ahw-core/src/plugins.rs`). Trang Plugin gọi `preview_dir` hoặc `preview_zip` trước, nên lỗi hiện ngay khi bấm Cài, chưa tới thẻ xác nhận (`ahw-app/src/plugins_page.rs`, `begin_install`).
- **Test đã khóa hành vi từ chối:** `pl09_folder_names_are_a_to_z_digits_dash_underscore_and_never_overwrite` trong `ahw-core/tests/pl06_install.rs` gọi `install_dir` lần hai cùng tên và đòi `InstallError::Exists`, `plugin.toml` cũ không đổi. `g5b-tests.md` ghi PL-25 (`pl25_cli.rs`) kiểm "cùng lỗi trùng tên" ở dòng lệnh, và PL-19 kiểm trang Plugin "trùng tên hiện lỗi nêu tên trùng". Nội dung hai test đó: chưa kiểm.
- **Tên của plugin là tên thư mục đích.** Với thư mục là tên thư mục nguồn, với `.zip` là tên tệp bỏ đuôi, đổi thành chữ thường, dấu cách thành `-`, chỉ nhận `a-z 0-9 - _` (`plugins.rs`, `dest_name`, `with_unpacked`). Hai tệp `.zip` khác tên của cùng một plugin thành hai plugin khác nhau.
- **Cài đặt thường nằm trong thư mục plugin:** `plugins/<tên>/settings.json` (`ahw-core/src/plugin_settings.rs`, `FILE`). Tệp này cũng giữ trần số job của plugin dưới khóa `ahw.max_in_flight` (`CEILING_KEY`).
- **Khóa bí mật nằm ở kho khóa** với tên `plugin:<tên>:<khóa>`, không nằm trong tệp (`plugin_settings.rs`, `secret_name`).
- **Gỡ xóa cả ba thứ:** `remove` hủy đăng ký, đưa cả thư mục (gồm `settings.json`) cho `Remover`, xóa từng khóa bí mật mà plugin khai, và bỏ tên plugin khỏi `plugins.json` (`plugins.rs`). Dòng lệnh dùng `TrashRemover`, tức Thùng rác (`ahw-core/src/bin/ahw.rs`).
- **Gỡ chỉ xóa khóa bí mật đang được khai.** Danh sách khóa cần xóa lấy từ `info.settings` của bản đang nạp (`plugins.rs`, `remove`).
- **Plugin đang lỗi (không nạp được) không gỡ được bằng `remove`:** nó nằm ở `failed`, không nằm ở `entries`, nên `remove` trả lỗi "no plugin" (`plugins.rs`).
- **Trạng thái bật tắt** nằm ở `<dữ liệu>/plugins.json`, danh sách tên plugin đang tắt (`plugins.rs`, `State`).
- **Cài thử trước khi đặt vào chỗ:** bản mới được chép vào `plugins.tmp/<tên>`, nạp thử, rồi mới đổi tên sang `plugins/<tên>`. Lỗi thì xóa bản thử, không để lại gì (`plugins.rs`, `install_from`. `pl06_install.rs` và `pl08_zip.rs` kiểm `plugins.tmp` rỗng).
- **Kiểm trùng tên module và công cụ:** với plugin đang tắt, `try_load` so với khai báo của nó. Với plugin đang bật, việc nạp thử tự báo trùng vì các loại đã đăng ký. Hệ quả: nạp thử bản mới khi bản cũ đang bật sẽ báo trùng với chính bản cũ (suy ra từ `try_load`, chưa chạy thử).
- **Giá trị đã lưu không được kiểm lại lúc đọc.** `load_values` trả giá trị trong `settings.json` cho mọi khóa còn được khai, không so với kiểu, `choices`, `min`, `max` của bản khai. Chỉ `save_value` mới kiểm (`plugin_settings.rs`). Khóa không còn được khai thì không tới tiến trình.
- **Số module đang dùng:** `usage` đếm module trong `workflows/*/workflow.json` có `kind` thuộc plugin (`plugins.rs`). Trang Plugin hiện số này ở `RemoveCard`. `InstallCard` hiện tên, phiên bản, số module, công cụ, tab và danh sách lệnh (`plugins_page.rs`).
- **Module có loại không ai đăng ký:** engine báo lỗi `unknown block type` cho module đó. Loại thuộc plugin đang tắt thì báo "plugin đã tắt" (`ahw-core/src/engine.rs`, `missing_type`).
- **Tiến trình nghe chạy với thư mục làm việc là thư mục plugin** (`ahw-core/src/listen.rs`, `current_dir(&listen.dir)`). Trên Windows, thư mục đang là thư mục làm việc của một tiến trình thì không đổi tên hay xóa được: chưa kiểm trên máy.
- **Dòng lệnh và ứng dụng mỗi bên có `PluginManager` riêng.** `ahw plugin ...` tạo `PluginManager` mới trong tiến trình của nó (`ahw.rs`). `reload` chỉ được gọi lúc tạo và sau một lần gỡ hỏng (`plugins.rs`). Ứng dụng đang mở có thấy plugin do dòng lệnh vừa cài hay không: chưa kiểm.
- **Nhật ký thao tác:** cài ghi `install_plugin`, gỡ ghi `remove_plugin` (`ahw-core/src/command.rs`). G5 `g5d1-plan.md` xếp cài và gỡ plugin vào mức "hỏi trước" của trợ lý AI.

## Phạm vi

### A. Cài đè ở lõi và dòng lệnh

1. Cài một nguồn trùng tên với plugin đã có, **không nói rõ là cài đè**: từ chối như hôm nay, không đổi gì. Hành vi của `install_dir` và `install_zip` giữ nguyên.
2. Dòng lệnh có cách nói rõ muốn cài đè (đề xuất: `ahw plugin install <nguồn> --replace`, xem Q1). Khi đó bản mới thay bản cũ dưới cùng tên. Mã của plugin không đổi.
3. Nói rõ cài đè mà chưa có plugin cùng tên: cài như một plugin mới.
4. Cài đè nhận cùng nguồn và cùng giới hạn như cài mới: thư mục hoặc `.zip`, cùng luật tên, cùng giới hạn số mục và dung lượng của `.zip`.
5. Sau khi cài đè, `settings.json` của bản cũ còn nguyên từng giá trị, kể cả trần số job `ahw.max_in_flight`. Một `settings.json` nằm trong bản mới bị bỏ qua.
6. Sau khi cài đè, khóa bí mật của plugin trong kho khóa còn nguyên. Không có bước nào đọc giá trị khóa ra tệp hay ra nhật ký.
7. Sau khi cài đè, plugin đang bật vẫn bật, đang tắt vẫn tắt.
8. Mọi tệp khác của bản cũ được thay bằng tệp của bản mới. Tệp có ở bản cũ mà không có ở bản mới thì không còn trong thư mục plugin.
9. Bản cũ không bị xóa hẳn: nó được đưa vào Thùng rác như khi gỡ (xem Q2).
10. Tên module và tên công cụ của bản mới trùng với **chính bản cũ** không tính là trùng. Trùng với phần dựng sẵn hoặc với plugin khác thì từ chối và nêu tên trùng, như cài mới.
11. Bản mới không dùng được (không có `plugin.toml`, `plugin.toml` sai, trùng tên với plugin khác, `.zip` quá giới hạn): từ chối kèm lý do. Bản cũ còn nguyên từng tệp, vẫn đăng ký, vẫn chạy được. `plugins.tmp` không còn gì.
12. Việc thay tệp hỏng giữa chừng (ví dụ thư mục plugin đang bị một chương trình giữ): báo lỗi nêu lý do. Sau lỗi, plugin ở đúng một trong hai trạng thái: bản cũ nguyên vẹn, hoặc bản mới nguyên vẹn. Không có trạng thái nửa cũ nửa mới, và cài đặt không mất ở cả hai trạng thái.
13. Cài đè được lên một plugin đang ở trạng thái lỗi (không nạp được). `settings.json` và khóa bí mật của nó vẫn được giữ. Bản mới nạp được thì plugin hết lỗi.
14. Phiên bản của bản mới không bị ràng buộc: cao hơn, bằng, hoặc thấp hơn bản cũ đều cài đè được.
15. Kết quả cài đè trả về và in ra: mã plugin, phiên bản cũ và mới, danh sách lệnh bản mới sẽ chạy (như cài mới), các loại module và công cụ bị bỏ so với bản cũ, các cài đặt bị đặt lại (điều 19 đến 22).

### B. Cài đặt khi bản khai đổi

16. Cài đặt bản mới vẫn khai, cùng kiểu, giá trị cũ vẫn hợp lệ: giữ giá trị cũ.
17. Cài đặt bản mới khai thêm: nhận giá trị mặc định của bản mới, như plugin vừa cài.
18. Cài đặt thường bản mới không còn khai: không tới tiến trình của plugin và không hiện ở trang cài đặt của plugin.
19. Khóa bí mật bản mới không còn khai: bị xóa khỏi kho khóa lúc cài đè (xem Q4). Tên khóa bị xóa nằm trong kết quả ở điều 15. Giá trị không bao giờ hiện.
20. Cài đặt thường còn được khai nhưng giá trị cũ không hợp lệ với bản khai mới (đổi kiểu, lựa chọn cũ không còn trong `choices`, số ngoài `min` và `max` mới): giá trị cũ bị bỏ, cài đặt về mặc định của bản mới. Tên cài đặt nằm trong kết quả ở điều 15.
21. Cài đặt đổi từ kiểu thường sang `secret`: giá trị cũ bị xóa khỏi `settings.json`, khóa bí mật ở trạng thái chưa đặt. Người dùng nhập lại ở trang cài đặt.
22. Cài đặt đổi từ `secret` sang kiểu thường: khóa bí mật cũ bị xóa khỏi kho khóa, cài đặt về mặc định của bản mới. Giá trị bí mật không được chép vào `settings.json`.
23. Trần số job `ahw.max_in_flight` được giữ kể cả khi bản mới không còn tiến trình nghe.

### C. Workflow và engine

24. Không tệp `workflow.json` nào bị sửa khi cài đè.
25. Module có loại mà bản mới còn khai: chạy được ngay với lệnh của bản mới, không cần mở lại workflow, không cần khởi động lại ứng dụng. Cấu hình của module giữ nguyên.
26. Bản mới bỏ một loại module mà workflow đang dùng: việc cài đè **không bị chặn**, nhưng trước khi làm phải nêu số module và tên các workflow đang dùng loại bị bỏ (đếm như `usage`). Sau khi cài đè, các module đó xử sự như module có loại không ai đăng ký hôm nay: workflow vẫn mở được, module báo lỗi rõ khi chạy tới, job không mất.
27. Cài đè bị từ chối khi có workflow đang chạy mà dùng module của plugin đó, hoặc tiến trình nghe của plugin đang sống. Lỗi nêu tên workflow đang chạy và bảo người dùng dừng nó trước. Bản cũ không đổi (xem Q3).
28. Plugin đang tắt được cài đè: bản mới ở trạng thái tắt, không đăng ký gì, module của nó vẫn báo "plugin đã tắt".
29. Job đang đứng chờ tại một module của plugin (chờ duyệt, chờ plugin) không mất khi cài đè. Chúng chạy tiếp với bản mới khi workflow chạy lại.

### D. Trang Plugin

30. Ở trang Plugin, nhập đường dẫn của một nguồn trùng tên với plugin đã có rồi bấm Cài: thay cho lỗi "đã có", hiện **thẻ xác nhận cài đè**. Không có gì đổi trước khi người dùng xác nhận.
31. Thẻ xác nhận cài đè nêu: tên plugin, phiên bản cũ và phiên bản mới, số module, công cụ, tab của bản mới, danh sách lệnh bản mới sẽ chạy (như `InstallCard` hôm nay), và một dòng nói cài đặt và khóa bí mật được giữ.
32. Thẻ nêu thêm, khi có: các loại module và công cụ bị bỏ kèm số module và tên workflow đang dùng (điều 26), các cài đặt sẽ bị đặt lại và các khóa bí mật sẽ bị xóa (điều 19 đến 22).
33. Bấm Hủy: không đổi gì. Bấm xác nhận: cài đè, danh sách plugin hiện phiên bản mới, có dòng báo đã cài đè. Bảng module và trang cài đặt của plugin theo bản mới mà không khởi động lại.
34. Trường hợp điều 27: bấm Cài hiện lỗi nêu workflow đang chạy, không hiện thẻ xác nhận.
35. Cài đè hỏng ở bất kỳ bước nào: hiện lỗi kèm lý do tại trang Plugin. Danh sách plugin vẫn có bản cũ.
36. Nút, thẻ và chữ mới dùng được bằng bàn phím, có tên truy cập, hiển thị đúng ở theme sáng, theme tối và cửa sổ rộng 375 px. Chữ mới dùng "module", không dùng "khối".

### E. Nhật ký và trợ lý AI

37. Mỗi lần cài đè, thành công hay hỏng, ghi một dòng vào nhật ký thao tác. Dòng đó phân biệt được với cài mới và không chứa giá trị cài đặt nào.
38. Cài đè do trợ lý AI yêu cầu thuộc mức "hỏi trước", như cài và gỡ plugin.

## Ngoài phạm vi

- Tải bản mới từ mạng, kho plugin trực tuyến, tự kiểm và tự cập nhật plugin.
- Quay về bản cũ bằng một nút. Người dùng lấy bản cũ từ Thùng rác rồi cài đè lại.
- Giữ các tệp plugin tự ghi trong thư mục của nó ngoài `settings.json` (xem Q2).
- Chuyển đổi giá trị cài đặt giữa hai bản (đổi tên khóa, đổi đơn vị). Plugin tự lo.
- Tự sửa workflow khi bản mới đổi tên hoặc bỏ loại module.
- Nhận ra plugin theo một mã khai trong `plugin.toml` thay cho tên thư mục (xem Q5).
- Cài đè trong lúc workflow dùng plugin đang chạy, tự dừng và tự chạy lại tiến trình nghe (xem Q3).
- Ứng dụng đang mở tự thấy thay đổi do `ahw plugin install` chạy ở cửa sổ lệnh khác (xem Q6).
- Cài đè nhiều plugin một lần.

## Yêu cầu không chức năng

- N1. Mọi test đã khóa vẫn qua mà không sửa, gồm `pl06_install.rs` (PL-06, PL-07, PL-09), `pl08_zip.rs`, `pl10_remove.rs`, PL-19, PL-25.
- N2. Giá trị khóa bí mật không xuất hiện trong tệp, trong thông báo, trong thẻ xác nhận, trong kết quả dòng lệnh và trong nhật ký.
- N3. Không mất cài đặt ở bất kỳ điểm hỏng nào: tắt máy, hết đĩa hoặc lỗi quyền giữa lúc cài đè không làm mất `settings.json` và khóa bí mật.
- N4. Sau một lần cài đè, thành công hay hỏng, `plugins.tmp` không còn gì.
- N5. Cài đè không nới giới hạn an toàn nào của cài mới: đường dẫn trong `.zip` không ra khỏi thư mục, không nhận liên kết, giới hạn 1000 mục và 50 MB.
- N6. Plugin không được cài đè chạy y như trước.

## Câu hỏi mở (bước 2), kèm đề xuất của AI

- **Q1. Người dùng nói rõ muốn cài đè ở dòng lệnh bằng cách nào?**
  - a. Cờ trên lệnh cũ: `ahw plugin install <nguồn> --replace`.
  - b. Lệnh mới: `ahw plugin update <nguồn>`.
  - c. `install` tự cài đè khi trùng tên, không cần cờ.
  - Đề xuất: **a**. Lý do: (c) trái test đã khóa PL-09 và PL-25, và cài đè nhầm là việc khó lấy lại. (a) ít lệnh mới hơn (b).

- **Q2. Bản cũ và các tệp plugin tự ghi trong thư mục của nó đi đâu?**
  - a. Cả thư mục bản cũ vào Thùng rác. Chỉ `settings.json` được mang sang bản mới.
  - b. Xóa hẳn bản cũ. Chỉ giữ `settings.json`.
  - c. Giữ mọi tệp của bản cũ mà bản mới không có (dữ liệu, bộ nhớ đệm, phiên đăng nhập).
  - Đề xuất: **a**. Lý do: giống cách gỡ hôm nay, người dùng lấy lại được nếu lỡ tay. (c) để lại tệp chương trình cũ lẫn với bản mới, khó biết plugin đang chạy mã nào. Cần PO xác nhận: plugin Teams có ghi dữ liệu cần giữ vào thư mục cài của nó không (chưa kiểm). Nếu có thì cần thêm một điều về thư mục dữ liệu riêng.

- **Q3. Cài đè lúc workflow dùng plugin đang chạy hoặc tiến trình nghe đang sống?**
  - a. Từ chối, nêu workflow đang chạy, người dùng dừng rồi cài lại (điều 27).
  - b. Cho cài. Job và tiến trình đang chạy dùng tiếp bản cũ tới khi xong.
  - c. Ứng dụng tự dừng tiến trình nghe, cài đè, rồi chạy lại.
  - Đề xuất: **a**. Lý do: tiến trình nghe lấy thư mục plugin làm thư mục làm việc, và Windows không cho thay tệp chương trình đang chạy, nên (b) dễ hỏng giữa chừng. (c) đụng tới việc tự khởi chạy lại tiến trình nghe, thứ G7 đã để ngoài phạm vi.

- **Q4. Khóa bí mật mà bản mới không còn khai?**
  - a. Xóa khỏi kho khóa lúc cài đè, có nêu tên trong thẻ xác nhận (điều 19).
  - b. Để nguyên trong kho khóa.
  - Đề xuất: **a**. Lý do: gỡ plugin chỉ xóa các khóa đang được khai, nên khóa bỏ khai sẽ nằm lại mãi mà không có chỗ nào trong ứng dụng để xóa.

- **Q5. Nguồn có tên khác với plugin đã cài (ví dụ `teams-1.2.zip` so với `teams`)?**
  - a. Giữ luật hôm nay: tên plugin là tên thư mục hoặc tên tệp `.zip`. Tên khác là plugin khác, và sẽ bị từ chối vì trùng tên module với bản đang cài.
  - b. Trang Plugin và dòng lệnh cho chọn "cài đè lên plugin nào".
  - c. Lấy mã plugin từ `plugin.toml`.
  - Đề xuất: **a**, kèm một việc nhỏ: khi bị từ chối vì trùng tên module với đúng một plugin, lỗi gợi ý đổi tên nguồn thành tên plugin đó để cài đè. Lý do: (b) và (c) đổi cách nhận ra plugin, là thay đổi lớn hơn nhu cầu. Chưa kiểm `plugin.toml` có trường mã hay không.

- **Q6. `ahw plugin install --replace` chạy lúc ứng dụng đang mở?**
  - a. Không xử lý riêng: như `ahw plugin install` hôm nay. Thư mục bị giữ thì hỏng sạch theo điều 12.
  - b. Dòng lệnh dò ứng dụng đang mở và từ chối.
  - Đề xuất: **a**. Lý do: dòng lệnh và ứng dụng vốn không báo cho nhau khi cài mới. Làm riêng cho cài đè là mở rộng phạm vi. Điều 27 khi đó chỉ kiểm được trong ứng dụng. Cần PO biết giới hạn này.

- **Q7. Bản mới bỏ loại module đang dùng: có cần một bước đồng ý riêng ở dòng lệnh không?**
  - a. Không. Cờ ở Q1 là sự đồng ý. Dòng lệnh in số module và workflow bị ảnh hưởng rồi cài.
  - b. Có. Lần đầu chỉ in và không cài, phải thêm `--yes` như `ahw plugin remove`.
  - Đề xuất: **b**, chỉ áp khi có module đang dùng bị bỏ. Lý do: cùng cách với `remove` hôm nay, và đây là trường hợp duy nhất cài đè làm hỏng workflow.

- **Q8. Giá trị cũ không còn hợp lệ với bản khai mới (điều 20)?**
  - a. Bỏ giá trị cũ, về mặc định, có nêu tên trong thẻ xác nhận.
  - b. Giữ giá trị cũ nguyên văn và để plugin tự xử lý.
  - c. Từ chối cài đè.
  - Đề xuất: **a**. Lý do: (b) đưa cho plugin một giá trị mà chính nó khai là không nhận. (c) chặn người dùng lên bản mới chỉ vì một ô cài đặt.
