# G11: Module gọi workflow khác (bước 1)

Trạng thái: **PO duyệt bước 1 (Specify) ngày 16/12/2026, qua việc gộp PR 434. Tiếp theo: bước 2 (Clarify), các câu hỏi mở ở cuối tài liệu chưa có câu trả lời.**

Nguồn: nhu cầu từ plugin Teams (repo `hungna51/ahw-plugin-teams`). `specs/plugin-teams.md` mục DV10: một workflow gọi thẳng được workflow khác và truyền dữ liệu sang, job mới vào ở module đầu vào của workflow được gọi và tính vào giới hạn của module đó, một workflow gọi được chính nó, job gọi không chờ job được gọi. Mục CP8: vòng sửa rồi gửi check lại làm bằng workflow gọi lại chính nó, vì AHW không cho nối vòng trong một workflow. Mục KH6: module dựng sẵn để một workflow gọi workflow khác, truyền dữ liệu có cấu trúc và nhiều tệp. `specs/plugin-teams-plan.md` mục 8, dòng KH6 và ghi chú "`run_workflow` không chờ: job gọi kết thúc ngay sau khi gọi, nên vòng sửa (CP8) không tự khóa mình ở giới hạn 1". Phía AHW: `docs/specs/G7-tien-trinh-nghe-cua-plugin/spec.md` điều 15 ghi "Job từ workflow khác đi vào module nguồn thuộc spec module gọi workflow khác", và G7, G8 đều để việc này ở "Ngoài phạm vi".

Trong tài liệu này "module" là thứ đặt trên canvas (trong code là `block`), theo G6a. "Module gọi" là module mới của spec này. "Workflow đích" và "module đích" là nơi job mới được tạo. "Job gọi" là job đang đi qua module gọi. "Job được gọi" là job mới ở workflow đích.

## Mục tiêu

Một workflow tạo được job ở một workflow khác, hoặc ở chính nó, bằng một module dựng sẵn đặt trên canvas:

- job gọi **đưa dữ liệu có cấu trúc (JSON) và nhiều tệp** sang job được gọi;
- job gọi **không chờ** job được gọi, nó đi tiếp ngay;
- job được gọi **vào ở một module đầu vào** của workflow đích, kể cả module nguồn của plugin, và khi đó chịu giới hạn `max_in_flight` của module nguồn như mọi job khác của module đó;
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
- **Chưa kiểm:** `recover` đưa job đang chạy dở về hàng đợi thế nào (mới đọc một phần). Giao diện (bảng module, bảng thuộc tính) ở `ahw-app`. Cách `Queue` ghi tệp khi hai tiến trình cùng ghi. Lệnh `ahw trigger` có chặn thêm kiểu module nào ngoài `refuse_source` không. Hàm chạy của module nguồn của plugin.

## Phạm vi

### A. Module gọi

1. Có một kiểu module dựng sẵn mới, mã `run_workflow`. Nó có hai cổng vào: `data` (kiểu `json`) và `files` (kiểu `file`, nhận nhiều tệp). Nó có một cổng ra `out` (kiểu `json`).
2. Cấu hình của module gọi gồm: workflow đích, module đích, cổng nhận dữ liệu và cổng nhận tệp của module đích.
3. Workflow đích là một workflow trong thư mục dữ liệu của ứng dụng, hoặc giá trị riêng "chính workflow này".
4. Workflow đích khác workflow hiện tại được ghi nhớ theo tên thư mục của nó. Đổi tên hiển thị của workflow đích không làm hỏng module gọi.
5. "Chính workflow này" luôn trỏ vào workflow chứa module gọi, kể cả sau khi workflow được nhập hoặc sao chép sang thư mục khác.
6. Module đích phải là module đầu vào: `manual_input`, hoặc module nguồn của một plugin. Module kiểu khác không chọn được.
7. Cổng nhận dữ liệu là một cổng ra kiểu `json` hoặc `text` của module đích. Cổng nhận tệp là một cổng ra kiểu tệp của module đích. Mỗi mục được để trống. Module đích chỉ có một cổng phù hợp thì cổng đó được chọn sẵn.
8. Cổng `data` hoặc `files` của module gọi không nối dây thì phần đó không được truyền. Không nối cả hai thì job được gọi vẫn được tạo, không mang gì.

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
24. `ahw trigger` vào module nguồn **vẫn bị từ chối** như G7 điều 15. Chỉ module gọi đưa được job từ ngoài vào module nguồn.

### D. Gọi chính nó và chuỗi gọi

25. Module gọi trỏ vào chính workflow chứa nó là hợp lệ. Kiểm tra "không nối vòng" của workflow không tính lời gọi này là một vòng.
26. Workflow gọi chính nó, module đích là module nguồn có `max_in_flight` bằng 1: job được gọi chờ trong hàng đợi và bắt đầu chạy sau khi job gọi kết thúc. Không bên nào kẹt.
27. Mỗi job mang một **số lần gọi nối tiếp**. Job không do module gọi tạo có số 0. Job được gọi có số của job gọi cộng 1, kể cả khi đi qua nhiều workflow. Job con do `split` sinh ra mang số của job cha.
28. Module gọi có cấu hình "số lần gọi nối tiếp tối đa", mặc định 20. Job có số đã bằng giới hạn tới module gọi: không tạo job mới, module gọi lỗi kèm lý do nêu con số. Nhờ vậy một vòng gọi sai không chạy vô hạn.

### E. Lỗi cấu hình và trường hợp biên

29. Các trường hợp sau làm module gọi **lỗi tại lúc job tới**, kèm lý do nêu đúng tên, và không tạo job nào: chưa chọn workflow đích hoặc module đích, workflow đích không còn (đã xóa hoặc chuyển đi), `workflow.json` của workflow đích không đọc được hoặc không hợp lệ, module đích không còn trong workflow đích, module đích không còn là module đầu vào, cổng đã chọn không còn hoặc đã đổi kiểu.
30. Lỗi ở điều 29 là lỗi thường của module: theo `retry`, hết lượt thì module tạm dừng vì lỗi. Sau khi người dùng sửa cấu hình và bấm tiếp tục, job đang đứng ở module gọi chạy lại và tạo job.
31. Không tạo job dở dang: job được gọi chỉ vào hàng đợi sau khi mọi dữ liệu và tệp của nó đã chép xong. Chép lỗi giữa chừng (hết đĩa, tệp bị khóa) thì module gọi lỗi và workflow đích không có job nào từ lần gọi đó.
32. Không tạo job trùng: một job đi qua một module gọi tạo nhiều nhất một job được gọi, kể cả khi engine bị dừng ở bất kỳ điểm nào trong lúc gọi rồi chạy lại, và kể cả khi module gọi được thử lại.
33. Không đặt giới hạn riêng cho kích thước hay số tệp truyền sang. Thời gian chép tính vào thời gian chạy của module gọi.

### F. Giao diện và dòng lệnh

34. Module gọi có trong bảng module và kéo được vào canvas như mọi module dựng sẵn.
35. Bảng thuộc tính của module gọi có: ô chọn workflow đích (danh sách các workflow trong thư mục dữ liệu, thêm mục "Chính workflow này"), ô chọn module đích (chỉ liệt kê module đầu vào của workflow đã chọn), hai ô chọn cổng, và ô "Số lần gọi nối tiếp tối đa".
36. Khi workflow đích hoặc module đích đã chọn không còn, bảng thuộc tính báo ngay tại ô đó, trước khi có job nào chạy.
37. Module gọi trên canvas hiện tên workflow đích và tên module đích.
38. Thêm, sửa module gọi làm được qua lớp lệnh chung, nên dòng lệnh `ahw` và trợ lý làm được như giao diện.
39. Chữ mới trên giao diện dùng "module", không dùng "khối". Điều khiển mới dùng được bằng bàn phím và có tên truy cập. Hiển thị đúng ở theme sáng, theme tối và cửa sổ rộng 375 px.
40. Có một workflow mẫu trong `examples/` dùng module gọi, gồm một lời gọi sang workflow khác và một lời gọi chính nó có điểm dừng.

## Ngoài phạm vi

- Chờ job được gọi xong rồi lấy kết quả về (gọi kiểu hàm con). Job gọi không bao giờ chờ.
- Hủy dây chuyền: hủy job gọi thì hủy theo job được gọi.
- Tự chạy workflow đích khi nó đang dừng. Cảnh báo trên giao diện rằng workflow đích đang dừng.
- Job được gọi vào ở module không phải module đầu vào (ví dụ vào giữa luồng).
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

## Câu hỏi mở (bước 2), kèm đề xuất của AI

1. **Module đích được là những kiểu nào?**
   - (a) Chỉ `manual_input` và module nguồn của plugin.
   - (b) Mọi module không có cổng vào, gồm cả `folder_watch`.
   - (c) Bất kỳ module nào, như `Engine::trigger` hôm nay cho phép.
   - Đề xuất: (a). Lý do: đủ cho nhu cầu đã nêu. `folder_watch` có nghĩa riêng là "tệp xuất hiện trong thư mục". Vào giữa luồng làm job thiếu dữ liệu của các module trước đó.

2. **Chọn cổng đích thế nào?**
   - (a) Người dùng chọn cổng nhận dữ liệu và cổng nhận tệp trong bảng thuộc tính, có chọn sẵn khi chỉ có một cổng phù hợp (điều 7).
   - (b) Theo tên: module đích phải có cổng tên `data` và `files`.
   - (c) Module gọi có cổng vào động, mỗi cổng ra của module đích thành một cổng vào của module gọi.
   - Đề xuất: (a). Lý do: `manual_input` có cổng tên `text` và `file`, module nguồn của plugin có tên cổng do plugin đặt, nên (b) không dùng được. (c) cần cổng động, lõi chưa có.

3. **Tiến trình nghe của plugin có cần biết về job được gọi vào module nguồn của nó không?**
   - (a) Không (điều 22). Plugin biết qua chính dữ liệu của job khi các module của nó chạy.
   - (b) Có: thêm một dòng giao thức mới báo job vào và job xong.
   - Đề xuất: (a). Lý do: `specs/plugin-teams.md` DV3 đã ghi job do workflow gọi luôn được tạo, không cần plugin lọc trùng. Thêm dòng giao thức là đổi G7 đã khóa test.

4. **Giới hạn chống gọi vô hạn (điều 27, 28): con số và cách tính?**
   - (a) Đếm số lần gọi nối tiếp, mặc định 20, chỉnh ở từng module gọi.
   - (b) Như (a) nhưng mặc định 50.
   - (c) Không giới hạn, dựa vào `max_in_flight` và người dùng tự dừng.
   - Đề xuất: (a). Lý do: `max_in_flight` chỉ hạn chế số job cùng lúc, không ngăn một vòng gọi chạy mãi và tốn tiền AI. Vòng sửa có người check ở giữa hiếm khi quá 20 lượt. Con số 20 do AI đặt, chưa có nguồn.

5. **Module gọi lỗi vì hết lượt gọi nối tiếp (điều 28) thì nên tạm dừng module hay cho job đi ra một cổng riêng?**
   - (a) Lỗi thường, module tạm dừng, người dùng thấy và xử lý.
   - (b) Thêm cổng ra `limit` để workflow tự xử lý (ví dụ báo người).
   - Đề xuất: (a). Lý do: phạm vi nhỏ nhất. Thêm cổng sau không phá workflow cũ.

6. **Workflow đích đang dừng (điều 16): có cần báo cho người dùng không?**
   - (a) Không báo. Job nằm trong hàng đợi của workflow đích, người dùng thấy ở đó.
   - (b) Module gọi hiện một dấu cảnh báo "workflow đích đang dừng".
   - (c) Module gọi lỗi khi workflow đích không chạy.
   - Đề xuất: (a). Lý do: giống `ahw trigger` hôm nay. (c) làm hỏng trường hợp hợp lệ là dừng workflow đích để sửa rồi chạy lại.

7. **Cổng ra `out` (điều 14) mang gì?**
   - (a) Chỉ thông tin về job được gọi.
   - (b) Thông tin đó cộng nguyên giá trị `data` đã nhận, để các module sau dùng tiếp.
   - Đề xuất: (a). Lý do: nhỏ nhất. Module sau cần `data` thì nối dây từ chính nguồn của `data`.

8. **Nhập hoặc sao chép một workflow có module gọi trỏ sang workflow khác thì sao?**
   - (a) Giữ nguyên tên thư mục đích. Không còn thì module gọi báo lỗi cấu hình (điều 29, 36).
   - (b) Hỏi người dùng chọn lại lúc nhập.
   - Đề xuất: (a). Lý do: không thêm màn hình mới. Lỗi đã hiện rõ ở bảng thuộc tính.

9. **Tên mã và tên hiển thị của module.**
   - Mã `run_workflow` (tên plugin Teams đang dùng trong plan của nó) hay `call_workflow`. Tên hiển thị "Gọi workflow".
   - Đề xuất: `run_workflow`, "Gọi workflow", đặt ở nhóm "Đầu ra" của bảng module. Lý do: khớp tài liệu đã có. Nhóm của bảng module chưa kiểm trong `ahw-app`, PO chốt.

10. **Tên thư mục giai đoạn là G11?**
    - Đề xuất: `docs/specs/G11-module-goi-workflow-khac/`. Lý do: theo số PO giao. Các số G9, G10 chưa thấy trong `docs/specs/`, PO xác nhận thứ tự.
