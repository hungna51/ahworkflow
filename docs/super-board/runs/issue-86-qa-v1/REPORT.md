# QA #86 v1 · head `5f51b36`

| Lệnh | Kết quả | Log |
|---|---|---|
| `cargo fmt --all --check` | xanh | `fmt.log` |
| `cargo clippy --workspace --all-targets -- -D warnings` | xanh | `clippy.log` |
| `cargo test --workspace` | xanh (ahw-app 111/111) | `test.log` |

| AC | Bằng chứng |
|---|---|
| V29-01 | `job_view::tests::v29_01_*` (2 test): khối đã qua, khối đang chờ, lý do dừng, tạm dừng tay, chưa chạy; so với `report::render` (nội dung `ahw job`). `ahw-job-manual.txt`: `ahw job` thật in `passed src; at c, paused: ...`, trùng nội dung `JobView` dựng từ cùng `report::job`. |
| V29-02 | `job_view::tests::v29_02_*`: 11 job con, thứ tự `.1 < .2 < .10 < .11`, cha trước con, 12 nút `job-node`. |
| V29-03 | `job_view::tests::v29_03_*`: job không nhật ký và job chưa từng có đều hiện "Không có dữ liệu", không `alert`/`job-error`. `ahw-job-manual.txt`: CLI báo lỗi NotFound cho job không có nhật ký, giao diện chuyển thành thông báo mềm. |
| (danh sách) | `status::tests::v29_each_job_in_the_list_is_a_button_and_none_is_open_at_first`. |

Ghi chú: card không có nhánh/ảnh chụp giao diện trực tiếp; bằng chứng giao diện là kết xuất SSR trong test (cùng cách các thẻ G2 trước, ví dụ #21). Chạy thử trên cửa sổ thật, hai theme, cửa sổ hẹp thuộc bước 9 (Converge) của G2.

Test gaps (not written, Medium/Low):
- Job rẽ nhánh chờ ở nhiều khối cùng lúc: `report::job` có logic riêng (đã test ở ahw-core), `JobView` chưa có test hiển thị nhiều dòng "Đang ở".
- Bấm lại job đang mở để đóng và làm mới sau sự kiện của engine (`rev`): chưa có test tương tác (SSR không bấm được).
- Khối đã bị xóa khỏi workflow nhưng job còn nhật ký: chưa kiểm.
