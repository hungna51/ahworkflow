# G11: Module gọi workflow khác (bước 1)

Trạng thái: **PO duyệt bước 1 (Specify) ngày 16/12/2026. Bước 2 (Clarify): PO đã trả lời các câu hỏi và xác nhận các điểm chính ngày 16/12/2026. Tiếp theo: bước 3 (Plan).**

Nguồn: nhu cầu từ plugin Teams (repo `hungna51/ahw-plugin-teams`). `specs/plugin-teams.md` mục DV10: một workflow gọi thẳng được workflow khác và truyền dữ liệu sang, job mới vào ở module đầu vào của workflow được gọi và tính vào giới hạn của module đó, một workflow gọi được chính nó, job gọi không chờ job được gọi. Mục CP8: vòng sửa rồi gửi check lại làm bằng workflow gọi lại chính nó, vì AHW không cho nối vòng trong một workflow. Mục KH6: module dựng sẵn để một workflow gọi workflow khác, truyền dữ liệu có cấu trúc và nhiều tệp. `specs/plugin-teams-plan.md` mục 8, dòng KH6 và ghi chú "`run_workflow` không chờ: job gọi kết thúc ngay sau khi gọi, nên vòng sửa (CP8) không tự khóa mình ở giới hạn 1". Phía AHW: `docs/specs/G7-tien-trinh-nghe-cua-plugin/spec.md` điều 15 ghi "Job từ workflow khác đi vào module nguồn thuộc spec module gọi workflow khác", và G7, G8 đều để việc này ở "Ngoài phạm vi".

Trong tài liệu này "module" là thứ đặt trên canvas (trong code là `block`), theo G6a. "Module gọi" là module mới của spec này. "Workflow đích" và "module đích" là nơi job mới được tạo. "Job gọi" là job đang đi qua module gọi. "Job được gọi" là job mới ở workflow đích.

## Mục tiêu

Một workflow tạo được job ở một workflow khác, hoặc ở chính nó, bằng một module dựng sẵn đặt trên canvas:

- job gọi **đưa dữ liệu có cấu trúc (JSON) và nhiều tệp** sang job được gọi;
- job gọi **không chờ** job được gọi, nó đi tiếp ngay;
- job được gọi **vào ở bất kỳ module nào** của workflow đích (PO chốt ở bước 2). Vào ở module nguồn của plugin thì chịu giới hạn `max_in_flight` của module nguồn như mọi job khác của module đó;
- **gọi chính nó** là cách làm vòng lặp, vì trong một workflow không nối vòng được.

Lõi không biết gì về Teams hay đơn hàng. Module gọi chỉ biết: workflow nào, module nào, dữ liệu gì, tệp nào.

## Hiện trạng (đọc từ code, nhánh `feat/g8-b2-dong-thread-sections`, 007939b)

- **Các kiểu module dựng sẵn:** `manual_input`, `folder_watch`, `process`, `if`, `split`, `merge`, `write_files` (`registry.rs`, `builtins`). `approval` và `ai` đăng ký riêng bằng `register_approval` và `register_ai`. Chú thích ở `register_approval` ghi rằng `register_builtins` là bộ G1 mà test đã khóa đang đếm. Chưa có kiểu nào tạo job ở workflow khác.
- **Một kiểu module** gồm `kind`, cổng vào, cổng ra, cấu hình mặc định và một hàm chạy (`registry.rs`, `BlockType`). Hàm chạy chỉ nhận mã job, thư mục làm việc của job, cấu hình và giá trị cổng vào (`RunInput`). Nó không được đưa thư mục workflow hay thư mục dữ liệu. Module `ai` tự suy ra thư mục workflow từ thư mục làm việc (`ai/mod.rs`, `locate`).
- **Cổng:** cổng kiểu `text` và `json` giữ một giá trị trong `value.json`. Cổng kiểu khác giữ tệp, và module thấy cả thư mục của cổng (`engine.rs`, hằng `VALUE`, `read_inputs`).
- **Tạo job từ ngoài:** `Engine::trigger` và `trigger_files` tạo job tại một module bất kỳ có trong workflow, ghi một đoạn chữ vào cổng `text` và chép tệp vào cổng `file`, rồi xếp vào hàng đợi (`engine.rs`, `new_job`, `enqueue`). Chúng không lấy khóa engine. Engine đang chạy thấy job mới ở lần nhìn hàng đợi kế tiếp (chú thích của `trigger` và hằng `POLL`). Không có đường nào đưa JSON vào.
- **`files_per_job`:** `trigger_files` tạo một job cho mỗi tệp, trừ khi module đích đặt `files_per_job` là `all` (`engine.rs`).
- **Module nguồn của plugin từ chối `trigger`:** `refuse_source` trả lỗi "module nguồn chỉ nhận job từ tiến trình nghe của plugin" (`engine/sourcing.rs`). Job tại module nguồn chỉ được tạo bởi dòng `job` của tiến trình nghe (`make_job`).
- **`make_job`** ghi giá trị cho từng cổng ra của module nguồn (JSON, hoặc chép tệp), ghi `runs/<job>/origin.json` gồm `block`, `key`, `plugin`, rồi xếp hàng. Hàng đợi của một module nguồn chứa tối đa 10 000 job (`engine/sourcing.rs`).
- **Giới hạn `max_in_flight`:** `running` đếm job đang chạy theo `block` trong `origin.json`. Job không có `origin.json` không được đếm cho module nguồn nào. `take_at_source` chỉ cho job rời module nguồn khi số đó nhỏ hơn `max_in_flight` và plugin còn dưới trần chung (`engine/sourcing.rs`).
- **`done` cho plugin:** `send_done` chỉ gửi cho job có bản ghi ở `state/sources/<module>/` tức job tạo từ dòng `job` (`engine/sourcing.rs`).
- **Mỗi workflow một engine:** `EngineLock` khóa `state/engine.lock` trong thư mục workflow. Tiến trình thứ hai chạy cùng workflow bị từ chối (`store.rs`, `host.rs`).
- **Danh sách workflow:** `catalog::list` liệt kê các thư mục có `workflow.json` dưới một thư mục gốc. Đổi tên chỉ đổi tên hiển thị, thư mục giữ tên. Xóa là chuyển thư mục vào thùng rác. `import` chép workflow sang thư mục mới và bỏ `state/`, `workspaces/`, `runs/` (`catalog.rs`).
- **Không nối vòng:** `Workflow::validate` từ chối workflow có vòng (`model.rs`, `ModelError::Cycle`). `docs/decisions.md` ghi luồng là đồ thị không vòng.
- **Phiên bản:** mỗi job ghim phiên bản workflow lúc nó được tạo (`engine.rs`, `pin_revision`).
- **Chạy lại sau sự cố:** `enqueue` không xếp một job hai lần tại cùng module. Một module chạy lại sau khi engine bị dừng giữa chừng thì hàm chạy của nó được gọi lại từ đầu (`engine.rs`, `run_taken`, `execute_with_retry`).
- **Chưa kiểm:** `recover` đưa job đang chạy dở về hàng đợi thế nào (mới đọc một phần). Giao diện (bảng module, bảng thuộc tính) ở `ahw-app`. Cách `Queue` ghi tệp khi hai tiến trình cùng ghi. Hàm chạy của module nguồn của plugin.

### Đưa job vào một module giữa luồng hôm nay (đọc lại ngày 16/12/2026 để trả lời câu 1, bản mã đang có ở `D:\repos\ahworkflow`, chưa kiểm nhánh và commit)

- **Lệnh `ahw trigger` không chặn gì thêm.** Nó chỉ đọc `--text`, `--file` rồi gọi `Engine::trigger` (`bin/ahw.rs`). `Engine::trigger` chỉ kiểm hai điều: module có trong workflow, và `refuse_source`. Không kiểm kiểu module, không kiểm cổng (`engine.rs`).
- **Job vào ở tên cổng cố định.** `new_job` luôn ghi đoạn chữ vào `in/text` và chép tệp vào `in/file` của module đích, dù module đó không có cổng vào nào tên `text` hay `file` (`engine.rs`, `new_job`). Với `manual_input` hai tên này trùng tên cổng ra, và hàm chạy của nó chuyển nguyên cổng vào thành cổng ra (`registry.rs`, `runner`).
- **Không chờ dữ liệu của module đứng trước.** `trigger` xếp job thẳng vào hàng đợi. `inputs_ready` (chỗ `merge` chờ đủ cổng) chỉ được gọi khi một module giao job cho module sau (`deliver`, `fan_out`), không được gọi ở `trigger`. Các module đứng trước không chạy cho job này.
- **Module chạy với những gì có trong `in/`.** `read_inputs` đọc mọi thư mục con của `in/`. Cổng vào không có dữ liệu thì không có trong `inputs`. Hệ quả đọc từ `runner`: `if` lấy `data` là `null`. `split` lỗi "split needs a json array or a folder as `in`". `write_files` lỗi vì thiếu `in`. `merge` kiểu `branch` chạy ngay và cho ra đối tượng gồm `text`, `file`. `approval` giữ job chờ người duyệt (theo chú thích, chưa kiểm phần chờ). `process`, `ai` và module của plugin khi thiếu cổng vào: chưa kiểm.
- **Sau module đích job đi tiếp như thường:** `finish` gọi `deliver` theo dây.
- **Vào giữa `split` và `merge` kiểu `gather` thì job kẹt.** Job không phải job con (mã không có dạng `<job>.<n>`) tới `merge` kiểu `gather` được đặt vào `in/<cổng>`, nhưng `inputs_ready` cần tệp `state/gather/<merge>/<job>.json` do `split` ghi. Tệp đó không có, nên job không bao giờ được xếp vào hàng đợi của `merge` và không có lỗi nào hiện ra (`engine.rs`, `hand_over`, `inputs_ready`). Đọc từ mã, chưa chạy thử.
- **Không có khái niệm cổng vào bắt buộc.** `Port` chỉ có tên và kiểu (`model.rs`). Chỉ `merge` kiểu `branch` đòi đủ mọi cổng vào, và chỉ ở đường giao job thường.
- **Job vào giữa luồng không tính vào `max_in_flight`:** nó không có `origin.json` (xem mục `max_in_flight` ở trên).
- **Module nguồn của plugin** nhận job qua `make_job`, không qua `trigger`. `make_job` ghi giá trị vào `in/<tên cổng ra>` của module nguồn. `refuse_source` chỉ được gọi trong `trigger` và `trigger_files`.

## Phạm vi

### A. Module gọi

1. Có một kiểu module dựng sẵn mới, mã `run_workflow`. Nó có hai cổng vào: `data` (kiểu `json`) và `files` (kiểu `file`, nhận nhiều tệp). Nó có một cổng ra `out` (kiểu `json`).
2. Cấu hình của module gọi gồm: workflow đích, module đích, cổng nhận dữ liệu và cổng nhận tệp của module đích.
3. Workflow đích là một workflow trong thư mục dữ liệu của ứng dụng, hoặc giá trị riêng "chính workflow này".
4. Workflow đích khác workflow hiện tại được ghi nhớ theo tên thư mục của nó. Đổi tên hiển thị của workflow đích không làm hỏng module gọi.
5. "Chính workflow này" luôn trỏ vào workflow chứa module gọi, kể cả sau khi workflow được nhập hoặc sao chép sang thư mục khác.
6. Module đích là **bất kỳ module nào** có trong workflow đích, thuộc kiểu nào cũng được: module đầu vào (`manual_input`, `folder_watch`, module nguồn của plugin), module giữa luồng, module cuối luồng, kể cả một module gọi. Không kiểu nào bị loại khỏi danh sách chọn. Hai trường hợp bị từ chối lúc job tới nêu ở điều 42 và 43.
7. Cổng đích do người dùng chọn trong bảng thuộc tính. Cổng nhận dữ liệu là một cổng kiểu `json` hoặc `text` của module đích. Cổng nhận tệp là một cổng kiểu tệp của module đích. Chọn trong nhóm cổng nào thì theo module đích:
   - module đích **không có cổng vào**: chọn trong các **cổng ra** của nó. Job được gọi rời module đích với giá trị ở đúng các cổng ra đó;
   - module đích **có cổng vào**: chọn trong các **cổng vào** của nó. Module đích chạy với giá trị ở đúng các cổng vào đó, như khi một module đứng trước giao tới.

   Mỗi mục được để trống. Module đích chỉ có một cổng phù hợp thì cổng đó được chọn sẵn. Module gọi không dùng hai tên cố định `text` và `file` như `ahw trigger`.
8. Cổng `data` hoặc `files` của module gọi không nối dây thì phần đó không được truyền. Module đích không có cổng vào: không nối cả hai thì job được gọi vẫn được tạo, không mang gì. Module đích có cổng vào: theo điều 42.

### B. Tạo job ở workflow đích

9. Mỗi job tới module gọi tạo **đúng một** job ở module đích, mang giá trị của `data` ở cổng nhận dữ liệu và mọi tệp của `files` ở cổng nhận tệp. Cấu hình `files_per_job` của module đích không áp cho job được gọi.
10. Tệp được **chép** sang job được gọi. Sau đó hai job không dùng chung tệp nào: sửa hoặc xóa ở bên này không đổi bên kia.
11. Cổng nhận dữ liệu kiểu `text` chỉ nhận khi `data` là một chuỗi. `data` không phải chuỗi thì module gọi lỗi kèm lý do.
12. Job được gọi chạy theo phiên bản của workflow đích tại lúc nó được tạo.
13. Ngay sau khi job được gọi đã nằm trong hàng đợi của module đích, job gọi đi tiếp qua cổng `out`. Job gọi không chờ job được gọi chạy, xong, lỗi hay bị hủy.
14. Giá trị ở `out` là một đối tượng nêu workflow đích, module đích và mã job được gọi.
15. Job được gọi là job độc lập. Hủy job gọi không hủy job được gọi, và ngược lại. Lỗi của job được gọi không làm module gọi tạm dừng.
16. Workflow đích **không đang chạy**: job được gọi vẫn được tạo và nằm trong hàng đợi. Nó chạy khi workflow đích được chạy. Module gọi không tự chạy workflow đích.
17. Workflow đích đang chạy ở **tiến trình khác** (ví dụ `ahw run`): job được gọi vẫn được tạo và engine bên đó nhận nó trong vòng 2 giây, như job tạo bằng `ahw trigger` hôm nay.
18. Nhật ký của job gọi có một dòng nêu workflow đích, module đích và mã job được gọi. Nhật ký của job được gọi có một dòng nêu workflow, module và job đã gọi nó.

### C. Vào ở module nguồn của plugin

19. Module đích là module nguồn của plugin: job được gọi vào hàng đợi của module nguồn đó và chỉ rời đi khi số job đang chạy xuất phát từ module đó nhỏ hơn `max_in_flight`, và plugin còn dưới trần chung (G7 điều 23, 25, 26).
20. Sau khi rời module nguồn, job được gọi **được tính** vào số job đang chạy của module nguồn đó và của plugin, theo đúng định nghĩa "job đang chạy" của G7 điều 24, cho tới khi nó kết thúc.
21. Hàng đợi của module nguồn đã đủ 10 000 job chờ (G7 điều 49): module gọi lỗi với lý do "hàng đợi đầy".
22. Job được gọi không có `key`. Tiến trình nghe của plugin không nhận `ack` hay `done` cho nó. Luật không tạo job trùng `key` (G7 điều 12) không áp cho nó: mỗi lần gọi luôn tạo job mới.
23. Job được gọi vào module nguồn được, kể cả khi plugin của module đó không có tiến trình nghe đang chạy hoặc đang bị tắt. Các module sau đó của workflow đích xử lý như với mọi job.
24. `ahw trigger` vào module nguồn **vẫn bị từ chối** như G7 điều 15, với đúng lời báo hôm nay. Chỉ module gọi đưa được job từ ngoài vào module nguồn. Module gọi tạo job bằng đường riêng, không qua `Engine::trigger` và `trigger_files`. `refuse_source` và hai hàm đó giữ nguyên hành vi.

### D. Gọi chính nó và chuỗi gọi

25. Module gọi trỏ vào chính workflow chứa nó là hợp lệ. Kiểm tra "không nối vòng" của workflow không tính lời gọi này là một vòng.
26. Workflow gọi chính nó, module đích là module nguồn có `max_in_flight` bằng 1: job được gọi chờ trong hàng đợi và bắt đầu chạy sau khi job gọi kết thúc. Không bên nào kẹt.
27. Mỗi job mang một **số lần gọi nối tiếp**. Job không do module gọi tạo có số 0. Job được gọi có số của job gọi cộng 1, kể cả khi đi qua nhiều workflow. Job con do `split` sinh ra mang số của job cha.
28. Module gọi có cấu hình "số lần gọi nối tiếp tối đa", mặc định 20. Job có số đã bằng giới hạn tới module gọi: không tạo job mới, module gọi lỗi kèm lý do nêu con số. Nhờ vậy một vòng gọi sai không chạy vô hạn.

### E. Lỗi cấu hình và trường hợp biên

29. Các trường hợp sau làm module gọi **lỗi tại lúc job tới**, kèm lý do nêu đúng tên, và không tạo job nào: chưa chọn workflow đích hoặc module đích, workflow đích không còn (đã xóa hoặc chuyển đi), `workflow.json` của workflow đích không đọc được hoặc không hợp lệ, module đích không còn trong workflow đích, cổng đã chọn không còn hoặc đã đổi kiểu, cổng đã chọn không còn đúng nhóm của điều 7 (ví dụ module đích vừa được thêm cổng vào), module đích thiếu giá trị ở một cổng vào (điều 42), module đích nằm giữa `split` và `merge` kiểu `gather` (điều 43).
30. Lỗi ở điều 29 là lỗi thường của module: theo `retry`, hết lượt thì module tạm dừng vì lỗi. Sau khi người dùng sửa cấu hình và bấm tiếp tục, job đang đứng ở module gọi chạy lại và tạo job.
31. Không tạo job dở dang: job được gọi chỉ vào hàng đợi sau khi mọi dữ liệu và tệp của nó đã chép xong. Chép lỗi giữa chừng (hết đĩa, tệp bị khóa) thì module gọi lỗi và workflow đích không có job nào từ lần gọi đó.
32. Không tạo job trùng: một job đi qua một module gọi tạo nhiều nhất một job được gọi, kể cả khi engine bị dừng ở bất kỳ điểm nào trong lúc gọi rồi chạy lại, và kể cả khi module gọi được thử lại.
33. Không đặt giới hạn riêng cho kích thước hay số tệp truyền sang. Thời gian chép tính vào thời gian chạy của module gọi.

### F. Giao diện và dòng lệnh

34. Module gọi có trong bảng module và kéo được vào canvas như mọi module dựng sẵn.
35. Bảng thuộc tính của module gọi có: ô chọn workflow đích (danh sách các workflow trong thư mục dữ liệu, thêm mục "Chính workflow này"), ô chọn module đích (liệt kê mọi module của workflow đã chọn), hai ô chọn cổng (liệt kê cổng theo điều 7), và ô "Số lần gọi nối tiếp tối đa".
36. Khi workflow đích hoặc module đích đã chọn không còn, bảng thuộc tính báo ngay tại ô đó, trước khi có job nào chạy. Bảng thuộc tính cũng báo ngay khi module đích còn cổng vào chưa có cổng nhận nào được chọn (điều 42), nêu tên cổng, và khi module đích nằm giữa `split` và `merge` kiểu `gather` (điều 43).
37. Module gọi trên canvas hiện tên workflow đích và tên module đích.
38. Thêm, sửa module gọi làm được qua lớp lệnh chung, nên dòng lệnh `ahw` và trợ lý làm được như giao diện.
39. Chữ mới trên giao diện dùng "module", không dùng "khối". Điều khiển mới dùng được bằng bàn phím và có tên truy cập. Hiển thị đúng ở theme sáng, theme tối và cửa sổ rộng 375 px.
40. Có một workflow mẫu trong `examples/` dùng module gọi, gồm một lời gọi sang workflow khác và một lời gọi chính nó có điểm dừng.

### G. Vào ở module có cổng vào (giữa luồng hoặc cuối luồng)

41. Job được gọi **bắt đầu tại module đích**. Các module đứng trước module đích không chạy cho job này và job không có dữ liệu nào của chúng. Sau khi module đích chạy xong, job đi tiếp theo dây như mọi job. Module đích là module cuối luồng thì job kết thúc ở đó.
42. **Đủ cổng vào (đề xuất của AI, cần PO xác nhận).** Module đích có cổng vào thì **mọi** cổng vào của nó phải nhận được giá trị từ lời gọi. Một cổng vào nhận được giá trị khi nó là cổng nhận dữ liệu và job gọi có giá trị ở `data`, hoặc nó là cổng nhận tệp và job gọi có ít nhất một tệp ở `files`. Còn một cổng vào không nhận được giá trị: module gọi lỗi theo điều 29, lý do nêu tên từng cổng thiếu, không tạo job nào. Hệ quả: module đích có từ hai cổng vào kiểu `json` hoặc `text` trở lên (ví dụ `merge` với cổng `a`, `b`), hoặc từ hai cổng vào kiểu tệp trở lên, không gọi vào được.
43. **Không vào giữa `split` và `merge` kiểu `gather` (đề xuất của AI, cần PO xác nhận).** Module đích nằm sau một `split` và trước `merge` kiểu `gather` của `split` đó, hoặc chính là `merge` kiểu `gather`: module gọi lỗi theo điều 29, không tạo job nào. Lý do: hôm nay job như vậy kẹt im lặng ở `merge` (xem Hiện trạng).
44. Job được gọi vào ở module có cổng vào **không xuất phát từ module nguồn nào**. Nó không tính vào `max_in_flight` của module nguồn nào và không tính vào trần chung của plugin, kể cả khi sau đó nó đi qua module của plugin. Phần C chỉ áp khi module đích là module nguồn của plugin.
45. Job được gọi vào ở module có cổng vào vẫn theo các điều 9 đến 18, 27, 28, 31, 32: đúng một job, tệp được chép, chạy theo phiên bản lúc tạo, job gọi không chờ, có dòng nhật ký ở hai bên, mang số lần gọi nối tiếp.
46. `ahw trigger` vào module giữa luồng giữ nguyên hành vi hôm nay (ghi vào `in/text`, `in/file`, không kiểm cổng). Các điều 42, 43 chỉ áp cho module gọi.

## Ngoài phạm vi

- Chờ job được gọi xong rồi lấy kết quả về (gọi kiểu hàm con). Job gọi không bao giờ chờ.
- Hủy dây chuyền: hủy job gọi thì hủy theo job được gọi.
- Tự chạy workflow đích khi nó đang dừng. Cảnh báo trên giao diện rằng workflow đích đang dừng.
- Đưa giá trị vào hơn một cổng nhận dữ liệu hoặc hơn một cổng nhận tệp của module đích. Cổng vào động trên module gọi.
- Chạy bù các module đứng trước module đích, hoặc lấy dữ liệu cũ của chúng cho job được gọi.
- Đánh dấu cổng vào là bắt buộc hay tùy chọn.
- Gọi workflow nằm ngoài thư mục dữ liệu của ứng dụng, hoặc ở máy khác.
- Truyền một phần tệp, đổi tên tệp, nén tệp khi truyền. Truyền bằng liên kết thay vì chép.
- Báo `ack`, `done` hay một dòng mới nào cho tiến trình nghe của plugin về job được gọi.
- Đổi lệnh `ahw trigger`: nó giữ nguyên, kể cả việc bị từ chối ở module nguồn.
- Hiện sơ đồ các workflow gọi nhau. Nhảy từ job gọi sang job được gọi bằng một cú bấm.
- Nối vòng trong một workflow. Luồng vẫn là đồ thị không vòng.
- Giới hạn tần suất gọi theo thời gian.
- Trần chung của plugin tính qua nhiều tiến trình (G7 điều 27 giữ nguyên).

## Yêu cầu không chức năng

- N1. Mọi test đã khóa trước G11 vẫn qua mà không sửa. Trong đó có test đếm bộ module của `register_builtins` và test G7 về `ahw trigger` vào module nguồn.
- N2. Không mất và không trùng job được gọi khi engine của workflow gọi, hoặc cả tiến trình, bị dừng ở bất kỳ điểm nào trong lúc module gọi chạy (điều 31, 32).
- N3. Module gọi không lấy khóa engine của workflow đích và không làm engine của workflow đích dừng hay chậm thấy được. Workflow đích đang chạy vẫn chạy bình thường trong lúc job mới được đưa vào.
- N4. Workflow không dùng module gọi chạy y như trước.
- N5. Lõi không có chữ nào riêng của Teams hay đơn hàng. Module gọi chỉ dùng khái niệm chung: workflow, module, cổng, job, tệp.
- N6. Module gọi không đọc và không ghi gì trong workflow đích ngoài việc tạo job mới.

## Đã chốt với PO (bước 2, 16/12/2026)

1. Module đích được là những kiểu nào? PO chọn **(c) bất kỳ module nào**. **PO chọn khác đề xuất của AI** (AI đề xuất (a), chỉ `manual_input` và module nguồn của plugin). Ghi ở điều 6, 7, 8, 29, 35, 36 và phần G.
2. Chọn cổng đích thế nào? PO chọn (a): người dùng chọn cổng nhận dữ liệu và cổng nhận tệp trong bảng thuộc tính. Ghi ở điều 7.
3. Tiến trình nghe của plugin có cần biết về job được gọi vào module nguồn của nó không? PO chọn (a): không báo. Ghi ở điều 22.
4. Giới hạn chống gọi vô hạn? PO chọn (a): đếm số lần gọi nối tiếp, mặc định 20, chỉnh ở từng module gọi. Ghi ở điều 27, 28.
5. Hết lượt gọi nối tiếp thì sao? PO chọn (a): lỗi thường, module tạm dừng. Ghi ở điều 28, 30.
6. Workflow đích đang dừng có cần báo không? PO chọn (a): không báo. Ghi ở điều 16.
7. Cổng ra `out` mang gì? PO chọn (a): chỉ thông tin về job được gọi. Ghi ở điều 14.
8. Nhập hoặc sao chép workflow có module gọi trỏ sang workflow khác? PO chọn (a): giữ nguyên tên thư mục đích, không còn thì báo lỗi cấu hình. Ghi ở điều 4, 29, 36.
9. Tên mã, tên hiển thị, nhóm? PO chốt: mã `run_workflow`, tên hiển thị "Gọi workflow", nhóm "Đầu ra" của bảng module. Ghi ở điều 1, 34. Nhóm "Đầu ra" có sẵn trong `ahw-app` hay chưa: chưa kiểm.
10. Tên thư mục giai đoạn? PO chốt: giữ `docs/specs/G11-module-goi-workflow-khac/`.

## Điểm AI tự điền, cần PO xác nhận ở bước 3

**PO xác nhận ngày 16/12/2026:** nhận ba điểm "Đủ cổng vào (điều 42)", "Không vào giữa `split` và `merge` kiểu `gather` (điều 43)" và "Job vào giữa luồng không tính vào `max_in_flight` (điều 44)". Ba điểm còn lại (nhóm cổng đích, không loại kiểu nào, `ahw trigger` không đổi) chưa hỏi PO, để bước 3.

PO chọn (c) ở câu 1 nhưng chưa nói các điểm dưới đây. AI điền theo hướng an toàn nhất.

- **Nhóm cổng đích (điều 7).** Module đích không có cổng vào thì chọn trong cổng ra. Module đích có cổng vào thì chọn trong cổng vào. Module gọi không ghi vào tên cố định `text`, `file` như `ahw trigger`.
- **Đủ cổng vào (điều 42).** Mã không có khái niệm cổng vào bắt buộc, nên AI coi mọi cổng vào của module đích là bắt buộc. Thiếu một cổng thì module gọi lỗi, không tạo job. Lựa chọn khác: cho module đích chạy với phần có được, như `ahw trigger` hôm nay. AI không chọn vì kết quả tùy từng kiểu module và có kiểu chưa kiểm.
- **Không vào giữa `split` và `merge` kiểu `gather` (điều 43).** Lý do: job kẹt im lặng. Lựa chọn khác: cho vào và ghi rõ là job kẹt. AI không chọn.
- **Job vào giữa luồng không tính vào `max_in_flight` (điều 44).** Đây là hành vi sẵn có của mã. Hệ quả: gọi vào sau module nguồn là đi vòng qua giới hạn của module nguồn đó. PO xác nhận chấp nhận.
- **Không loại kiểu nào (điều 6).** `folder_watch`, `approval`, `write_files` và chính module gọi đều làm đích được. Gọi thẳng vào một module gọi vẫn bị chặn bởi số lần gọi nối tiếp (điều 27, 28).
- **`ahw trigger` không đổi (điều 24, 46).** Các kiểm tra mới chỉ áp cho module gọi.
