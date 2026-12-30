# G29: Plan, checklist, việc

Ngày: 28/12/2026. Spec: [spec.md](spec.md). Tài liệu này không chờ duyệt.
Nơi làm: worktree `C:\dev\wt\g29-cai-dat`.

## 1. Cách làm

- **Kiểu dáng:** tệp `crates/ahw-app/assets/cai_dat.css`, lấy từ CSS của mẫu, mọi lớp mang tiền tố `cd-`, nằm trong `app.css` do `tools/app-css/build.mjs` dựng (giống `lich.css`).
- **Mảnh dùng chung:** `crates/ahw-app/src/settings_ui.rs`: `Section`, `Line` (một hàng), `Switch`, `Fold`, thanh "Đã lưu" (`Saved`), bảng tìm.
- **Trang:** `settings::Page` còn 8 trang: `general`, `storage`, `actions`, `assistant`, `models`, `skills`, `orders`, `plugins`. `Page::of` nhận cả tên cũ `appearance`, `language`, `update`, `files`.
- **Menu:** `settings::GROUPS`, một bảng nhóm và trang. G30 thêm `Page::Companies` vào nhóm "Kho và đơn hàng" ở đúng một chỗ này.
- **Tìm:** bảng tĩnh `(trang, khóa hàng, tên, mô tả)` trong `settings_ui.rs`, cộng các ô của plugin lấy từ khai báo.
- **Hoàn tác:** mỗi trang đưa cho `Saved` một việc "đặt lại giá trị trước". Hàng nào của trang đó thì trang đó lo, không có kho hoàn tác chung.
- **Model:** giữ `ModelsController` và mọi test của nó. Trang gọi `Apply` ngay sau mỗi lần sửa thay cho nút Áp dụng.
- **Plugin:** `SettingDecl.view` và `[[setting_group]]` đọc bằng serde, thiếu thì vẽ một danh sách phẳng như cũ. Ba `plugin.toml` sửa ở PR riêng của từng repo, sau khi AHW gộp.

## 2. Checklist

| Mục spec | Rõ? | Chỗ phải chọn, và chọn gì |
|---|---|---|
| 1 | Rõ | PO chọn hộp nổi ngày 29/12/2026: hộp 1024 x 800 như Claude, thay bản phủ kín app của PR khung |
| 5, 6 | Rõ | |
| 8, 15 | Rõ | Giá trị cũ `grid`, `bubble` giữ trong tệp, app không đọc |
| 19 | Một phần | Phần Nâng cao chưa vẽ: giữ ô cũ (mục 8 của spec) |
| 24 | Rõ | |
| 26, 27 | Rõ | Kiểu dữ liệu không đổi để không mất giá trị |

Không có chỗ nào phải quay lại hỏi PO.

## 3. Việc

| Việc | Nội dung | PR |
|---|---|---|
| V1 | Khung: hộp nổi (PR 2 đổi lại từ kiểu phủ kín), nhóm menu, đầu trang đứng yên, X, Esc, tìm, lùi ở khung hẹp; dồn trang cũ vào trang mới | 1 |
| V2 | Chung, Tệp và lưu trữ, Nhật ký; thanh "Đã lưu" và Hoàn tác | 2 |
| V3 | Trợ lý, Skill và công cụ | 2 |
| V4 | Model và API | 2 |
| V5 | Tự nhận đơn | 2 |
| V6 | Quản lý plugin, trang plugin theo `view` | 2 |
| V7 | Ba `plugin.toml`: tên hiện và `view` | PR ở từng repo |
| V8 | So với spec, bấm thử, ảnh chụp | 2 |

## 4. Soát lệch

- Mục 18 của spec (chừa chỗ G31) không thành việc: chỉ là thứ tự các phần ở trang Trợ lý.
- G30 V6 cũng sửa tên hiện của Teams và Kho, và đổi `khoa_truy_cap`, `ket_noi_bang_gia` sang bí mật. V7 chỉ thêm `view`, và lấy `main` của từng repo trước khi làm.
