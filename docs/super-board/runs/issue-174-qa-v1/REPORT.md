# QA v1 cho #174 (G2c-4: dây vuông góc, cổng ô vuông và tròn)

Head kiểm: `a00d4e3` (PR #185, nhánh `issue-174-day-vuong-goc-tu-tranh-khoi`).

## Lệnh chạy
- `cargo fmt --all --check`: xanh
- `cargo clippy --workspace --all-targets -- -D warnings`: xanh
- `cargo test --workspace --no-fail-fast`: xanh (ahw-app 204 test, các crate khác không hỏng)
- `cargo test -p ahw-app --bins -- w01_ ... w10_ v20_ v23_ v24_`: 27 qua, 0 hỏng (`targeted-tests.log`)

## AC
| AC | Bằng chứng | Kết quả |
|---|---|---|
| 1. Dây vuông góc, bo góc, tránh khối, tránh đè dây khác, không có đường thì đi vòng | `geometry.rs`: w01 đến w05 | qua |
| 2. 8 màu xoay vòng, màu riêng giữ nguyên, dây từ khối tắt nét đứt mờ 35% | `draw.rs`: w06, w07 | qua |
| 3. Tam giác chỉ chiều và số thứ tự; cổng vào ô vuông 14 bo 3, cổng ra chấm tròn | `draw.rs`: w08, w09; ảnh `shots/b4-*` | qua |
| 4. Nối, chọn, xóa dây không đổi; 100 khối 200 dây trong ngưỡng V20-05 | `draw.rs`: w10, v20_05, v23_01..05, v24_03 | qua |
| 5. Hai theme, cửa sổ 1000 x 640, ảnh app thật | `shots/b4-{dark,light}-{1000x640,1600x900}.png` xem thủ công | qua |

## Test khóa
Diff của `draw.rs` so với `staging` chỉ xóa một dòng assert của `v20_03` (`"M{:.1} {:.1}C"` thành `"M{:.1} {:.1}"`), đúng phạm vi PO duyệt trong thân issue. Không test khóa G2 nào khác bị sửa.

## Test gaps (not written)
- Medium: `shares_lane` so khớp làn theo toạ độ đúng (EPS). Ở ảnh `b4-dark-1600x900.png`, dây 2 (xanh lơ) và dây 3 (cam) đi song song cách nhau khoảng 2 px trên đoạn dọc dài khoảng 10 px cạnh khối "Kiểm tra kết quả", nên nhìn như chạm nhau. Không phải lỗi sai nối; đề xuất card nhỏ sau: coi làn lệch dưới nét dây (khoảng 4 px) là cùng làn.
- Low: các đoạn leo dọc ở hai đầu của `around` có thể cắt khối (đã ghi `shortcut:` trong code).
- Chưa tự chạy app thật bằng tay ở lượt này (không có quyền điều khiển màn hình); QA dựa vào ảnh chụp app thật của builder và test tự động.
