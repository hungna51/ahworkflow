# G14: Plan (bước 3)

Trạng thái: **PO duyệt ngày 17/12/2026.** Làm theo `spec.md` điều 1 đến 21, N1 đến N4 và mục "Đã chốt ở bước 2". Đọc code AHW `staging` sau PR 520 (17/12/2026).

## 1. Giữ tương thích: phần giàu nằm cạnh bảng chữ, không thay nó

`TabBody::Table { columns, rows: Vec<Vec<String>> }` được nhiều test đã khóa (G8, G13) dựng trực tiếp. Đổi kiểu của `rows` sẽ làm vỡ các test đó.

Vì vậy phần giàu đi vào `More`, giống `row_ids` của G8:

- `rows` vẫn giữ chữ trơn của mọi dòng, nên mọi chỗ cũ đọc bảng vẫn chạy:
  - ô nhãn hoặc người thành các nhãn nối bằng ", ";
  - dòng nhóm thành `[nhãn (số đếm), "", …]`.
- `More` thêm ba danh sách, mỗi dòng một phần tử:
  - `cells: Vec<Vec<Cell>>`, với `Cell::Text(String)`, `Cell::Pills(Vec<Pill>)`, `Cell::People(Vec<Pill>)`;
  - `row_color: Vec<Option<Rgb>>`;
  - `group: Vec<Option<GroupRow { label, count, level }>>`.
- Màn hình không có ô giàu, màu dòng hay dòng nhóm thì ba danh sách này rỗng, và giao diện vẽ bảng như G8 (N1).

## 2. Lõi (`ahw-core/src/plugin_tab.rs`)

- Nhánh `"table"` đọc mỗi dòng theo một trong ba dạng:
  - mảng ô (như cũ);
  - `{id, cells, color}`;
  - `{group: {label, count, level}}`.
- Mỗi ô là chuỗi, hoặc `{text}`, `{pills}`, `{people}`.
- Kiểm theo điều 16:
  - kiểu ô lạ;
  - màu không phải `#rrggbb`;
  - dòng nhóm có `cells` hoặc `id`;
  - `level` khác 1 và 2;
  - số ô khác số cột.
  Sai thì trả `TabError` nêu dòng và cột.
- Mỗi ô giữ tối đa 20 nhãn và ghi số bị bỏ để hiện "+N" (điều 14).
- Dòng nhóm tính vào 500 dòng (điều 15).
- Che bí mật: như G8, che trên chuỗi thô trước khi đọc, nên tự phủ mọi chữ mới.

## 3. Giao diện (`ahw-app/src/plugin_table.rs` mới)

- Component `RichTable`, gọi từ chỗ vẽ `TabBody::Table` khi `More` có phần giàu. Không có phần giàu thì giữ đường vẽ cũ của G8.
- **Tiêu đề cột (điều 6):** `text-xs uppercase text-[var(--text-muted)] whitespace-nowrap truncate`.
- **Dòng dữ liệu (điều 7):** `whitespace-nowrap`, ô `truncate` với `title` là đủ chữ; chiều cao một hàng.
- **Nhãn, người (điều 8):** dùng lại `pill_colors` và kiểu nhãn của `plugin_form.rs`. Tách phần vẽ nhãn ra hàm chung `pill()` để biểu mẫu và bảng gọi cùng một hàm. Thẻ người có chấm tròn màu trước tên.
- **Màu dòng (điều 9):** nền dùng `color-mix(in srgb, <màu> 35%, var(--surface))`. Hàm `row_tint_ok(color, theme)` tính màu pha theo đúng công thức đó với `--surface` và `--text` của từng theme, rồi kiểm tương phản ≥ 4,5 cho bảng màu của SharePoint. Màu nào không đạt ở một theme thì hạ tỉ lệ pha cho theme đó (35% → 20%). Có test.
- **Dòng nhóm (điều 10 đến 12):**
  - một ô `colspan` bằng số cột, nền `--surface-2`;
  - nút có `aria-expanded`: mũi tên (▾/▸), nhãn, huy hiệu số đếm (`rounded-full`);
  - cấp 2 thụt `pl-6`.
  Trạng thái thu/mở là `Signal<BTreeSet<usize>>` theo chỉ số dòng nhóm, khởi đầu rỗng (mở hết). Dựng lại màn hình thì tạo lại, nên mất (điều 11). Thu một nhóm cấp 1 thì ẩn cả các nhóm cấp 2 bên trong.
- **Cuộn và cột cố định (điều 13):** khung bảng `overflow-x-auto`. Ô đầu mỗi dòng `sticky left-0`, nền đặc bằng màu của dòng đó để không lộ chữ khi cuộn. Ô dòng nhóm dài hết bảng nên không cần sticky.
- **Bàn phím (N2):** dòng dữ liệu có `id` và dòng nhóm có `tabindex=0`; Enter hoặc Space chạy như bấm.
- `app.css` dựng lại. Không dùng biến thể `[.theme-dark_&]`, vì làm vỡ test khóa v15_03. Lớp có ghép biến thì dựng bằng `format!()` (bài học A2).

## 4. Plugin Teams (sau khi PR 38 gộp)

- **Ô (điều 17, 18):** tab Đơn gửi `{pills}` cho cột lựa chọn và nhiều lựa chọn, `{people}` cho cột người. Màu lấy từ `bieu_mau.rs` (G13 B1, có sẵn và đã nhớ 10 phút).
- **Màu dòng (điều 19):** module mới `teams-graph/src/bieu_thuc.rs`, bộ tính biểu thức định dạng của SharePoint (dạng JSON `operator`/`operands`). Các phép hỗ trợ:
  - `:`, `==`, `!=`, `<`, `>`, `<=`, `>=`, `&&`, `||`, `!`;
  - `indexOf`, `toLowerCase`, `toString`;
  - `Date()`, `toDateString()`, `@now`;
  - `[$cột]` lấy giá trị cột của đơn (ngày ra ngày; nhiều lựa chọn ra chuỗi nối cho `indexOf`).
  Gặp phép khác thì trả "không tính được", và dòng đó không có màu.
  Lớp `sp-css-backgroundColor-Bg<Tên>` đổi ra mã màu bằng bảng màu đã có trong `bieu_mau.rs`. Bảng màu được tách thành hằng dùng chung.
- `additionalRowClass` đọc từ `CustomFormatter` của chế độ xem: REST `views` đã gọi ở PR 38, chỉ thêm trường vào `$select`. Chế độ xem tự tạo trong app thì dùng màu dòng của chế độ xem mặc định (bước 2 câu 3).
- **Dòng nhóm (điều 20):** thay dòng "▼ …" bằng `{group}`.
- `@now` đọc qua đồng hồ tiêm được, để test không phụ thuộc ngày chạy.

## 5. Ảnh hưởng tới test đã khóa

- AHW: không đổi kiểu cũ, nên không test khóa nào phải sửa (N1).
- Plugin: test khóa của PR 38 (`i_cx_*`) có thể đang kiểm dòng nhóm dạng chữ "▼ …" (ví dụ `i_cx_03`). Phần B sẽ liệt kê đúng các dòng bị chạm ở bước 6 và xin PO trước khi sửa.

## 6. Chia việc

| Việc | Repo | Nội dung | Cần trước |
|---|---|---|---|
| A1 | AHW | Lõi: đọc ô giàu, màu dòng, dòng nhóm vào `More`; kiểm; giới hạn | |
| A2 | AHW | `RichTable`: vẽ, màu dòng, nhóm thu/mở, cột cố định, bàn phím; tách `pill()` | A1 |
| B1 | plugin | `bieu_thuc.rs`: tính biểu thức, đồng hồ tiêm được, tách bảng màu | |
| B2 | plugin | Tab Đơn gửi ô giàu, màu dòng, dòng nhóm | A1, B1, PR 38 |
| C | cả hai | Thử trên app thật: hai theme, 375 px, so ảnh OHTA Teams; `converge.md` | A2, B2 |

Mỗi việc một PR dưới 1500 dòng.
