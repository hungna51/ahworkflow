# G14 v2, việc A1: bố cục tab Đơn (bước 3)

Nguồn đúng: `g14-spec-v2/spec.md` (điều 1, 3, 4, 13, 26). Luật chạy: `plan-g14-g18/plan.md` mục 1 (bản chép: `D:\OneDrive - OFT\AHWofkflow\plan-g14-g18\plan.md`). Việc này chỉ làm giao diện, không thêm dữ liệu từ plugin.

## Cách làm

- **Nhận ra màn Đơn mà không đổi plugin.** Màn plugin hiện gửi các phần (`sections`): phần lọc có một nút "Lọc" với ô nhập `nguon` (một lựa chọn) và `tim` (chữ), cùng một phần bảng. `plugin_orders::find` nhận ra màn đó (có ô `nguon` và một bảng) và chỉ khi `on_run` có. Màn khác vẽ như cũ.
- **Hàng tab nguồn:** mỗi lựa chọn của `nguon` là một tab (`role=tab`, `aria-selected`, tabindex lăn, ← → Home End). Bấm hoặc phím chạy lại nút "Lọc" với `nguon` mới, các ô chữ để trống. Gạch chân màu nhấn đổi bằng `scale-x` có đường cong lò xo, tắt khi `prefers-reduced-motion`.
- **Thanh công cụ một hàng** (`role=toolbar`, xuống dòng khi hẹp): trái là ô chế độ xem "ALL" (chưa mở gì) và ô tìm (Enter gửi `tim`; gợi ý "Ctrl K" chỉ là chữ, phím tắt là việc A5); phải là ba nút chỉ biểu tượng Nhóm theo, Sắp xếp, Filters (có `title` và `aria-label`, chưa mở gì, việc A3).
- **Bỏ khối cũ:** phần lọc (chữ trạng thái, form bốn ô, Tài khoản, "Lọc", "Làm mới", dòng "500 đơn đầu") không còn vẽ khi có thanh mới.
- **Bảng:** khung `overflow-x-auto overflow-y-auto max-h-[calc(100vh-14rem)]` nên thanh cuộn ngang nằm ở đáy khung; cột đầu giữ `sticky left-0`; mã đơn không gạch chân (vẫn là nút, hàng `cursor-pointer`, viền focus có sẵn).
- **Bo góc 8 px:** nhãn, thẻ người, huy hiệu số đếm nhóm, avatar, nút mã đơn dùng `rounded-lg` (Tailwind `rounded-lg` = 0,5 rem = 8 px; `rounded-md` là 6 px nên không dùng). Chỉ chấm màu 10 px còn tròn.
- Màu chỉ dùng biến theme (`var(--...)`), không dùng biến thể `[.theme-dark_&]`. `app.css` dựng lại bằng `node tools/app-css/build.mjs`.

## Test khóa được đổi (điều 4 khoản 4, điều 13, điều 26)

| Test | Cũ | Mới | Điều |
|---|---|---|---|
| BG-29 | huy hiệu số đếm có `rounded-full` | `rounded-lg` | 4, 26 |
| BG-36 | `overflow-x-auto`, `max-w-full` | giữ, thêm `overflow-y-auto`, `max-h-` | 13 |

Các test BG-20 đến BG-37 khác không kiểm `rounded-full` nên không đổi.
