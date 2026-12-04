# G1: Việc (bước 5) và soát lệch (bước 6)

Mỗi việc là một GitHub issue, một thẻ trên AHWorkflow board, một PR dưới 400 dòng (`merge_policy.auto_max_lines`). Test của từng việc nằm trong `tests.md` (bước 7); thẻ chỉ vào Ready sau khi `tests.md` được duyệt.

## Việc

| # | Việc | Story | Phụ thuộc |
|---|------|-------|-----------|
| T1 | `types`: kiểu cổng, kiểu con, kiểu plugin khai báo, `can_connect` | 1 | |
| T2 | `model`: đọc `workflow.json`, kiểm tra kiểu dây, vòng, cổng, `schema_version`; `ahw validate` | 1 | T1 |
| T3 | `store`: bố cục thư mục, ghi nguyên tử, hàng đợi trên đĩa (thêm, lấy sang inflight, trả về đầu), khóa `engine.lock` | 14, A8 | |
| T4 | `events` + `context`: kiểu `Event`, ghi `events.jsonl`, bus sự kiện, `Context` dịch vụ theo khóa, đăng ký gỡ được | 10, 15 | |
| T5 | `registry`: mô tả loại khối (cổng, cấu hình), bộ đăng ký; plugin giả `ahw-test-plugin` (bin) | 4 | T1, T4 |
| T6 | Xử lý một job theo 5 bước với `manual_input` và `write_files`; giao hàng di chuyển và chép; giữ đầu ra không dây; `ahw trigger`, `ahw step` | 2, 5, 9, 13, 16 | T2, T3, T4, T5 |
| T7 | Vòng chạy liên tục: mỗi khối một vòng lặp, `concurrency`, nhánh độc lập; `ahw run` | 2, 10 | T6 |
| T8 | Thử lại có nghỉ, tạm dừng khi lỗi, sự kiện `BlockPaused`, `ahw pause` / `ahw resume` | 10, 11, 12, A4 | T7 |
| T9 | Khôi phục sau kill: inflight có và không có `done.json` | 14 | T8 |
| T10 | Khối `process` và `plugin.toml`: stdin/stdout JSON, mã thoát, `timeout`; khối có sẵn và plugin dùng chung bộ đăng ký | 4, A5 | T6 |
| T11 | Khối `if` với CEL: biến `data`, `files`; biên dịch lúc nạp, lỗi lúc chạy là lỗi khối | 1, 6, A3 | T6 |
| T12 | Khối `merge` chế độ nhánh | 8 | T6 |
| T13 | Khối `split` và `merge` chế độ gom: job con, thứ tự, danh sách rỗng, không có Merge gom | 7, A6, A7 | T12 |
| T14 | Khối `folder_watch`: chỉ file mới, chờ đứng yên 2 giây, chép file vào job | 3, A2 | T7 |
| T15 | `ahw job`, 5 workflow mẫu trong `examples/` và test chạy chúng | 15, nghiệm thu | T9, T10, T11, T13, T14 |

Thứ tự làm được song song: T1, T3, T4 cùng lúc; sau T6 thì T7, T10, T11, T12 cùng lúc.

## Soát lệch (bước 6)

Mỗi story và mỗi mục chốt đều có việc và test:

| Story / mục | Việc | Test (`tests.md`) |
|---|---|---|
| 1 Định nghĩa luồng | T1, T2, T11 | T1-*, T2-*, T11-01 |
| 2 Chạy engine, trigger | T6, T7 | T6-01, T7-01 |
| 3 Theo dõi thư mục | T14 | T14-* |
| 4 Khối tiến trình | T5, T10 | T10-* |
| 5 Dữ liệu theo cổng | T6 | T6-02 đến T6-04 |
| 6 If | T11 | T11-* |
| 7 Chia và gom | T13 | T13-* |
| 8 Merge nhánh | T12 | T12-* |
| 9 Ghi file | T6 | T6-05 |
| 10 Lỗi thì tạm dừng | T7, T8 | T7-02, T8-* |
| 11 Tắt khối | T8 | T8-04 |
| 12 Bật lại | T8 | T8-05 |
| 13 Qua 1 nhịp | T6 | T6-06 |
| 14 Kill không mất gì | T3, T9 | T3-*, T9-* |
| 15 Xem job | T4, T15 | T4-02, T15-01 |
| 16 Không tự xóa | T6 | T6-07 |
| A1 run / trigger | T6, T7 | T6-01, T7-01 |
| A2 file mới, đứng yên 2 giây | T14 | T14-* |
| A3 biến CEL | T11 | T11-02 |
| A4 nghỉ khi thử lại | T8 | T8-01 |
| A5 timeout | T10 | T10-04 |
| A6 danh sách rỗng | T13 | T13-03 |
| A7 Chia không có Merge gom | T13 | T13-04 |
| A8 khóa engine | T3 | T3-04 |
| Plugin có sẵn và tiến trình chung bộ đăng ký | T10 | T10-05 |
| Nghiệm thu: 5 workflow mẫu | T15 | T15-02 |

Không thấy lệch giữa spec, plan và việc. Một điểm plan để mở: lệnh `ahw` thấy thay đổi `state/` khi engine đang chạy bằng cách theo dõi thư mục; T7 chọn cách cụ thể.
