# G5c: Khung Files, converge (bước 9)

Trạng thái: **bản nháp, còn kiểm tay vài mục** (xem "Còn thiếu"). Đối chiếu code với `spec.md` mục G5c và `g5c-tests.md` làm sau khi F4 (#363), F5 (#365) và F6 vào `staging`. F1 đến F3 đã vào `staging` trước đó.

## Đối chiếu

| Mục | Chứng minh | Còn thiếu |
|---|---|---|
| Liệt kê thư mục, sắp thư mục trước, 500 mục (FL-01, FL-02) | `ahw-core/tests/fl01_tree.rs` | |
| Đường dẫn an toàn, liên kết ra ngoài, thư mục không đọc được (FL-03, FL-04) | `fl03_safe_path.rs` | |
| Phân loại, văn bản, JSON, CSV, ảnh, file khác, cắt 1 MB (FL-05 đến FL-10) | `fl05_preview.rs` | |
| `View.dock` và `files_split` (FL-11) | `fl11_view.rs` | |
| Hàng tab cột phải, nhớ tab theo workflow (FL-12) | `dock.rs` (test), #339 | |
| Ô chọn gốc, làm mới, chia đôi, cây tải lười, thừa 500 mục (FL-13) | `files_dock.rs::fl13_*` | |
| Xem nhanh văn bản, JSON, CSV, ảnh, cắt, nút "Mở bằng ứng dụng mặc định" (FL-14) | `files_dock.rs::fl14_*`; `open_external` gọi `OpenFolder::open_file` | `open_file` thật chạy `explorer`/`open`/`xdg-open` (không test tự động); xem Chạy tay |
| Chỉ đọc, đường dẫn ra ngoài không bao giờ được hỏi (FL-15) | `files_dock.rs::fl15_*` (bộ ghi `Rec`); `safe_path` trong lõi | |
| Chia đôi, quay lại cây, lưu ở `view.json` (FL-16) | `files_dock.rs::fl16_*` | |
| Nút "Xem trong khung Files", khối chưa có dữ liệu (FL-17, FL-18) | `status.rs::fl17_*`, `fl18_*`; `files_dock.rs::fl17_*`, `fl18_*` (#365) | Chuỗi bấm thật (trạng thái khối, canvas đổi tab, khung nhận yêu cầu) chỉ kiểm bằng tay, vì hiệu ứng không chạy trong SSR |
| Bàn phím cây, một điểm Tab, vai trò và tên truy cập (FL-19) | `files_dock.rs::fl19_*` (bộ xử lý phím `on_key`), `a11y.rs::fl19_*` | Focus bằng JS (`focus_line`) chỉ kiểm bằng tay |
| Vừa mọi cỡ cửa sổ, xếp dọc khi hẹp, màu theo biến theme (FL-20) | `files_dock.rs::fl20_*` | |

## Chạy tay trên app thật (2026-12-14, Windows 11, dữ liệu tạm, `AHW_SECRETS=memory`)

Ảnh trong `shots/` (`f4-*`, `f5-*`, `f6-*`).

- Tab Files: mở `workspaces`, `blk`, `out`; xem `don.csv` (bảng), `kq.json` (JSON đẹp), `ban-ve.dxf` (nút mở ngoài); chia đôi tắt thì chọn file chuyển sang xem và có "Quay lại cây"; hai theme ở 1000 x 640; 375 px chụp từ HTML của `dioxus_ssr`.
- "Xem trong khung Files": từ trạng thái khối sang tab Files với `workspaces/<khối>` mở sẵn; xóa thư mục rồi bấm lại hiện "Khối này chưa có dữ liệu".
- Bàn phím: mũi tên lên, phải (mở, vào trong), Esc về ô chọn gốc (`f6-keyboard-*`).

## Còn thiếu

- Chưa bấm thật "Mở bằng ứng dụng mặc định" với file DXF (mở ứng dụng ngoài).
- Chưa chụp ảnh PNG trong khung, file quá 1 MB và thư mục 600 mục trong app thật (có test).
- Chưa kiểm Enter mở file, trái đóng thư mục và Home, End bằng tay (có test bộ xử lý phím).
- Đóng và mở lại app thấy tab Files và chia đôi còn nhớ: có test `fl12_*`, `fl16_*`, chưa kiểm tay.
