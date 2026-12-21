# G14 v2, việc A1: việc nhỏ (bước 5, 6)

Một nhánh `feat/g14v2-a1-bo-cuc`, một PR vào `staging`, dưới 1500 dòng.

| # | Việc | Tệp | Test |
|---|---|---|---|
| 1 | Viết test mới (đỏ trước) | `plugin_orders.rs`, `plugin_table.rs` | BG-78 đến BG-85 |
| 2 | `plugin_orders.rs`: `find`, `values`, `step`, `OrdersBar` | `crates/ahw-app/src/plugin_orders.rs`, `main.rs`, `strings.rs` | BG-78 đến BG-84 |
| 3 | Nối vào `Body`: vẽ thanh, ẩn phần lọc | `plugin_tab.rs` | BG-81, BG-82 |
| 4 | Bo 8 px, khung bảng cuộn, mã đơn không gạch chân | `plugin_table.rs`, `plugin_form.rs` | BG-85, BG-29, BG-36 |
| 5 | Dựng `app.css` | `assets/app.css` | BG-37 |
| 6 | fmt, clippy, test; mở PR | | |

Soát lệch (bước 6): spec điều 1.2 nói ô tìm lọc ngay khi gõ có chờ ngắn; A1 chỉ gửi khi Enter (A5 làm phần gõ, cần G15). Điều 1.5 "không có nút Lọc" đạt vì nút "Lọc" không còn vẽ. Điều 26 khoản 2 và 3 đạt bằng biến theme và `motion-reduce`.
