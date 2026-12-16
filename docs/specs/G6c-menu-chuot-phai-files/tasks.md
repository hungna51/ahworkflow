# G6c: Tasks

- **M1.** `files_menu.rs`: `Target`, `MenuItem`, `items()`, `for_entry()`, `FileShell`, `menu_step()`. Test C1, C2, C11.
- **M2.** `files_model.rs`: `DockModel::run_menu()`. Test C3 đến C6, C9 (phần mô hình).
- **M3.** `files_dock.rs`: `MenuAt`, `Cmd::Menu`, `Cmd::MenuRun`, prop `menu` của `DockView`, `oncontextmenu` và phím Menu / Shift+F10 trên dòng cây, vẽ menu và lớp phủ. Test C7, C8, C9.
- **M4.** `FilesDock`: tín hiệu menu, Esc, `SystemShell` (Explorer `/select,`, clipboard qua `document::eval`).
- **M5.** `strings.rs`, `app.css`.
- **M6.** Bước 9: thử trên app thật, 2 theme và 375px; thư mục có dấu phẩy.

Thứ tự: M1, M2, M3, M4, M5, M6. Một PR.

## Soát lệch (bước 6)

- Plan ghi `run_menu` nhận `id`, `rel`, `shell` và trả `Result`. Chốt lại: `run_menu` tự ghi kết quả vào dòng báo của cây (`tree.notice`), không trả gì. Lý do: giao diện đã vẽ dòng báo từ chỗ đó. Spec không đổi.
- Thêm test C11 (bước mũi tên trong menu) cho điều 4 của spec; checklist chưa liệt kê.
- Điều 5 "tự mất": dòng báo mất khi người dùng làm thao tác kế tiếp trên cây (làm mới, mở thư mục, đổi gốc), không dùng đồng hồ. Cần PO biết khi duyệt test.
- Không lệch khác.
