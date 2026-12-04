# G1: Bộ test khóa (bước 7)

Trạng thái: **ĐÃ DUYỆT** 2026-12-04 (14 nhóm, 55 test). Khóa từ đây.

Mỗi dòng là một test bắt buộc. Khóa nghĩa là: test phải có, phải qua, và không được xóa hay nới điều kiện để code qua. Robot được thêm test, và được chọn cách viết (tên hàm, API thư viện), miễn là kiểm đúng điều ghi ở đây. Test sai thì quay lại bước 7 và xin duyệt lại.

Vị trí: `crates/ahw-core/tests/<việc>_*.rs`. Mỗi test dùng thư mục tạm riêng (`tempfile`), không đụng `%USERPROFILE%`. Plugin giả là bin `ahw-test-plugin`, gọi qua `CARGO_BIN_EXE_ahw-test-plugin`.

## T1 Kiểu cổng
- **T1-01** Cùng kiểu nối được: text→text, json→json, file→file, folder→folder.
- **T1-02** Kiểu con vào kiểu cha nối được: image→file; kiểu plugin `dxf` khai báo cha `file` thì dxf→file.
- **T1-03** Ngược lại không được: file→image, text→json, json→text, file→folder.
- **T1-04** Kiểu plugin khai báo cha không tồn tại bị từ chối.

## T2 Đọc và kiểm tra workflow
- **T2-01** `workflow.json` hợp lệ đọc được, giữ đúng khối, cổng, dây, vị trí.
- **T2-02** Dây sai kiểu bị từ chối, lỗi nêu tên dây và hai kiểu.
- **T2-03** Đồ thị có vòng bị từ chối, lỗi nêu các khối trong vòng.
- **T2-04** Dây tới cổng hoặc khối không tồn tại bị từ chối, lỗi nêu tên.
- **T2-05** `schema_version` lớn hơn engine bị từ chối; bằng thì đọc được.
- **T2-06** `ahw validate <wf>` thoát 0 khi hợp lệ, khác 0 kèm lý do khi không.

## T3 Lưu trữ
- **T3-01** Ghi nguyên tử: giả lập lỗi giữa chừng thì file đích vẫn là bản cũ hoặc bản mới, không bao giờ dở dang.
- **T3-02** Hàng đợi giữ thứ tự thêm vào, kể cả sau khi đóng và mở lại.
- **T3-03** Lấy job chuyển nó sang inflight; trả về thì job đứng **đầu** hàng đợi.
- **T3-04** Engine thứ hai trên cùng workflow nhận lỗi khóa (`engine.lock`) và không chạm vào hàng đợi.

## T4 Sự kiện và Context
- **T4-01** Sự kiện phát lên bus tới mọi người nghe đang đăng ký.
- **T4-02** Sự kiện của một job được ghi thêm vào `runs/<job>/events.jsonl`, mỗi dòng một JSON có thời gian; file cũ không bị ghi đè.
- **T4-03** Bỏ (drop) đăng ký thì người nghe và dịch vụ đó bị gỡ, không nhận sự kiện nữa.

## T6 Xử lý job
- **T6-01** `ahw trigger <wf> <khối> --text "x"` khi engine chưa chạy: tạo job trong hàng đợi, in mã job, không xử lý.
- **T6-02** Đầu ra có một dây được **di chuyển**: có ở `in/` khối sau, không còn ở `out/` khối trước.
- **T6-03** Một cổng ra nối hai khối: cả hai khối nhận nội dung giống hệt nhau.
- **T6-04** Cổng ra không có dây: dữ liệu còn nguyên ở `out/` của khối tạo ra nó.
- **T6-05** Khối Ghi file chép dữ liệu nhận được vào thư mục đích, nội dung đúng từng byte.
- **T6-06** `ahw step`: với 2 job chờ ở mỗi khối, một nhịp xử lý đúng một job ở mỗi khối.
- **T6-07** Sau khi job đi hết luồng, mọi `workspaces/<khối>/<job>/` và `runs/<job>/` vẫn còn.

## T7 Chạy liên tục
- **T7-01** `ahw run` đang chạy thì job tạo bằng `ahw trigger` được xử lý tới cuối luồng mà không cần lệnh nào khác.
- **T7-02** Hai nhánh độc lập: một nhánh có khối lỗi, nhánh kia vẫn đưa job tới cuối.
- **T7-03** Khối có `concurrency = 3` chạy cùng lúc tối đa 3 job (đo bằng plugin giả ghi thời điểm vào ra).

## T8 Lỗi, tạm dừng, bật lại
- **T8-01** `retry = 2`: plugin lỗi 2 lần rồi qua thì job qua, khối không tạm dừng; khoảng nghỉ giữa các lần ≥ 1s rồi ≥ 2s.
- **T8-02** Lỗi quá `retry`: khối sang `paused_error`, phát `BlockPaused`, job lỗi đứng đầu hàng đợi của khối đó.
- **T8-03** Khi khối tạm dừng: khối phía trước vẫn xử lý job mới, job mới xếp hàng ở khối tạm dừng, khối phía sau không nhận gì.
- **T8-04** `ahw pause <wf> <khối>`: khối sang `paused_manual`, hàng đợi giữ nguyên, không xử lý thêm.
- **T8-05** `ahw resume` sau lỗi đã sửa: khối xử lý hết hàng đợi **theo đúng thứ tự** đã xếp.

## T9 Khôi phục sau kill
- **T9-01** Kill tiến trình `ahw run` khi một job đang ở inflight chưa có `done.json`: chạy lại thì job được xử lý lại ở đúng khối đó, khối trước không chạy lại.
- **T9-02** Kill khi job đã có `done.json` nhưng chưa giao xong: chạy lại thì giao tiếp, khối sau nhận đúng một bản, khối đó không chạy lại.
- **T9-03** Sau kill và chạy lại: trạng thái tạm dừng và thứ tự hàng đợi giữ nguyên.

## T10 Khối tiến trình và plugin
- **T10-01** Plugin nhận đúng JSON đầu vào qua stdin và chạy trong `workspaces/<khối>/<job>/`.
- **T10-02** Plugin trả JSON đầu ra qua stdout thì khối sau nhận đúng dữ liệu.
- **T10-03** Mã thoát khác 0, hoặc stdout không phải JSON hợp lệ: tính là lỗi khối; stderr có trong nhật ký.
- **T10-04** Plugin chạy quá `timeout` bị dừng và tính là lỗi.
- **T10-05** Một loại khối khai báo trong `plugin.toml` và một khối có sẵn cùng xuất hiện trong bộ đăng ký, cùng kiểu mô tả, cùng được engine chạy như nhau.

## T11 If với CEL
- **T11-01** Biểu thức sai cú pháp bị từ chối lúc nạp workflow.
- **T11-02** `data.so_tam > 5 && data.vat_lieu == "SUS"` đưa job sang `true` hoặc `false` đúng với dữ liệu; `files` chứa tên file của job.
- **T11-03** Biểu thức lỗi lúc chạy (thiếu trường): khối lỗi và tạm dừng như mọi khối khác.

## T12 Merge nhánh
- **T12-01** Merge hai cổng: chỉ chạy khi job có dữ liệu ở cả hai cổng; có một cổng thì chờ.
- **T12-02** Kết quả gộp chứa dữ liệu của cả hai cổng, đúng cổng.

## T13 Chia và gom
- **T13-01** Chia json mảng 10 phần tử ra 10 job con `<job>.1` đến `<job>.10`; thư mục thì một job con mỗi file, theo thứ tự tên.
- **T13-02** Merge gom chờ đủ 10 job con rồi gộp **đúng thứ tự** thành một gói cho job cha, kể cả khi các job con xong không theo thứ tự.
- **T13-03** Danh sách rỗng: không có job con, Merge gom nhận gói rỗng và đi tiếp.
- **T13-04** Chia không có Merge gom phía sau: `validate` cảnh báo nhưng thoát 0, job con đi tới cuối.
- **T13-05** Một job con lỗi: khối của nó tạm dừng, Merge gom vẫn chờ, bật lại xong thì job cha đi tiếp.

## T14 Theo dõi thư mục
- **T14-01** File có sẵn lúc engine bật không tạo job.
- **T14-02** File mới tạo một job sau khi đứng yên 2 giây; file đang ghi dở (kích thước còn đổi) chưa tạo job.
- **T14-03** File được chép vào job; file gốc còn nguyên chỗ cũ.

## T15 Xem job và workflow mẫu
- **T15-01** `ahw job <wf> <job>` in các khối job đã qua, khối hiện tại, và lý do nếu đang dừng; với job có job con thì liệt kê job con.
- **T15-02** 5 workflow trong `examples/` (dây chuyền thẳng, nhánh If, Merge nhánh, Chia rồi gom, khối cố ý lỗi) đều `validate` được và chạy ra kết quả mong đợi ghi trong `examples/<tên>/expected/`.

T5 (bộ đăng ký) không có test riêng: T10-05 và mọi test T6 trở đi kiểm nó.
