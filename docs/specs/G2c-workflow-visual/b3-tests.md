# Tests G2c, bước nhỏ 3: khối trên canvas (bước 7, QA duyệt rồi khóa)

Trạng thái: **đã duyệt và khóa (QA, 2026-12-12)**. Robot viết test code B-01…B-08 từ bảng này trước, rồi mới viết code; không sửa bảng này. Test viết ở `crates/ahw-app/src/canvas/geometry.rs` và `draw.rs`.

| Mã | Test |
|----|------|
| B-01 | `block_size` trả bề rộng 228; cổng vào ở mép trái, cổng ra ở mép phải; chiều cao tối thiểu vẫn 60 và tăng theo số hàng cổng. |
| B-02 | Mỗi khối có nhãn nhóm đúng theo loại (Đầu vào, Chạy Tool, Điều phối, Đầu ra), màu nhóm trùng màu của bảng khối, và mã loại khối chữ đơn cách. |
| B-03 | Tên cỡ 12 đậm, mô tả cỡ 11; tên dài bị cắt bằng dấu ba chấm theo bề rộng (không cắt khi còn chỗ), và khối có `title` chứa tên đầy đủ. |
| B-04 | Công tắc nằm bên phải đầu thẻ, nằm trọn trong khối, giữ `data-role="block-switch"` và hành vi bật tắt cũ. |
| B-05 | Khối tắt có `opacity` 0.45, khối chạy không có; khối chọn viền `--accent-c`; khối lỗi viền `--err`. |
| B-06 | Nhãn cổng vào căn trái, cổng ra căn phải, không nhãn nào tràn ra ngoài khối (cắt theo bề rộng nửa khối). |
| B-07 | 100 khối và 200 dây vẫn vẽ một lượt; test khóa của G2 về khối (v19, v20, v22, v31) vẫn xanh. |
| B-08 | Phần đồ họa của khối không có màu cứng (chỉ biến CSS hoặc `color-mix` của biến), đúng ở hai theme. |

## Ghi chú sau khi khóa (PO, 2026-12-12)
Hai test khóa của G2 được phép sửa số liệu (xem `b3-plan.md`, mục "Cho phép sửa test khóa"): `v19_09` và `v19_07`. Bảng B-01…B-08 ở trên không đổi.
