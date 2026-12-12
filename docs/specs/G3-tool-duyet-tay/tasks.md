# Tasks G3 (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc một nhánh, một PR vào `staging`. Test mã `W-..` ở `tests.md`.

## Chạy Tool
- **T1.** `plugin.rs`: `expand_args` cho `{{in.*}}`, trường `env`. Test W-01, W-02, W-03.
- **T2.** `plugin.rs`, `registry.rs`: `RunReport` và `outcome`; `EventKind::ToolRun`; `run.log`; cắt 1 MB. Test W-04, W-05, W-06.
- **T3.** `plugin.rs`: hủy theo từng job, Job Object giết cả cây. Test W-07, W-08.
- **T4.** `engine.rs`: `cancel(job)` và `EventKind::Cancelled`; hủy lan tới job con. Test W-09, W-10, W-11.

## Duyệt tay
- **T5.** Khối `approval` (đăng ký, cổng, cấu hình). Test W-12.
- **T6.** `engine.rs`: đỗ job (`state/waiting`), sửa `recover()`, `decide`, ba sự kiện. Test W-13 đến W-18.
- **T7.** `command.rs`, `bin/ahw.rs`: `approve`, `reject`, `pending`, `cancel`, `Actor`. Test W-19, W-20.
- **T8.** `examples/6-approval`, `examples/7-tool-args`. Test W-21.

## Giao diện
- **T9.** Inspector Duyệt tay, chip trạng thái, chuông. Test W-22, W-23.
- **T10.** Inspector Chạy Tool: gợi ý biến, `env`, `ToolRun`, nút Hủy. Test W-24, W-25.
- **T11.** CSS, `strings.rs`, phím tắt, hai theme. Test W-26.
- **T12.** `cargo fmt`, `clippy`, `test`; chạy tay ở bước 9: tối, sáng, 1000 x 640, 3 job chờ duyệt rồi kill ứng dụng; chụp ảnh vào `converge.md`.

## Soát lệch (bước 6)
Spec, plan, tasks khớp: mỗi mục phạm vi A1-7 và B8-16 có việc (A1,2,3 → T1; A4,6 → T2; A5 → T3, T4; B8-10 → T5, T6; B14 → T7; B12,13 → T9; A7 → T10). Không có việc ngoài spec. Chỗ cần xem lại khi làm: (1) T3 phụ thuộc Job Object, nếu không gọn thì hạ tiêu chí 4 và hỏi PO; (2) T2 đổi `RunInput`, rà test khóa trước; (3) ba mục chưa tick của `checklist.md` dùng đề xuất; (4) T6 sửa `recover()`, phải giữ T9 của G1 xanh.
