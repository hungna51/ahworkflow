# G9: Cài đè một plugin đã có, giữ cài đặt

Trạng thái: **bước 1 đến 4 PO duyệt ngày 2026-12-16; bộ test khóa ngày 2026-12-16; đang làm bước 8 (Implement).**

Nguồn: G8 `spec.md` mục "Ngoài phạm vi" ghi "Cài đè một plugin đã có và giữ cài đặt (KH7 của plugin Teams): spec riêng". Nhu cầu: hôm nay muốn lên bản mới của một plugin thì phải gỡ rồi cài lại, mất `settings.json` và khóa bí mật.

Trong tài liệu này "module" là thứ đặt trên canvas (trong code là `block`), theo G6a. "Bản cũ" là plugin đang cài. "Bản mới" là thư mục hoặc tệp `.zip` người dùng đưa vào. "Cài đè" là thay bản cũ bằng bản mới dưới cùng một tên thư mục.

## Mục tiêu

Người dùng lên bản mới của một plugin bằng một thao tác:

- cài đặt thường và khóa bí mật của plugin **còn nguyên**;
- trạng thái bật hoặc tắt của plugin còn nguyên;
- workflow đang dùng module của plugin **không phải sửa** và chạy được với bản mới;
- bản mới hỏng thì bản cũ còn nguyên và vẫn chạy.

Cài một plugin chưa có vẫn như hôm nay.

## Hiện trạng (đọc từ code, `staging` c0aa84a)

- **Trùng tên thư mục thì từ chối.** `install_from` và `preview_from` trả `InstallError::Exists` khi `plugins/<tên>` đã có (`ahw-core/src/plugins.rs`). Trang Plugin gọi `preview_dir` hoặc `preview_zip` trước, nên lỗi hiện ngay khi bấm Cài, chưa tới thẻ xác nhận (`ahw-app/src/plugins_page.rs`, `begin_install`).
- **Test đã khóa hành vi từ chối:** `pl09_folder_names_are_a_to_z_digits_dash_underscore_and_never_overwrite` trong `ahw-core/tests/pl06_install.rs` gọi `install_dir` lần hai cùng tên và đòi `InstallError::Exists`, `plugin.toml` cũ không đổi. Hai test `pl25_cli.rs` (`pl25_the_cli_does_what_the_command_layer_does`) và `plugins_page.rs` (`pl19_a_clash_a_missing_path_and_a_missing_zip_show_an_error_and_install_nothing`) thực chất kiểm trường hợp trùng loại module (`InstallError::Clash`), đường dẫn thiếu hoặc `.zip` thiếu, không kiểm trùng tên thư mục (`InstallError::Exists`).
- **Tên của plugin là tên thư mục đích.** Với thư mục là tên thư mục nguồn, với `.zip` là tên tệp bỏ đuôi, đổi thành chữ thường, dấu cách thành `-`, không bắt đầu bằng `-`, chỉ nhận `a-z 0-9 - _` (`plugins.rs`, `dest_name`, `with_unpacked`). Hai tệp `.zip` khác tên của cùng một plugin thành hai plugin khác nhau.
- **Cài đặt thường nằm trong thư mục plugin:** `plugins/<tên>/settings.json` (`ahw-core/src/plugin_settings.rs`, `FILE`). Tệp này cũng giữ trần số job của plugin dưới khóa `ahw.max_in_flight` (`CEILING_KEY`).
- **Khóa bí mật nằm ở kho khóa** với tên `plugin:<tên>:<khóa>`, không nằm trong tệp (`plugin_settings.rs`, `secret_name`).
- **Gỡ xóa cả ba thứ:** `remove` hủy đăng ký, đưa cả thư mục (gồm `settings.json`) cho `Remover`, xóa từng khóa bí mật mà plugin khai, và bỏ tên plugin khỏi `plugins.json` (`plugins.rs`). Cả dòng lệnh (`ahw-core/src/bin/ahw.rs`) và ứng dụng (`ahw-app/src/main.rs`) đều dùng `TrashRemover`, tức Thùng rác.
- **Gỡ chỉ xóa khóa bí mật đang được khai.** Danh sách khóa cần xóa lấy từ `info.settings` của bản đang nạp (`plugins.rs`, `remove`).
- **Plugin đang lỗi (không nạp được) không gỡ được bằng `remove`:** nó nằm ở `failed`, không nằm ở `entries`, nên `remove` trả lỗi `"no plugin"` (`plugins.rs`).
- **Trạng thái bật tắt** nằm ở `<dữ liệu>/plugins.json`, danh sách tên plugin đang tắt (`plugins.rs`, `State`).
- **Cài thử trước khi đặt vào chỗ:** bản mới được chép vào `plugins.tmp/<tên>`, nạp thử (`try_load`), rồi mới đổi tên sang `plugins/<tên>` (`plugins.rs`, `install_from`). Sau khi đổi tên sang đích mới gọi lại `plugin::load_info` để các lệnh trỏ đúng thư mục đích (nếu bước này lỗi thì xóa thư mục đích). `pl06_install.rs` và `pl08_zip.rs` kiểm `plugins.tmp` rỗng sau khi xong.
- **Kiểm trùng tên module và công cụ:** với plugin đang tắt, `try_load` so với khai báo của nó (`plugins.rs`). Với plugin đang bật, `load_info` gọi `registry::register` và `ai::tool::register` nên tự báo lỗi `already registered` (`plugin.rs`, `registry.rs`, `ai/tool.rs`). Vì vậy, nạp thử bản mới khi bản cũ đang bật sẽ báo trùng với chính bản cũ.
- **Giá trị đã lưu không được kiểm lại lúc đọc.** `load_values` trả giá trị trong `settings.json` cho mọi khóa còn được khai (trừ `secret`), không so với kiểu, `choices`, `min`, `max` của bản khai. Chỉ `save_value` mới kiểm (`plugin_settings.rs`). Khóa không còn được khai thì không tới tiến trình.
- **Số module đang dùng và tiến trình nghe đang chạy:** `usage` đếm module trong `workflows/*/workflow.json` có `kind` thuộc plugin (`plugins.rs`). Trang Plugin hiện số này ở `RemoveCard`; `InstallCard` hiện tên, phiên bản, số module, công cụ, tab và danh sách lệnh (`plugins_page.rs`). `PluginLimits::listening` (`ahw-core/src/plugin_limits.rs`) giữ danh sách workflow có tiến trình nghe của plugin đang chạy trong ứng dụng (chưa theo dõi workflow chỉ chạy module thường của plugin; danh sách `Hosts` nằm ở `ahw-app/src/run.rs`).
- **Module có loại không ai đăng ký:** engine báo lỗi `unknown block type` cho module đó. Loại thuộc plugin đang tắt thì báo `"plugin \`<tên>\` đã tắt"` (`ahw-core/src/engine.rs`, `missing_type`).
- **Tiến trình nghe chạy với thư mục làm việc là thư mục plugin** (`ahw-core/src/listen.rs`, `current_dir(&listen.dir)`). Đã kiểm trực tiếp trên máy Windows này: thư mục đang là thư mục làm việc của một tiến trình không đổi tên hay xóa được (hệ điều hành báo lỗi đang được tiến trình khác sử dụng).
- **Dòng lệnh và ứng dụng mỗi bên có `PluginManager` riêng.** `ahw plugin ...` tạo `PluginManager` mới trong tiến trình của nó (`ahw.rs`). Ứng dụng chỉ tạo `PluginManager` một lần lúc khởi chạy (`ahw-app/src/main.rs`) và không theo dõi thay đổi thư mục `plugins/` hay gọi `reload` lại (`reload` chỉ chạy lúc tạo và sau khi `remover.remove` lỗi ở `plugins.rs`). Vì vậy ứng dụng đang mở không thấy plugin do dòng lệnh vừa cài hay cài đè cho tới khi khởi động lại.
- **Nhật ký thao tác và trợ lý AI:** cài ghi `install_plugin`, gỡ ghi `remove_plugin` (`ahw-core/src/command.rs`). Hai công cụ `install_plugin` và `remove_plugin` của trợ lý AI đều ở mức `Level::Ask` ("hỏi trước") trong `ahw-core/src/assistant/tools.rs`; `install_plugin` của trợ lý gọi thẳng `install_dir`/`install_zip`.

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
19. Khóa bí mật bản mới không còn khai: bị xóa khỏi kho khóa lúc cài đè. Tên khóa bị xóa nằm trong kết quả ở điều 15. Giá trị không bao giờ hiện.
20. Cài đặt thường còn được khai nhưng giá trị cũ không hợp lệ với bản khai mới (đổi kiểu, lựa chọn cũ không còn trong `choices`, số ngoài `min` và `max` mới): giá trị cũ bị bỏ, cài đặt về mặc định của bản mới. Tên cài đặt nằm trong kết quả ở điều 15.
21. Cài đặt đổi từ kiểu thường sang `secret`: giá trị cũ bị xóa khỏi `settings.json`, khóa bí mật ở trạng thái chưa đặt. Người dùng nhập lại ở trang cài đặt.
22. Cài đặt đổi từ `secret` sang kiểu thường: khóa bí mật cũ bị xóa khỏi kho khóa, cài đặt về mặc định của bản mới. Giá trị bí mật không được chép vào `settings.json`.
23. Trần số job `ahw.max_in_flight` được giữ kể cả khi bản mới không còn tiến trình nghe.

### C. Workflow và engine

24. Không tệp `workflow.json` nào bị sửa khi cài đè.
25. Module có loại mà bản mới còn khai: chạy được ngay với lệnh của bản mới, không cần mở lại workflow, không cần khởi động lại ứng dụng. Cấu hình của module giữ nguyên.
26. Bản mới bỏ một loại module mà workflow đang dùng: việc cài đè **không bị chặn**, nhưng trước khi làm phải nêu số module và tên các workflow đang dùng loại bị bỏ (đếm như `usage`). Sau khi cài đè, các module đó xử sự như module có loại không ai đăng ký hôm nay: workflow vẫn mở được, module báo lỗi rõ khi chạy tới, job không mất.
27. Cài đè bị từ chối khi có workflow đang chạy mà dùng module của plugin đó, hoặc tiến trình nghe của plugin đang sống. Lỗi nêu tên workflow đang chạy và bảo người dùng dừng nó trước. Bản cũ không đổi.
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

### F. Bổ sung từ bước soát (bước 4)

39. Làm rõ điều 13, 15, 31: khi bản cũ đang ở trạng thái lỗi (`Status::Error`), không có `PluginInfo` cũ nên phiên bản cũ ghi là không đọc được, danh sách module/công cụ bị bỏ và khóa bí mật bị xóa là rỗng; các giá trị thường trong `settings.json` vẫn được kiểm với bản khai mới theo điều 16 đến 21. Nếu plugin đó từng bị tắt trong `plugins.json`, sau khi cài đè hết lỗi vẫn ở trạng thái tắt (điều 28).
40. Làm rõ điều 2, 3, Q1, Q7 ở dòng lệnh: cờ `--replace` và `--yes` đứng trước hoặc sau `<nguồn>` đều hợp lệ; truyền `--yes` khi không có `--replace` bị từ chối như sai cú pháp (mã thoát 2). Khi dùng `--replace` mà plugin chưa tồn tại (điều 3), cài như mới (`installed <id>`), không cần `--yes`.
41. Làm rõ điều 12, N3: việc đối chiếu `settings.json` và xóa khóa bí mật không còn khai chỉ chạy **sau khi** bản mới đã vào `plugins/<id>` và bản cũ đã được đưa qua `Remover` thành công; mọi lỗi trước hoặc ở bước `Remover` đều khôi phục bản cũ nguyên vẹn mà chưa đụng tới `settings.json` hay kho khóa.
42. Làm rõ Q5: gợi ý đổi tên nguồn khi trùng loại module/công cụ với đúng một plugin đang cài áp dụng cho cả trường hợp plugin kia đang bật lẫn đang tắt (không áp dụng khi trùng với loại dựng sẵn).
43. Làm rõ điều 38: công cụ `install_plugin` của trợ lý AI thêm tham số tùy chọn `replace` (kiểu đúng/sai, mặc định sai); mặc định vẫn giữ hành vi cài mới, chỉ cài đè khi `replace = true` và thẻ xác nhận của trợ lý nêu rõ thao tác cài đè cùng cảnh báo mất module đang dùng (nếu có).

## Ngoài phạm vi

- Tải bản mới từ mạng, kho plugin trực tuyến, tự kiểm và tự cập nhật plugin.
- Quay về bản cũ bằng một nút. Người dùng lấy bản cũ từ Thùng rác rồi cài đè lại.
- Giữ các tệp plugin tự ghi trong thư mục của nó ngoài `settings.json`.
- Chuyển đổi giá trị cài đặt giữa hai bản (đổi tên khóa, đổi đơn vị). Plugin tự lo.
- Tự sửa workflow khi bản mới đổi tên hoặc bỏ loại module.
- Nhận ra plugin theo một mã khai trong `plugin.toml` thay cho tên thư mục.
- Cài đè trong lúc workflow dùng plugin đang chạy, tự dừng và tự chạy lại tiến trình nghe.
- Ứng dụng đang mở tự thấy thay đổi do `ahw plugin install` chạy ở cửa sổ lệnh khác.
- Cài đè nhiều plugin một lần.

## Yêu cầu không chức năng

- N1. Mọi test đã khóa vẫn qua mà không sửa, gồm `pl06_install.rs` (PL-06, PL-07, PL-09), `pl08_zip.rs`, `pl10_remove.rs`, PL-19, PL-25.
- N2. Giá trị khóa bí mật không xuất hiện trong tệp, trong thông báo, trong thẻ xác nhận, trong kết quả dòng lệnh và trong nhật ký.
- N3. Không mất cài đặt ở bất kỳ điểm hỏng nào: tắt máy, hết đĩa hoặc lỗi quyền giữa lúc cài đè không làm mất `settings.json` và khóa bí mật.
- N4. Sau một lần cài đè, thành công hay hỏng, `plugins.tmp` không còn gì.
- N5. Cài đè không nới giới hạn an toàn nào của cài mới: đường dẫn trong `.zip` không ra khỏi thư mục, không nhận liên kết, giới hạn 1000 mục và 50 MB.
- N6. Plugin không được cài đè chạy y như trước.

## Đã chốt với PO (2026-12-16)

Chốt theo đầy đủ phạm vi bản nháp ban đầu và các phương án đề xuất ở bước 2; danh sách câu hỏi mở đã hết.

1. **Q1 — Cờ dòng lệnh:** `ahw plugin install <nguồn> --replace` (giữ hành vi từ chối trùng tên mặc định khi không có `--replace`).
2. **Q2 — Bản cũ và tệp trong thư mục plugin:** cả thư mục bản cũ đưa vào Thùng rác (như khi gỡ); chỉ `settings.json` được mang sang bản mới. (Plugin Teams lưu dữ liệu ngoài thư mục cài đặt ở `%LOCALAPPDATA%\ahw-plugin-teams\`.)
3. **Q3 — Workflow đang chạy hoặc tiến trình nghe đang sống:** từ chối cài đè, nêu tên workflow đang chạy và bảo người dùng dừng trước (điều 27).
4. **Q4 — Khóa bí mật bản mới không còn khai:** xóa khỏi kho khóa lúc cài đè, nêu tên trong thẻ xác nhận và kết quả cài đè (điều 15, 19, 32).
5. **Q5 — Nguồn khác tên plugin đã cài:** giữ luật tên thư mục / tên `.zip`; khi bị từ chối vì trùng loại module/công cụ với đúng một plugin đang cài, lỗi gợi ý đổi tên nguồn thành tên plugin đó để cài đè.
6. **Q6 — Dòng lệnh chạy lúc ứng dụng đang mở:** không dò tiến trình ứng dụng từ CLI; nếu thư mục bị khóa thì hỏng sạch theo điều 12.
7. **Q7 — Xác nhận hai bước ở CLI khi bỏ loại module đang dùng:** thêm `--yes` nếu bản mới bỏ loại module mà workflow đang dùng (lần đầu chỉ in cảnh báo và không cài, giống `ahw plugin remove`); nếu không có module đang dùng bị bỏ thì `--replace` cài ngay.
8. **Q8 — Giá trị cũ không hợp lệ với khai báo mới:** bỏ giá trị cũ khỏi `settings.json`, cài đặt về mặc định của bản mới, nêu tên trong thẻ xác nhận và kết quả cài đè (điều 15, 20, 32).
