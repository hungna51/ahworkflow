# Tests G3 (bước 7, bản nháp chờ QA duyệt, **chưa khóa**)

Khi QA duyệt, đổi dòng này thành "đã duyệt và khóa" kèm ngày. Robot viết test code W-.. trước rồi mới viết code; không sửa bảng này, không nới điều kiện để code qua. Test lõi ở `crates/ahw-core/tests/w<số>_*.rs`; giao diện ở `crates/ahw-app/` như G2. Plugin giả: `ahw-test-plugin` có sẵn của G1. Mỗi test dùng thư mục tạm riêng.

| Mã | Test |
|----|------|
| W-01 | `{{in.data}}` chứa khoảng trắng, `"`, `&`, `;`, `$(x)`, xuống dòng đến plugin giả đúng **một** đối số, nguyên văn. |
| W-02 | `{{in.data.a.b}}`, `{{in.files}}`, `{{in.files.0}}` thay đúng; `env` thay cùng cách; biến không có là lỗi khối nêu tên biến, tiến trình không chạy. |
| W-03 | Plugin G1 không có `{{` chạy như cũ: cùng đầu ra, cùng stdin; 100 test G1 vẫn xanh. |
| W-04 | Mã thoát 0, 1, 2: sự kiện `ToolRun` ghi đúng mã, thời lượng và `outcome` (`ok` hoặc `exit`). |
| W-05 | `retry` = 2 và mã thoát 1: chạy đúng 3 lần, rồi khối `PausedError` (hành vi G1) và có 3 sự kiện `ToolRun`. |
| W-06 | stdout và stderr có trong `run.log`; vượt 1 MB mỗi luồng thì `events.jsonl` giữ đầu và cuối, `truncated` đúng, `run.log` giữ toàn văn. |
| W-07 | Công cụ ngủ quá `timeout_s`: bị giết trong 1 giây sau hạn, `outcome=timeout`, job về đầu hàng đợi, khối `PausedError`. |
| W-08 | Hủy job đang chạy: tiến trình và tiến trình con của nó biến mất trong 2 giây; khối không `PausedError`; `outcome=cancelled`. |
| W-09 | Hủy job đang chờ trong hàng đợi: bỏ khỏi hàng đợi, có `Cancelled`, job khác không đổi thứ tự. |
| W-10 | Hủy job cha thì job con `<job>.<n>` cũng `Cancelled`; Merge gom không chờ mãi. |
| W-11 | Hủy giữ nguyên `workspaces/` và `runs/` (không xóa gì). Hủy job không tồn tại là lỗi rõ. |
| W-12 | `approval` đăng ký như khối khác: cổng `in`, `approved`, `rejected`; `validate` nối `approved` vào khối cùng kiểu được, sai kiểu bị từ chối. |
| W-13 | Job tới `approval`: có `AwaitingApproval`, file `waiting`, khối `Running` (không tạm dừng, không lỗi). |
| W-14 | Hai job vào `approval`, chờ cả hai; job thứ ba đi nhánh khác vẫn chạy xong. Mỗi job quyết định độc lập. |
| W-15 | Duyệt: dữ liệu ra `approved`, khối sau nhận đúng job, có `Approved { by }`, file `waiting` mất. |
| W-16 | Từ chối kèm lý do: dữ liệu ra `rejected`, lý do trong `Rejected` và `reason.json`; từ chối không lý do cũng được. |
| W-17 | Kill engine khi có 3 job chờ, mở lại và `recover`: vẫn 3 job chờ, khối không chạy lại, không mất dữ liệu; job inflight thường (không `waiting`) vẫn chạy lại như T9 của G1. |
| W-18 | Duyệt hoặc từ chối lần hai cùng job: lỗi `AlreadyDecided`, không tạo job thừa, hai luồng cùng quyết định một lúc chỉ một thắng. |
| W-19 | `ahw approve`, `reject --reason`, `pending`, `cancel` cho cùng kết quả với gọi lớp lệnh; `pending` liệt kê đúng job và thời điểm tới. |
| W-20 | Nhật ký thao tác ghi `by` là `User` hoặc `Assistant` đúng người gọi. |
| W-21 | `examples/6-approval` và `7-tool-args` chạy ra đúng `expected/`; 5 mẫu cũ không đổi. |
| W-22 | Inspector khối Duyệt tay (in ra HTML): danh sách job chờ (tối đa 200), dữ liệu và file chỉ đọc (không có ô sửa), nút Duyệt, Từ chối, Mở thư mục có `aria-label`; chip "Chờ duyệt (n)" không dùng màu lỗi. |
| W-23 | Chuông có một dòng "chờ duyệt" cho mỗi job tới khối; bấm dòng tới khối; số chưa đọc tính cả loại này. |
| W-24 | Inspector Chạy Tool hiện mã thoát, thời lượng, stdout, stderr của lần chạy; nút Hủy có hỏi xác nhận. |
| W-25 | Ô lệnh có gợi ý đủ biến `{{in.*}}`; `timeout_s`, `retry`, `env` hiện đúng kiểu ô nhập. |
| W-26 | Phần đồ họa mới không có màu cứng ngoài `#ec4899` của nhóm Duyệt tay đặt ở một chỗ; tương phản đủ ở hai theme; mọi điều khiển tới được bằng Tab. |
| W-27 | Test khóa G1 và G2 (T2 đến T15, V1 đến V39, B-01 đến B-08) vẫn xanh; CI xanh. |

## Không khóa ở đây (kiểm ở bước 9)
Chạy app thật: hai theme, 1000 x 640, bàn phím; ba job chờ duyệt rồi kill app; duyệt và từ chối bằng chuột; hủy một công cụ đang chạy. Ghi ảnh vào `converge.md`.
