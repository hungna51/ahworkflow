# G8: Tab của plugin, ô nhập và kiểu hiển thị mới, plan (bước 3)

Trạng thái: **tech lead duyệt ngày 16/12/2026; T16, T17 thêm ở bước 4.** Làm theo `spec.md` (điều 1 đến 43, N1 đến N4). Đọc code tại `staging` dd6136a. Chưa chạy thử gì; mọi nhận định về code hiện có là từ đọc mã.

## Ràng buộc từ test đã khóa

Các test đã khóa (`pl15_tab.rs`, `pl27_sample.rs`, test trong `ahw-app/src/plugin_tab.rs` và `a11y.rs`) dựng trực tiếp các kiểu sau, nên **không thêm trường** vào chúng được (N1):

- `TabView { body, actions, truncated }`
- `Action { label, command }`
- `TabBody::Table { columns, rows }`, với `rows` là `Vec<Vec<String>>`
- `run_tab(dir, command, timeout)`
- `TabArea { title, state, on_retry, on_action }` và `State::Ready(TabView)`

`pl27_sample.rs` còn kiểm `plugins-mau/don-mau` có **đúng một tab**. Xem mục "Lệch với spec".

## Quyết định (AI đề xuất, có lý do)

- **T1. Phần mới đi cạnh `TabView`, không nằm trong nó.** Kiểu mới `Screen { view: TabView, more: More }`. `More` giữ mọi thứ G8 thêm cho một thân: ô nhập và thời hạn của từng nút (song song với `view.actions`), `id` của từng dòng (song song với `rows`), lệnh bấm dòng. `TabBody` thêm hai biến thể `Thread(Vec<Message>)` và `Sections(Vec<Section>)`; `Section` là kiểu mới nên mang `More` của riêng nó.
- **T2. Hàm chạy mới `run_screen(dir, command, stdin, env, timeout)`.** `run_tab` cũ giữ nguyên chữ ký và gọi `run_screen` với stdin `{}` và môi trường rỗng, rồi trả `screen.view`. Phần phân tích JSON dùng chung, nên một plugin trả kiểu mới vẫn đọc được qua `run_tab`.
- **T3. Cài đặt của plugin tới lệnh tab qua `PluginManager`.** Thêm `PluginManager::process_env(id)`: dựng `PluginEnv` từ khai báo cài đặt của plugin và `Context`, gọi `resolve()` như module đang làm. Giao diện gọi nó trước mỗi lần chạy lệnh, nên giá trị vừa lưu có hiệu lực ngay.
- **T4. Che bí mật trên chữ thô, trước khi phân tích.** `run_screen` thay mọi giá trị bí mật trong stdout và stderr bằng `***` (hàm `redact` module đang dùng) rồi mới đọc JSON. Nhờ vậy không ô nào của màn hình, không thông báo lỗi nào còn bí mật (điều 2, N2), và không phải đi từng trường.
- **T5. stdin là đường duy nhất cho dữ liệu người dùng (N4).** Ba dạng: `{}` (lệnh tab, nút không có ô), `{"inputs":{...}}` (nút có ô), `{"row":"<id>"}` (bấm dòng). Không ghép gì vào dòng lệnh.
- **T6. Dòng của bảng nhận hai dạng JSON.** Mảng ô như cũ, hoặc `{"id": "...", "cells": [...]}`. Cả hai thành cùng `Vec<String>` trong `rows`; `id` vào `More.row_ids`. Bảng cũ không đổi.
- **T7. Trạng thái của vùng tab giữ kiểu cũ, phần mới nằm trong `Panel`.** `State::Ready(TabView)` không đổi. `Panel` thêm: `more` của màn hình đang xem, `busy` (lệnh nào đang chạy), `notice` (lỗi của nút hoặc bấm dòng). Lệnh của nút chạy khi `state` vẫn là `Ready`, nên màn hình và chữ đã nhập ở nguyên chỗ (điều 10, 11). Chỉ lệnh mở đầu và "Thử lại" đi qua `Loading`.
- **T8. `TabArea` thêm thuộc tính tùy chọn.** `more`, `busy`, `notice` và `on_run` (nhận đích: nút nào hoặc dòng nào, ở phần nào, kèm giá trị các ô). Không có `on_run` thì nút gọi `on_action` như cũ, nên các chỗ dựng `TabArea` trong test đã khóa vẫn biên dịch và chạy như trước.
- **T9. Chữ đang nhập sống trong thành phần giao diện, khóa theo số lần màn hình được thay.** Màn hình mới thì thành phần dựng lại với `default` của nó (Q5); lệnh lỗi thì màn hình không thay nên chữ còn nguyên.
- **T10. Dòng bấm được là một nút thật trong ô đầu của dòng.** Ô đầu chứa `<button>` mang chữ của ô đó; bấm vào bất kỳ đâu trên dòng cũng chạy. Nhờ vậy dùng được bàn phím và có tên truy cập mà không phải tự gán vai trò cho `<tr>` (điều 13, 26).
- **T11. Ảnh trong `thread` hiện bằng `data:` URL, như khung Files đang làm.** Lõi kiểm lúc phân tích: đường dẫn tuyệt đối, là tệp, đuôi thuộc năm loại cho phép, không quá 10 MB; sai thì từ chối cả màn hình (điều 16, 25). Giao diện đọc tệp khi vẽ. Ứng dụng không có bộ thu nhỏ ảnh (crate `image` chỉ bật `ico`), nên ảnh được thu bằng CSS; **tổng ảnh của một màn hình không quá 30 MB**, ảnh vượt mức hiện tên tệp thay cho hình. Không thêm thư viện.
- **T12. Mở tệp kèm đi qua khung Files bằng một yêu cầu mới.** `FilesRequest` hiện có chỉ nhận đường dẫn dưới thư mục workflow. Thêm `FilesOpen` (đường dẫn tuyệt đối): khung Files tìm gốc chứa tệp, không có thì `add_root` thư mục chứa nó, rồi `open_file` (điều 17).
- **T13. Kiểm dạng ở lõi, một chỗ.** Kiểu ô lạ, `choice` không có `choices`, `timeout_s` ngoài 1 đến 600, `sections` lồng nhau, quá 12 phần, ảnh sai: `TabError::Shape` nêu đúng chỗ (ví dụ `actions[1].inputs[0]: unknown kind "x"`). Quá 500 tin thì cắt và đặt `truncated`, như bảng.
- **T14. Thời hạn.** `More` giữ thời hạn từng nút; giao diện truyền nó cho `run_screen`. Lệnh mở đầu và lệnh bấm dòng dùng 30 giây.
- **T16. Kiểm ô nhập ở hai nơi, mỗi nơi một việc (điều 29 đến 34).** Lõi kiểm khai báo lúc đọc JSON (tên trùng, quá 20 ô, `default` sai). Giao diện kiểm giá trị lúc bấm (`required`, dạng ngày) và cắt chữ ở 100 000 ký tự; hàm kiểm nằm ở lõi (`InputDecl::check`) để test không cần dựng giao diện.
- **T17. Lỗi tại chỗ của tệp kèm (điều 40) dùng chung chỗ hiện `notice`** của lỗi nút, không thêm kiểu thông báo mới.
- **T15. Ô `file` dùng hộp chọn tệp sẵn có** (`dialogs::pick_path`); ô `date` là `<input type="date">` của webview, cho giá trị `YYYY-MM-DD`.

## 1. Cấu trúc mã

| Chỗ | Việc |
|---|---|
| `ahw-core/src/plugin_tab.rs` | `Screen`, `More`, `InputDecl`, `InputKind`, `Message`, `Section`; `TabBody::Thread`, `TabBody::Sections`; `run_screen`; phân tích và kiểm dạng phần mới; che bí mật |
| `ahw-core/src/plugins.rs` | `PluginManager::process_env(id)` |
| `ahw-core/src/bin/ahw-test-plugin.rs` | chế độ `tab-echo`: in một màn hình `text` chứa stdin và các biến `AHW_SETTING_*` nó nhận, để test điều 1, 5, 13 |
| `ahw-app/src/plugin_tab.rs` | `Panel` (more, busy, notice); thuộc tính mới của `TabArea`; vẽ ô nhập, dòng bấm được, `thread`, `sections`; chạy lệnh với stdin, môi trường và thời hạn |
| `ahw-app/src/files_dock.rs`, `files_model.rs` | `FilesOpen`: mở một tệp theo đường dẫn tuyệt đối, thêm gốc nếu cần |
| `ahw-app/src/strings.rs`, `assets/app.css` | chữ và lớp mới |
| `ahw-app/src/a11y.rs` | test tên truy cập và bàn phím cho điều khiển mới |
| `plugins-mau/tab-mau/` (mới) | plugin mẫu cho phần mới (xem "Lệch với spec") |
| `plugins-mau/README.md` | mô tả JSON của ô nhập, bấm dòng, `thread`, `sections` |

## 2. Dạng JSON

```json
{
  "view": "sections",
  "sections": [
    { "title": "Đơn", "view": "table",
      "columns": ["Mã", "Trạng thái"],
      "rows": [ { "id": "7", "cells": ["AB-7", "Đang làm"] } ],
      "row_action": { "command": ["plugin.exe", "tab", "chi-tiet"] } },
    { "title": "Trao đổi", "view": "thread",
      "messages": [
        { "author": "Nguyễn Văn A", "time": "2026-12-15 09:30", "text": "đã nhận",
          "images": ["C:/du-lieu/anh/1.png"],
          "files": [ { "name": "bv.dxf", "path": "C:/du-lieu/tep/bv.dxf" } ] } ],
      "actions": [
        { "label": "Gửi", "command": ["plugin.exe", "tab", "gui"], "timeout_s": 120,
          "inputs": [
            { "name": "noi_dung", "label": "Nội dung", "kind": "multiline", "required": true },
            { "name": "tag", "label": "Tag", "kind": "choice",
              "choices": [ { "value": "u1", "label": "Nguyễn Văn A" } ] },
            { "name": "tep", "label": "Tệp", "kind": "file" } ] } ] }
  ],
  "actions": [ { "label": "Làm mới", "command": ["plugin.exe", "tab", "don"] } ]
}
```

`choices` nhận cả chuỗi trần (`"A"` nghĩa là giá trị và chữ hiện đều là `A`). `time` là chữ plugin đã định dạng; ứng dụng không đổi múi giờ.

## 3. Thứ tự làm và cỡ PR

Mỗi PR dưới 1500 dòng, vào `staging`, xanh riêng.

| PR | Nội dung | Spec |
|---|---|---|
| 1 | Lõi: `run_screen`, stdin, môi trường cài đặt, che bí mật, `process_env`; ô nhập và `timeout_s` trong `More`; chế độ `tab-echo` của plugin giả | điều 1 đến 9, 24, 25, 29 đến 31, 43, N2, N4 |
| 2 | Lõi: dòng có `id`, `row_action`, `thread`, `sections`, kiểm dạng và giới hạn | điều 12 đến 23, 25, 37, 38, 40, 41 |
| 3 | Giao diện: ô nhập, nút đang chạy, lỗi giữ màn hình, thời hạn, cài đặt tới lệnh | điều 1 đến 11, 26, 32 đến 35, 42 |
| 4 | Giao diện: bấm dòng, `thread` (ảnh, tệp kèm mở trong khung Files), `sections` | điều 12 đến 23, 26, 36, 39, 40 |
| 5 | Plugin mẫu, `plugins-mau/README.md`, bấm thử và `converge.md` | điều 27, 28 |

## 4. Kiểm thử

- **Lõi** (`ahw-core/tests/`, tên `tb..`): chạy plugin giả. Mỗi điều 1 đến 25 có ít nhất một test: môi trường tới lệnh; bí mật thành `***` trong ô bảng và trong lỗi; stdin đúng ba dạng; từng kiểu ô; từng lỗi dạng nêu đúng chỗ; giới hạn 500 tin, 12 phần; ảnh sai đuôi, quá cỡ, không tồn tại.
- **Giao diện** (test đơn vị trong `ahw-app/src/plugin_tab.rs`): dựng HTML từng kiểu; `Panel` qua các bước chạy, lỗi, màn hình mới; nút bị khóa khi đang chạy; chữ còn sau lỗi.
- **`a11y.rs`**: mọi ô nhập có nhãn; dòng bấm được là nút có tên; thứ tự Tab.
- **Khung Files**: `FilesOpen` với tệp trong một gốc có sẵn, và tệp ngoài mọi gốc.
- **N1**: cả bộ test hiện có qua mà không sửa.
- **Bước 9**: cài `plugins-mau/tab-mau`, bấm thử từng phần ở hai theme và cửa sổ 375 px.

## 5. Lệch với spec (PO đã duyệt ngày 16/12/2026, spec đã sửa theo)

- **Điều 28 ghi thêm ví dụ vào `plugins-mau/don-mau`. Không làm được như vậy:** test đã khóa `pl27_sample.rs` kiểm plugin đó có đúng một tab. Plan đặt ví dụ vào một plugin mẫu mới, `plugins-mau/tab-mau`. Cần PO đồng ý đổi điều 28, hoặc cho sửa test đó ở bước 7.
- **Thêm một giới hạn spec chưa có (T11):** tổng ảnh của một màn hình không quá 30 MB. Lý do: ảnh đi vào trang dưới dạng `data:` URL, không có bộ thu nhỏ.

## 6. Rủi ro

| Rủi ro | Xử lý |
|---|---|
| Thêm biến thể vào `TabBody` làm một chỗ `match` trọn không biên dịch | Chỉ có một chỗ, ở `ahw-app/src/plugin_tab.rs`, và PR 2 phải thêm nhánh cho nó; test đã khóa dùng `let ... else`, không `match` trọn |
| Che bí mật trên chữ thô làm hỏng JSON khi bí mật trùng một đoạn cú pháp (ví dụ bí mật là `"`) | Vẫn che (điều 43): màn hình bị từ chối như JSON sai, bí mật không lọt. Có test cho đúng trường hợp này |
| Màn hình nhiều ảnh lớn làm trang nặng | Giới hạn 30 MB mỗi màn hình (T11); đo ở bước 9 với 20 ảnh 1 MB |
| Lệnh 600 giây khóa các nút của tab suốt thời gian đó | Đúng theo điều 10. Người dùng vẫn đổi tab và dùng phần khác của ứng dụng; lệnh chạy ngoài luồng giao diện |
| Người dùng rời tab lúc lệnh đang chạy | Như hôm nay: kết quả của lần chạy cũ bị bỏ (bộ đếm `run`); tiến trình con vẫn chạy tới khi xong hoặc hết thời hạn |
| `FilesOpen` thêm gốc mới mỗi lần mở tệp ở thư mục lạ | `add_root` đã bỏ qua gốc trùng; gốc thêm ở lại danh sách, đã ghi ở điều 17 |

## 7. Chưa biết, phải tìm ra khi làm

- `<input type="date">` trong WebView2 của ứng dụng có hiện lịch chọn và trả `YYYY-MM-DD` không. Không thì dùng ô chữ có kiểm dạng.
- Khung Files có nhận yêu cầu mở tệp khi nó đang đóng không, hay phải mở khung trước (xem cách `FilesRequest` làm).
- `PluginEnv` dựng từ giao diện có đọc được kho khóa như lúc module chạy không (cùng `Context` thì có; chưa thử).
