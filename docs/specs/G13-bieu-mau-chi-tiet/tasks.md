# G13: Việc (bước 5) và soát lệch (bước 6)

Làm bởi AI ngày 17/12/2026, theo `spec.md` (điều 1 đến 32, N1 đến N5) và `plan.md`.

Mỗi việc là một issue, một nhánh, một PR dưới 1500 dòng. Viết test từ `tests.md` (đã khóa) trước, thấy đỏ rồi mới viết code. Repo không có CI: mỗi PR dán kết quả `fmt`, `clippy`, `test` chạy ở máy trên commit cuối.

## Bước 5: Việc

| Việc | Repo | Tệp chạm | Điều | Test | Cần trước |
|---|---|---|---|---|---|
| A1 | AHW | `ahw-core/src/plugin_tab.rs`, `ahw-core/tests/g13_form.rs` | 1, 2, 14, 15, 16, 25, 27, 31; header `link` (bước 2 câu 3) | BM-01 đến BM-12 | |
| A2 | AHW | `ahw-app/src/plugin_form.rs` (mới), `plugin_tab.rs`, `strings.rs`, `a11y.rs`, `assets/app.css` | 3 đến 8; N2, N3 phần hiển thị; nút chép liên kết | BM-20 đến BM-31 | A1 |
| A3 | AHW | `plugin_form.rs`, `plugin_tab.rs` (`Target::Save`, `Target::Open`), `strings.rs` | 9 đến 13, 26, 27, 31; N2 phần phím | BM-40 đến BM-53 | A2 |
| B1 | plugin | `teams-graph/src/bieu_mau.rs` (mới), `teams-graph/tests/bieu_mau.rs` | 18, 19, 20 (đọc), 28, 32; N4 (nhớ, xóa nhớ) | BM-60 đến BM-71 | |
| B2 | plugin | `teams-plugin/src/tab_chi_tiet.rs`, `ghi.rs` (gọi lại), `teams-plugin/tests/i_bm.rs` | 17, 20 (kiểu ô), 21 đến 24, 25, 26, 27, 29, 30; N4 (làm mới sau sửa) | BM-80 đến BM-95 | A1, B1 |
| C | cả hai | `docs/specs/G13-bieu-mau-chi-tiet/converge.md`, ảnh `shots/` | N3, N4; thử tay | BM-M1 đến BM-M6 | A3, B2 |

Thứ tự: A1, rồi A2, rồi A3. B1 làm song song với A. B2 sau A1 và B1. C làm cuối.

## Bước 6: Soát lệch spec, plan và việc

| # | Lệch | Xử lý |
|---|---|---|
| 1 | Plan 3.1 liệt kê `FieldKind` chưa có `datetime` (điều 25) và `Field` chưa có `required` (điều 27) | A1 thêm cả hai. Plan coi như được sửa bởi điều 25 và 27 |
| 2 | Plan 3.2 "Sao chép liên kết" ghi liên kết tới Teams; điều 30 đổi thành liên kết tới Lists | Phần A không đổi (AHW chỉ chép `header.link`); B2 điền `DispForm.aspx?ID=` |
| 3 | Plan 4.1 nhớ định dạng "10 phút" chưa nói xóa nhớ khi ghi; N4 (sửa ở bước 3) có nói | B1 có hàm xóa nhớ theo danh sách. B2 gọi hàm này sau mọi lệnh ghi vào danh sách đó (`luu`, sửa đơn, đính tệp) |
| 4 | **Điều 24 bỏ nút "Sửa đơn", nhưng test đã khóa `i_gd_02`, `i_gd_02b`, `i_gd_02c` (`crates/teams-plugin/tests/i_gd.rs` dòng 328, 478, 635, 678, 725) tìm nút có nhãn "Sửa đơn" để thử ghi đơn.** Các phần cũ khác (khung chữ, bảng "Cột của đơn") không bị test khóa nào kiểm trực tiếp. `i_gd_06b` chỉ kiểm chữ có mặt; chữ đó vẫn có trong biểu mẫu | **PO chọn (a) ngày 17/12/2026: giữ nút "Sửa đơn".** Các phương án: (a) giữ nút "Sửa đơn" (đặt cuối màn hình, như cách sửa dự phòng), không sửa test khóa nào; hoặc (b) bỏ nút, cho sửa 5 dòng nói trên để gọi lệnh `luu` mới. **Đề xuất (a)**: không đụng test khóa, và cũng là đường dự phòng khi biểu mẫu lỗi |
| 5 | Điều 28 (rich text không sửa được) cần biết cột có định dạng. Plan mục 2 chưa đọc thuộc tính này | B1 lấy thêm `RichText` của cột `Note` trong cùng lệnh REST đọc cột |
| 6 | Điều 21 cần quyền sửa của tài khoản trên đơn. Plan 4.2 dùng `effectiveBasePermissions`; cần kiểm trên tenant thật | B2 kiểm khi thử thật (C). Đọc quyền lỗi thì coi như không sửa được và ghi rõ lý do trên màn hình |
| 7 | Giới hạn 12 khung của G8: màn chi tiết thêm khung `form` và bỏ 2 khung cũ (khung chữ, bảng cột) | Tổng khung giảm 1. Không vượt |
| 8 | G8 điều 42 (quay lại tab chạy lại lệnh) và PR 516 (hiện màn hình cũ khi quay lại) | Biểu mẫu dùng đúng đường đó. Ô đang sửa chưa lưu thì mất khi rời tab (điều 13). Không lệch |
