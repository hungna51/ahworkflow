# QA · issue #476 (sửa soát PR #466 — trang Model và API)

Phương pháp: dựng HTML bằng `dioxus_ssr` từ `SettingsFrame` + `ModelsPage` kèm `crates/ahw-app/assets/app.css` và lớp theme của `Shell` (`data-theme="dark|light"`, `theme-dark|theme-light`), chụp bằng Microsoft Edge headless ở `1000×900` và khung `375×900` (`--force-device-scale-factor=1`).

| Trường hợp | Ảnh | Kết quả |
|---|---|---|
| Dark · 1000×900 | `models-dark-1000.png` | Đạt: hiển thị đủ khối CLI cục bộ, nhà cung cấp, ô khóa API, form sửa model và bảng mức độ suy luận + chọn mức mặc định |
| Light · 1000×900 | `models-light-1000.png` | Đạt: tương phản sáng rõ, bố cục khớp dark theme |
| Dark · 375×900 | `models-dark-375.png` | Đạt: không tràn ngang (`scrollWidth <= 375`), thanh điều hướng xếp lên trên, các thẻ CLI và nút Thử kết nối/Xóa vừa khung 375 px |
| Light · 375×900 | `models-light-375.png` | Đạt: không tràn ngang (`scrollWidth <= 375`), bố cục gọn |
