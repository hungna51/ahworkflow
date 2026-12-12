# QA #190 v1 · head `31d6709`

Bước 8 (PR #195). Test khóa P-01…P-08 và 3 test G2 được sửa (`v39_01`, `v39_02`, `v30_03`, commit `d426e6a`) đối chiếu với thân issue: đúng phạm vi PO duyệt, không có test khóa nào khác bị đổi.

| Lệnh | Kết quả | Log |
|---|---|---|
| `cargo fmt --all --check` | xanh | `verify.log` |
| `cargo clippy --workspace --all-targets -- -D warnings` | xanh | `verify.log` |
| `cargo test --workspace --no-fail-fast` | xanh, 0 test đỏ; `ahw-app` 213/213, có đủ P-01…P-08 | `verify.log` |

## Chạy thử app thật (`target/debug/ahw-app.exe`, cửa sổ 1000 x 640, hồ sơ riêng, workflow `4-split-gather`)

| AC | Cách thử | Kết quả |
|---|---|---|
| 1 | Mở workflow, đọc khung | Không còn cột bảng khối; tiêu đề "Bảng lắp ráp Workflow", thẻ "4 khối · 3 dây nối" khớp `workflow.json` (4 khối, 3 dây); thả thêm 1 khối thì thành "5 khối"; Hoàn tác thì về "4 khối". Dòng gợi ý có. Đạt |
| 2 | Bấm từng nút | Thứ tự `-`, %, `+`, Vừa khung, Ẩn/Hiện hoạt động, + Thêm khối (nền nhấn), Xếp gọn, Hoàn tác, Làm lại. `-` 100% thành 90% thành 80%, `+` lên 90%, bấm % về 100%, Vừa khung, cuộn chuột đổi % (82% thành 91% thành 75%), Ẩn hoạt động đổi nhãn thành "Hiện hoạt động" và ẩn Inspector, Xếp gọn tách các khối chồng nhau, Hoàn tác và Làm lại đổi đúng, nút mờ khi không dùng được. Đạt |
| 3 | Bấm + Thêm khối, Đóng, bấm + Thêm khối lần nữa | Mặc định đóng; bấm mở, bấm lại hoặc Đóng thì đóng; bốn nhóm Đầu vào (xanh lá), Chạy Tool (cam), Điều phối (tím), Đầu ra (xanh lơ) đủ 7 loại; kéo "Xử lý" vào canvas thêm đúng một khối tại chỗ thả. `settings.json` không có khóa nào của ngăn. Đạt |
| 4 | Hai theme, 1000 x 640, ảnh `shots/b5-*` | Dark và light đều đọc được, chỉ dùng màu theme; 10 ảnh `shots/b5-*` có, gồm 4 ảnh ngăn mở. Hành vi cũ (kéo thả, undo, tidy, fit, ẩn Inspector, zoom) chạy như cũ. Đạt |

Ảnh: `dark-1000x640.png`, `dark-1000x640-hidden-activity.png`, `dark-1000x640-drawer-open.png`, `dark-drop-and-close.png`, `light-1000x640-fit.png`, `light-1000x640-drawer-open.png`.

## Ghi nhận, không chặn

- Ở 1000 x 640 có Inspector, khung canvas chỉ rộng khoảng 380 px nên thanh công cụ tự xuống 2 hàng (spec cho phép); ngăn Thêm khối mở thì canvas còn khoảng 85 px cao. Đóng ngăn hoặc bấm Ẩn hoạt động là đủ chỗ. Cân nhắc cho bước sau.
- Cả ở 1600 x 900 có Inspector, thanh công cụ vẫn nằm hàng thứ hai của đầu khung (canh phải), vì tiêu đề và gợi ý chiếm gần nửa bề ngang. Khi Ẩn hoạt động hoặc cửa sổ rộng hơn thì thanh nằm cùng hàng.
- `examples/4-split-gather` không có tọa độ nên 4 khối chồng nhau lúc mở; đây là dữ liệu mẫu, không phải lỗi mới.

Test gaps (not written): không có khoảng trống mức High. Medium: kéo thả thật bằng chuột và độ cao canvas khi ngăn mở chưa có test tự động (chỉ thử tay ở trên).
