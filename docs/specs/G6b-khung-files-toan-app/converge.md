# G6b: So code với spec (bước 9)

Ngày 15/12/2026, nhánh `feat/g6b-giao-dien`. App thật: bản debug, hồ sơ thử `D:\dev\ahw-chinh`. Ảnh trong `shots/`.

## Tiêu chí nghiệm thu

| # | Kết quả | Căn cứ |
|---|---------|--------|
| N1 | Đạt | `g6b-dark-1400-cai-dat.png`: trang Cài đặt, khung Files mở, gốc "Dữ liệu app", cây đọc được |
| N2 | Đạt | `g6b-light-1400-mo-lai-app.png`: cột Hoạt động module không có hàng tab; khung Files đứng cạnh |
| N3 | Đạt một phần | App thật: mở một file thành tab, bấm lại không sinh tab thứ hai, tab Files không có ×. Ba tab và đóng tab giữa: chỉ có test M1 đến M3, U4 |
| N4 | Đạt | `g6b-dark-1400-chia-doi-mo-nhanh.png`, `g6b-light-1000-tab-file.png` |
| N5 | Đạt một phần | App thật: danh sách mở nhanh hiện file ở gốc khi chưa có file gần đây. "Mới đóng ở trên" chỉ có test M7 |
| N6 | **Chưa kiểm** | Hộp chọn thư mục của Windows không bấm được bằng công cụ tự động. Có test M11, M12, U6 |
| N7 | Đạt một phần | Tắt và mở lại app: khung mở, tab `settings.json`, Chia đôi còn nguyên. Gốc tự thêm và "xóa file rồi mở lại" chỉ có test M15, S2 |
| N8 | **Chưa kiểm trên app** | Không chọn được module trên canvas bằng công cụ tự động. Có test M16, U14, FL-17, FL-18 |
| N9 | **Chưa kiểm trên app** | Hồ sơ thử không có plugin nào có tab. Có test M10, M13 |
| N10 | Đạt | `g6b-light-375.png`: khung chiếm vùng nội dung, không tràn mép. Lần chụp đầu bị tràn; đã sửa lớp của khung và chụp lại |
| N11 | Đạt | Test U10 |
| N12 | Đạt | Test M17, FL-03 |
| N13 | Đạt | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `node tools/app-css/build.mjs --check` |
| N14 | Đạt | `g6b-dark-1400-phong-to.png`: bấm Phóng to, vùng nội dung ẩn, khung rộng tới thanh điều hướng; bấm Thu nhỏ thì về như cũ. Test U16, U17 |
| N15 | **Chưa kiểm trên app** | Chưa kéo mép bằng chuột trên app thật. Có test M20 (giới hạn 280 px, lưu và đọc lại) và U17 (phép tính độ rộng khi kéo) |

## Chỗ làm khác spec

1. **Chia đôi xếp dọc, không xếp ngang** (điều 17). **PO đã chốt xếp dọc trong chat ngày 15/12/2026 sau khi xem mẫu; ghi ở mục Bổ sung của spec.** Khung rộng cố định 360 px; chia trái phải thì mỗi bên còn 180 px, không đọc được đường dẫn hay nội dung file. Code xếp cây ở trên, nội dung ở dưới ở mọi cỡ cửa sổ.
2. **Nút Chia đôi nằm trên hàng tab**, cạnh nút `+`, không nằm trên thanh của tab Files (điều 15). Lý do: chia đôi áp dụng cho cả tab file, mà thanh của tab file không có chỗ đó. Mẫu cũng để nút này ở hàng trên.
3. **Thứ tự Tab** trong khung: hàng tab, `+`, Chia đôi, ô chọn gốc, Làm mới, cây, phần xem file. `tests.md` ghi ô chọn gốc trước Chia đôi; test FL-19 trong `a11y.rs` theo thứ tự thật.
4. **Tên plugin trong ô chọn gốc là mã plugin**, chưa phải tên hiển thị (điều 24).

## Chỗ làm khác tests.md

- `fl12_moving_the_canvas_keeps_the_saved_tab_and_split` (`canvas/draw.rs`) xếp ở nhóm K3 (gỡ) nhưng **được giữ nguyên**: nó vẫn đúng và vẫn xanh.
- Test M nằm trong `files_model.rs`.
- U12 có hai test: một trong `shell.rs`, một trong `canvas/draw.rs`.
- U14 kiểm hàm nhận yêu cầu (`files_dock::answer`), không mô phỏng được cú bấm nút trong test dựng HTML.

## Nợ, chưa có thẻ

- Kiểm tay N6, N8, N9, N15.
- Khi kéo mép với thanh điều hướng đang mở rộng, 168 px cuối của cú kéo không có tác dụng (giới hạn tính theo thanh đã thu gọn).
- Bản debug không hiện cửa sổ khi một bản `ahw-app` debug khác đang chạy; đặt `WEBVIEW2_USER_DATA_FOLDER` riêng thì hiện. Chưa tìm nguyên nhân gốc.
- Mũi tên đổi tab, Esc và bấm ra ngoài để đóng danh sách mở nhanh: có test cho phần tính toán (U5) và có dùng lại `close_on_escape`, chưa bấm thử trên app thật.
- Đọc thư mục vẫn đồng bộ: gốc tự thêm trên ổ mạng chậm có thể làm đứng giao diện. Chưa thử.
- So sánh đường dẫn gốc theo đúng chữ đã ghi: `D:\a` và `d:\A` là hai gốc.
