# Tasks G8 (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc là một issue, một nhánh, một PR vào `staging`, dưới 1500 dòng. Test của từng việc ở `tests.md`; viết test trước, phải đỏ, rồi mới viết code.

## Lõi

- **B1. Chạy lệnh tab với stdin, cài đặt và ô nhập.**
  - `plugin_tab.rs`: `Screen`, `More`, `InputDecl`, `InputKind`; `run_screen(dir, command, stdin, env, timeout)`; `run_tab` gọi nó (T1, T2). Che bí mật trên stdout và stderr trước khi đọc JSON (T4). Đọc `inputs` và `timeout_s` của nút; kiểm khai báo (T13, T16); `InputDecl::check` cho giá trị lúc bấm.
  - `plugins.rs`: `PluginManager::process_env(id)` (T3).
  - `ahw-test-plugin`: chế độ `tab-echo`.
  - Test TB-01 đến TB-12.
- **B2. Dòng bấm được, `thread`, `sections`.**
  - `plugin_tab.rs`: dòng dạng `{id, cells}`, `row_action` (T6); `TabBody::Thread`, `Message`; `TabBody::Sections`, `Section`; kiểm ảnh và tệp kèm (T11); giới hạn 500 tin, 1 MB chữ, 12 phần, không lồng.
  - `ahw-app/src/plugin_tab.rs`: thêm hai nhánh vẽ tạm cho biến thể mới (hiện tên kiểu), để chỗ `match` trọn biên dịch được; vẽ thật ở B4.
  - Test TB-13 đến TB-22.

## Giao diện

- **B3. Ô nhập, nút đang chạy, lỗi giữ màn hình.** `ahw-app/src/plugin_tab.rs`: `Panel` thêm `more`, `busy`, `notice` (T7); `TabArea` thêm `more`, `busy`, `notice`, `on_run` (T8); nhóm ô của từng nút, năm kiểu ô, kiểm tại ô, Enter, cắt 100 000 ký tự (T9, T15, T16); chạy lệnh qua `run_screen` với môi trường từ `process_env` và thời hạn của nút (T14). `strings.rs`, `app.css`. Xem việc bấm nút tab có vào nhật ký thao tác không, giữ đúng như hôm nay. Test TB-23 đến TB-31.
- **B4. Bấm dòng, `thread`, `sections`, mở tệp trong khung Files.** `ahw-app/src/plugin_tab.rs`: nút trong ô đầu của dòng (T10); vẽ `thread` (ảnh `data:` URL, trần 30 MB, tệp kèm) và `sections`. `files_dock.rs`, `files_model.rs`: `FilesOpen` (T12). `a11y.rs`. Test TB-32 đến TB-41.

## Mẫu và tài liệu

- **B5.** `plugins-mau/tab-mau/` (plugin mẫu mới); `plugins-mau/README.md` (JSON của phần mới); `docs/folder-map.json`; bấm thử và `converge.md`. Test TB-42, TB-M1 đến TB-M3.

## Thứ tự

```
B1 → B2 → B4
B1 → B3 → B4 → B5
```

B2 và B3 chạm cùng tệp `ahw-app/src/plugin_tab.rs` (B2 chỉ thêm hai nhánh tạm), nên làm lần lượt: B1, B2, B3, B4, B5.

## Bước 6: Analyze

Soát spec, plan, việc có lệch nhau không. Soát bởi AI ngày 2026-12-16.

| # | Lệch tìm thấy | Xử lý |
|---|---|---|
| 1 | Plan mục 3 xếp điều 32 đến 35 (ô `file`, độ dài, Enter, nhóm ô) vào PR 3, nhưng phần kiểm giá trị của chúng nằm ở lõi (T16) | `InputDecl::check` và việc cắt độ dài thuộc B1 (lõi, có test TB-10, TB-11); B3 chỉ gọi và vẽ |
| 2 | Thêm biến thể `Thread`, `Sections` vào `TabBody` ở PR lõi (B2) làm `ahw-app` không biên dịch vì `match` trọn trong `Body` | B2 thêm hai nhánh vẽ tạm; B4 thay bằng vẽ thật. Ghi trong B2 |
| 3 | Điều 17 và 40 (tệp kèm) cần cả lõi (kiểm đường dẫn tuyệt đối) và giao diện (mở khung Files, lỗi khi tệp mất) | Lõi ở B2 (TB-19), giao diện ở B4 (TB-37, TB-38) |
| 4 | Điều 42 (rời tab lúc lệnh chạy) là hành vi sẵn có của `Loaded`, không có việc mới | B3 chỉ thêm test giữ hành vi đó cho lệnh của nút (TB-31) |
| 5 | Plan không nói `ahw` dòng lệnh. Không có lệnh `ahw` nào chạy tab | Không có việc; ghi ở đây để khỏi tìm |
| 6 | Điều 27 (chữ "module") không có chữ mới nào nói về thứ trên canvas | Test TB-30 vẫn kiểm các khóa chữ mới không chứa "khối" |

Mọi điều từ 1 đến 43 và N1 đến N4 đều có việc. Không còn lệch.
