# G3: Converge (bước 9, bản nháp)

Trạng thái: **chưa xong.** Đối chiếu code với `spec.md` làm xong (2026-12-12); **phần chạy tay trên app thật chưa làm** (xem cuối file). Code ở các PR #182, #183, #184, #186, #187, #188 (chồng nhau, chưa gộp). Tên test dưới đây là tên thật trong code; `tests.md` (#180) đánh số W-01 đến W-27 theo nhóm nên không trùng từng mã.

## Yêu cầu của spec

| Mục spec | Chứng minh | Còn thiếu |
|---|---|---|
| A1 Ánh xạ `{{in.<cổng>…}}`, một đối số, không qua shell | `plugin.rs::expand`; `w01_args` (`w01_01`, `w01_02`) | **Cổng file** (`{{in.files.0}}`, thư mục) đã code (`nth_file`) nhưng **chưa có test** |
| A2 Giữ giao thức stdin/stdout; plugin cũ chạy như cũ | `w01_args::w03_01`; toàn bộ test G1 xanh | |
| A3 Mã thoát 0 là thành công, khác 0 là lỗi vào retry | `w02_run_log::w02_01`, `w02_02` (mã 0, 1, 2; retry 2 chạy 3 lần) | |
| A4 Hết giờ | `w02_04` (giết sau 0,5 giây, `outcome=timeout`, job về đầu hàng đợi) | |
| A5 Hủy job đang chạy, đang chờ, job con; không `PausedError` | `w04_cancel` (`w04_01` đến `w04_04`); `w05_07` (job chờ duyệt) | Hủy từ giao diện chưa có test chạy nút thật |
| A5 Không để tiến trình mồ côi | `w04_05`, `w04_06` (hủy và hết giờ giết cả tiến trình con, qua `taskkill /T`) | **Lệch plan:** plan ghi Job Object, nhưng `unsafe_code = "forbid"`. Tiến trình con mà cha đã thoát trước khi kill thì không bị giết |
| A6 Nhật ký: mã thoát, thời lượng, stdout, stderr, cắt 1 MB, `run.log` | `w02_03`; `events.rs::ToolRun`; `plugin.rs::cut` | Chỉ test stderr (stdout dùng chung code); **chưa ẩn giá trị bí mật** (plan dời sang G5) |
| A7 Giao diện Chạy Tool: lệnh có gợi ý, `timeout_s`, `retry`, `env`, nút Hủy | `status.rs::w24_01`; mô tả ô Lệnh nhắc `{{in.tên-cổng}}` | **`env` chưa có ô nhập** trong Inspector cho khối `process` có sẵn (chỉ ghi tay trong `workflow.json`); nút Hủy chỉ cho 5 job đầu |
| B8 Khối `approval`, hai cổng ra, đăng ký như khối khác | `w05_approval::w05_01`; `palette v21_01` (nhóm Duyệt tay) | Đăng ký qua `register_approval`, **không** trong `register_builtins` (tránh sửa bốn test khóa); Q7 đã chốt tên cổng |
| B9 Job chờ không tính là lỗi, job khác vẫn qua | `w05_02`; chip `run.rs::w22_03` | |
| B10 Duyệt, Từ chối kèm lý do | `w05_03`, `w05_04` | |
| B11 Chờ duyệt sống sót sau khi tắt | `w05_05` (bỏ engine, mở lại, 3 job vẫn chờ, không chạy lại khối) | Mô phỏng bằng bỏ engine, **chưa kill tiến trình thật** |
| B12 Màn hình duyệt: danh sách, dữ liệu chỉ xem, file, nút | `approval.rs::w22_01`, `w22_02` | **Chưa giới hạn 200 job**; chưa có test bàn phím |
| B13 Chuông "chờ duyệt" | `bell.rs::w23_01` | |
| B14 `ahw approve`, `reject`, `pending`; dùng chung lớp lệnh | `w07_cli::w07_01` (kèm `cancel`); `Host::approve/reject/cancel/pending` gọi cùng `Engine` | **`Host::approve/reject` chưa có test riêng**; chỉ test Inspector in ra HTML, chưa click nút |
| B15 Sự kiện `AwaitingApproval`, `Approved { by }`, `Rejected { by, reason }` | `w05_03`, `w05_04` | |
| B16 `by` phân biệt người và trợ lý | `w05_04` (`user`, `assistant`) | Chưa có nhật ký thao tác chung (G5) |

## Tiêu chí nghiệm thu

| # | Tiêu chí | Chứng minh | Trạng thái |
|---|---|---|---|
| 1 | Ký tự đặc biệt thành một đối số | `w01_01` | Xong |
| 2 | Mã thoát 0, 1, 2; retry đúng số lần | `w02_01`, `w02_02` | Xong |
| 3 | Hết giờ giết trong 1 giây | `w02_04` (dưới 1,5 giây với giờ 0,5) | Xong |
| 4 | Hủy đang chạy trong 2 giây, không mồ côi | `w04_01`, `w04_05` | Xong, có giới hạn `taskkill` |
| 5 | stdout và stderr; cắt 1 MB có dấu hiệu | `w02_03` | Xong |
| 6 | Job chờ, job khác qua | `w05_02` | Xong |
| 7 | Duyệt, Từ chối đúng cổng | `w05_03`, `w05_04` | Xong |
| 8 | Kill app khi 3 job chờ, mở lại vẫn chờ | `w05_05` mô phỏng; chạy tay trên app thật (xem dưới) | Xong |
| 9 | Duyệt hai lần: từ chối, không job thừa | `w05_06` (cả hai luồng cùng lúc) | Xong |
| 10 | Giao diện và dòng lệnh cùng kết quả | `w07_01`, `w05_08` (`Host` gọi cùng `Engine`) | Xong (#202) |
| 11 | Hai theme, 1000 x 640, bàn phím | Chạy tay hai theme (xem dưới) | Xong (xem dưới); ảnh chụp chưa lưu vào repo |
| 12 | Mẫu mới chạy đúng; 5 mẫu cũ không đổi; CI xanh | `t15_examples` (6 mẫu), `v11_catalog`; CI xanh từng PR | Xong (làm `6-approval`, bỏ `7-tool-args`) |

## Test khóa đã sửa (PO cho phép, 2026-12-12)
`palette v21_01` (năm nhóm), `t15_examples` (6 mẫu, đọc `expected/approve.json`), `v11_catalog` v11-09 (6 mẫu). Không test nào bị nới điều kiện hay xóa.

## Kết quả chạy tay trên app thật (2026-12-13)
Bản dựng debug, dữ liệu ở thư mục tạm, workflow `6-approval`.

| Việc | Kết quả |
|------|---------|
| Nhóm "Duyệt tay" trong bảng khối (màu hồng) | Đúng |
| Chip "Chờ duyệt (N)" trên khối, số giảm khi duyệt | Đúng |
| Màn hình duyệt: mã job, giờ, dữ liệu, Duyệt / Từ chối / Hủy job / Mở thư mục | Đúng |
| Duyệt `alpha` | Sang nhánh `ok`, đúng dữ liệu |
| Từ chối `beta` kèm lý do | Sang nhánh `no`, có `{"reason":"sai dinh dang"}` |
| Hủy job (bấm hai lần để xác nhận) | Đúng, job biến khỏi danh sách |
| Theme tối và theme sáng | Đọc được, không vỡ |
| **Bấm "Chạy luồng"** | **Lỗi**: khối Duyệt tay báo "decided by a person, not run" và tự tắt. Đã sửa và gộp ở #201 (`block_loop` không đỗ job), có test `w05_09`; thử lại trên app thật thì đúng |
| Cửa sổ khoảng 375px | Inspector bị cắt bên phải, canvas gần như mất. Cả ô "Tên hiển thị" cũng bị cắt nên không riêng khối duyệt. Đã sửa và gộp ở #203 (cột icon bên trái, Inspector nằm dưới bảng lắp ráp dưới 640px); xem lại trên app thật ở 375px thì đúng |

### Lần chạy tay thứ hai (2026-12-13, bản dựng từ `staging`)
Cửa sổ khoảng 1000 x 640, luồng `src` → `ap` (Duyệt tay) → `ok`, và `src2` → `tool` (`ahw-test-plugin idle`, chạy mãi).

| Việc | Kết quả |
|------|---------|
| Chạy luồng ở 1000 x 640 | Vừa khung; chip "Chờ duyệt (3)" và khối công cụ đang chạy |
| Bàn phím: Tab từ ô lý do tới nút Duyệt, Enter | Có viền focus, panel tự cuộn tới nút; duyệt đúng job, nhật ký `approved by user` |
| Nút Duyệt / Từ chối / Hủy job ở 640 cao | Job đầu nằm sát mép dưới, phải cuộn Inspector mới thấy đủ nút (dùng được, hơi chật) |
| Nạp thêm job bằng `ahw trigger` khi app đang chạy | App nhận và đỗ chờ duyệt (đủ 3 job) |
| Kill app (Stop-Process) khi 3 job chờ, mở lại | Cả 3 vẫn chờ, chip "Chờ duyệt (3)" hiện ngay khi mở, trước khi bấm Chạy luồng; chạy luồng xong vẫn 3, không lỗi |
| Job công cụ đang chạy dở lúc kill | Chạy lại sau khi mở (nhật ký có hai lần "bắt đầu chạy") |
| Hủy job công cụ đang chạy trên giao diện (bấm hai lần) | Hàng đợi về 0, ghi `cancelled` (`running: true`) và "Lần chạy công cụ gần nhất ... cancelled", tiến trình con bị dọn |
| Khối `process` có ô "Biến môi trường" (#198) | Có |

**Phát hiện cho quyết định Job Object:** khi kill app đột ngột, tiến trình công cụ con (`idle`) vẫn sống mồ côi (Windows không tự dọn); `taskkill /T` chỉ chạy khi hủy hoặc quá giờ. Lần chạy lại sau khi mở app tạo thêm một tiến trình mới và lần hủy chỉ dọn tiến trình đó. Job Object (`KILL_ON_JOB_CLOSE`) sẽ dọn cả trường hợp này.

Chưa lưu ảnh chụp vào repo.

## Việc còn lại để đóng G3
1. Quyết định có nâng cấp `taskkill` lên Job Object bằng crate an toàn (`win32job`) hay không; lần chạy tay cho thấy tiến trình công cụ mồ côi khi kill app (xem trên).
2. Khóa `tests.md` sau khi QA duyệt (#180).
3. Lưu ảnh chụp các màn hình đã thử vào repo, nếu QA cần.

Đã xong từ bản nháp trước: test cổng file `{{in.files.N}}` và `Host::approve/reject` (#202), giới hạn 200 job trong màn hình duyệt (#194), ô nhập `env` cho khối `process` (#198; sửa thêm test khóa `v2_04` và `v27_04` theo phép của PO), "Chạy luồng" đỗ job chờ duyệt (#201), bố cục 375px (#203), chạy tay 1000 x 640, bàn phím, kill app và hủy công cụ.
