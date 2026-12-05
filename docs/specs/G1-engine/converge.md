# G1: So code với spec (bước 9)

Trạng thái: **NHÁP** (robot soát xong, chờ người đọc).
Soát trên nhánh `staging` tại `8d4cda6`, ngày 2026-12-05. Nguồn đối chiếu: `spec.md`, `plan.md`, `tasks.md`, `tests.md`.

## Kết quả kiểm

| Việc kiểm | Kết quả |
|---|---|
| `cargo fmt --all --check` | qua |
| `cargo clippy --workspace --all-targets -- -D warnings` | qua |
| `cargo test --workspace` | 100 test qua, 0 lỗi, 0 bị bỏ qua |
| 55 test khóa trong `tests.md` | đủ 55: mỗi mã `Tn-mm` có một hàm test tên `tn_mm_*` |
| `tests.md` có bị sửa sau khi duyệt không | không: file chỉ có một commit (`b6715a7`, PR #6) |
| 5 workflow mẫu bằng `ahw validate` | cả 5 in `ok` |
| CI từng PR của G1 (#23 đến #39) | xanh trước khi merge |

Ngoài 55 test khóa còn có test do QA và robot thêm (`*_qa.rs`, test đơn vị trong `src/`). Theo quy tắc ở `tests.md`, được thêm, không được bớt.

## Câu chuyện người dùng

| # | Story | Chỗ chứng minh | Còn thiếu |
|---|---|---|---|
| 1 | Định nghĩa luồng, từ chối luồng sai | `model.rs`, `types.rs`; T1-01 đến T1-04, T2-01 đến T2-06, T11-01 | không |
| 2 | `ahw run`, `ahw trigger` | `bin/ahw.rs` (có `--text`, `--file`); T6-01, T7-01 | không |
| 3 | Theo dõi thư mục | `engine.rs` (chờ `settle_ms`, mặc định 2000 ở `registry.rs`); T14-01 đến T14-03 | không |
| 4 | Khối tiến trình | `plugin.rs`; T10-01 đến T10-05 | không |
| 5 | Dữ liệu đi theo cổng (di chuyển, chép, giữ lại) | `engine.rs`; T6-02 đến T6-04 | không |
| 6 | If với CEL | `registry.rs` (biến `data`, `files`); T11-01 đến T11-03 | không |
| 7 | Chia và gom | `registry.rs` (`split_items`, `gathered`), `engine.rs`; T13-01 đến T13-05 | không |
| 8 | Merge nhánh | `registry.rs`, `engine.rs`; T12-01, T12-02 | không |
| 9 | Ghi file | `registry.rs` (`write_files`); T6-05 | không |
| 10 | Lỗi thì tạm dừng | `engine.rs` (`execute_with_retry`); T7-02, T8-01 đến T8-03 | không |
| 11 | Tắt khối bằng tay | `ahw pause`; T8-04 | không |
| 12 | Bật lại | `ahw resume`; T8-05 | không |
| 13 | Qua 1 nhịp | `ahw step`; T6-06 | không |
| 14 | Tắt giữa chừng không mất gì | `store.rs`, `engine.rs`; T3-01 đến T3-04, T9-01 đến T9-03 | xem lưu ý 2 |
| 15 | Xem job | `report.rs`, `events.rs`; T4-02, T15-01 | không |
| 16 | Không tự xóa | T6-07 | không |

## Mục chốt ở bước 4

| # | Chốt | Chỗ chứng minh |
|---|---|---|
| A1 | `ahw run` tách khỏi `ahw trigger` | `bin/ahw.rs`; T6-01, T7-01 |
| A2 | Chỉ file mới, đứng yên 2 giây, chép vào job | T14-01 đến T14-03 |
| A3 | Biến CEL `data`, `files` | `registry.rs`; T11-02 |
| A4 | Nghỉ 1s, 2s, 4s… tối đa 60s; `retry` mặc định 0 | `engine.rs` (`backoff`, có test đơn vị); T8-01 |
| A5 | `timeout` mặc định 10 phút | `plugin.rs` (`DEFAULT_TIMEOUT_S = 600`); T10-04 |
| A6 | Danh sách rỗng đi tiếp với gói rỗng | T13-03 |
| A7 | Chia không có Merge gom: chỉ cảnh báo | `model.rs` (`warnings`); T13-04 |
| A8 | Một engine mỗi workflow | `store.rs` (`engine.lock`); T3-04 |

## Tiêu chí nghiệm thu

| Tiêu chí | Chỗ chứng minh | Còn thiếu |
|---|---|---|
| Workflow mẫu gồm thẳng, If, Merge nhánh, Chia rồi gom, khối lỗi | `examples/1-chain` đến `5-broken`, `t15_examples.rs` (T15-02) | không |
| Test phủ các hành vi liệt kê | 55 test khóa, mục trên | không |
| Plugin có sẵn và plugin tiến trình dùng chung bộ đăng ký | T10-05, `registry.rs` | không |
| CI xanh | CI từng PR xanh; kiểm cục bộ trên `staging` xanh | CI chưa chạy trên chính `staging` (xem lưu ý 4) |

## Lưu ý và việc còn lại

1. **Chú thích cũ trong code (đã sửa).** `registry.rs` từng ghi "the other built-in runners are stubs" dù cả 7 khối có sẵn (`manual_input`, `folder_watch`, `process`, `if`, `split`, `merge`, `write_files`) đã có hàm chạy thật. Đã đổi chú thích; nhánh `_` cuối hàm `runner` giữ nguyên, chỉ bắt tên khối lạ.
2. **T9-02 không kill tiến trình thật.** Story 14 nói kill giữa lúc chạy. T9-01 và T9-03 kill một `ahw run` thật; T9-02 (kill giữa `done.json` và giao xong) dựng sẵn trạng thái trên đĩa mà kill để lại, vì không thể canh đúng khoảnh khắc đó. Lý do ghi ở đầu `t9_recover.rs`. Bộ test khóa không cấm, nhưng người duyệt nên biết.
3. **Test có chờ thật.** 9 file test dùng `sleep` hoặc `Duration`, có chỗ chờ tới 3 giây (T14). Có thể chập chờn trên máy rất chậm; chưa đo.
4. **CI không chạy khi đẩy vào `staging`.** `ci.yml` chỉ chạy cho pull request và đẩy vào `main`. Mỗi PR của G1 đã chạy CI trước khi merge, nhưng kết quả trộn của cả `staging` chưa có một lần CI riêng. PR `staging` vào `main` sẽ chạy.
5. **Chưa chạy tay `ahw run` trên 5 luồng mẫu.** Tôi chỉ chạy `ahw validate` và `cargo test` (trong đó T15-02 chạy 5 mẫu qua `ahw`). Chưa thử `ahw run` liên tục bằng tay.
6. **Ngoài G1, đã nêu trong spec.** Giao diện (G2), Cron và Duyệt tay (G3), Phòng AI (G4), plugin từ kho, Đơn hàng, Files, dọn dữ liệu cũ (G5).

## Kết luận

Mọi story và mục chốt đều có code và test chứng minh; không có mục nào trong spec bị bỏ sót. Còn một việc nhỏ: chạy CI trên `staging` khi vào `main` (lưu ý 4). Chú thích cũ đã sửa (lưu ý 1). Chờ người đọc rồi bỏ chữ NHÁP.
