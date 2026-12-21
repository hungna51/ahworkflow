# Checklist: chế độ xem mặc định của bảng đơn

Bước 4 (Checklist) của quy trình spec-driven, soát `spec.md` và `plan.md` cùng thư mục. QA duyệt rồi mới sang bước 5–7.

## Soát đủ và rõ của spec

### 1. Bỏ chế độ cũ
- [x] **1.1**: Danh sách chưa có chế độ đã lưu chỉ hiện `ALL` và `+ Thêm chế độ xem`. Rõ, test được.
- [x] **1.2**: Bỏ hoàn toàn `Tiến độ` dựng sẵn khỏi `ds_che_do_xem`, không còn là tên giữ chỗ; chỉ còn `ALL` là tên giữ chỗ. Đặt tên `Tiến độ` cho chế độ mới hợp lệ. Rõ, test được.
- [x] **1.3**: Xóa `Tiến độ2` khỏi `%LOCALAPPDATA%\ahw-plugin-teams\che-do-xem.json` là việc dữ liệu thật một lần của PO, không code vào app/plugin. Rõ.
- [ ] **1.4**: *Lệch giữa `spec.md` và `plan.md` — cần QA/PO chốt.*
  - `spec.md` §1.4 ghi: yêu cầu cũ truyền `che_do_xem: "Tiến độ"` (tên không còn) → dùng **chế độ mặc định của danh sách** và ghi vào `ghi_chu`.
  - `plan.md` (mục Thiết kế plugin #3 và mục Test cần khóa) lại ghi: `che_do_xem: "Tiến độ"` cũ → **`ALL`** và ghi vào `ghi_chu` (do định dùng lại nhánh fallback cũ ở `tab_bang_don.rs:178`).
  - **Đề xuất chốt**: theo đúng `spec.md` §1.4 (tên không còn → dùng `mac_dinh` của danh sách; nếu `mac_dinh` cũng không còn/lỗi thì rơi về `ALL`), kèm `ghi_chu`.

### 2. Đặt chế độ xem mặc định
- [x] **2.1**: Chuột phải chế độ xem trong menu hiện menu ngữ cảnh có "Đặt làm mặc định". Có sẵn `on_context` trong `Listbox`. Rõ, kiểm được cả chuột phải, phím Menu và Shift+F10.
- [x] **2.2**: Lưu `mac_dinh` riêng theo từng `list_id` trên máy trong `che-do-xem.json`. Rõ, test được.
- [x] **2.3**: Chưa đặt thì mặc định là `ALL`. Đặt `ALL` làm mặc định được (xóa khóa `mac_dinh`). Rõ, test được.
- [x] **2.4**: Nhãn nhỏ "Mặc định" trong menu; chuột phải vào chế độ đang mặc định (không phải `ALL`) hiện thêm "Bỏ mặc định". Rõ, test được.
- [x] **2.5**: Xóa chế độ đang mặc định → về `ALL`; đổi tên chế độ đang mặc định → vẫn là mặc định. Rõ, test được.

### 3. Tự chuyển tới chế độ mặc định
- [x] **3.1**: Mở tab đơn (kể cả đóng rồi mở lại) → bảng hiện chế độ mặc định của danh sách. Đường `first_stdin()` đã không gửi `che_do_xem`. Rõ.
- [x] **3.2**: Đổi chế độ trong lúc dùng không đổi mặc định. Rõ.
- [x] **3.3**: Tên mặc định không còn (hoặc `che-do-xem.json` hỏng) → dùng `ALL` và báo `ghi_chu`, không lỗi, không ghi đè tệp hỏng. Rõ, test được.
- [x] **3.4**: Tag và ô tìm kiếm không thuộc chế độ xem. Rõ.
- [ ] **3.1 (tình huống phụ)**: *Cần xác nhận nhẹ.* Khi người dùng đang ở tab đơn và bấm **chuyển tab nguồn** (ví dụ `Đơn hàng` → `Báo giá`), code hiện tại (`plugin_bang.rs:593`) gửi cứng `run_stdin_with(&name, "ALL", ...)`. Spec chỉ nói "mỗi lần người dùng mở tab đơn".
  - **Đề xuất**: giữ nguyên hành vi đổi nguồn hiện tại (không sửa ngoài phạm vi), chỉ về mặc định khi mở tab đơn (từ plugin gửi `che_do_xem` vắng). Nếu PO muốn đổi nguồn cũng vào mặc định của nguồn mới thì chỉ cần bỏ `"ALL"` ở `plugin_bang.rs:593`.

### 4. Lưu bộ lọc
- [x] **4.1**: Chuột phải vào chế độ xem **đang chọn** hiện "Lưu bộ lọc" **chỉ khi** `{nhom, sap_xep, loc}` hiện tại (`orders.applied`) khác bộ ba đã lưu (`view.query`). Tag, tìm kiếm, cột hiện không tính. Rõ, test được.
- [x] **4.2**: Với chế độ đã lưu, "Lưu bộ lọc" (`ghi_de`) ghi đè bộ ba của chính nó; giữ nguyên tên và trạng thái mặc định. Rõ, test được.
- [x] **4.3**: Với `ALL`, mục đổi thành "Lưu thành chế độ mới…" (mở hộp đặt tên sẵn có, gọi `luu` theo luật 1–80 ký tự, không trùng). Rõ, test được.
- [x] **4.4**: Bộ ba lưu qua cùng bộ đọc truy vấn như `luu`; sai thì không lưu và báo lỗi tiếng Việt. Rõ, test được.

### 5. Hợp đồng plugin & đồng bộ tài liệu
- [x] **5.1**: `ds_che_do_xem` bỏ `Tiến độ`, thêm `mac_dinh: bool` (đúng một phần tử `true`). Rõ, test được.
- [x] **5.2**: Vắng `che_do_xem` → dùng mặc định của danh sách. App không cần sửa `first_stdin()`. Rõ.
- [x] **5.3**: `tab che-do-xem-luu` thêm `mac_dinh` (`ten`), `bo_mac_dinh`, `ghi_de` (`ten`, `truy_van`). Sửa `docs/specs/G14-v2/hop-dong.md` trong PR app, PR plugin dẫn chiếu. Rõ.
- [x] **5.4**: Không ghi gì lên SharePoint. Rõ.

## Trường hợp biên đã soát

- Chuột phải vào dòng `+ Thêm chế độ xem`: không mở menu ngữ cảnh.
- Chuột phải vào `ALL`: không hiện "Đổi tên", "Xóa", "Bỏ mặc định"; chỉ hiện "Đặt làm mặc định" (nếu `ALL` chưa mặc định) và "Lưu thành chế độ mới…" (nếu đang chọn `ALL` và bộ ba khác mặc định rỗng).
- Chuột phải vào một chế độ đã lưu **không phải** chế độ đang chọn: không hiện "Lưu bộ lọc" (chỉ hiện "Đặt làm mặc định", "Đổi tên", "Xóa"; và "Bỏ mặc định" nếu nó đang là mặc định).
- Tệp `che-do-xem.json` cũ chưa có khóa `mac_dinh`: đọc được bình thường nhờ `#[serde(default)]`, mặc định là `ALL`.
- Tệp `che-do-xem.json` hỏng: không lệnh ghi nào (`luu`, `doi_ten`, `xoa`, `mac_dinh`, `bo_mac_dinh`, `ghi_de`) được ghi đè tệp hỏng.
- Đổi tên hay xóa một chế độ **không** phải mặc định: `mac_dinh` giữ nguyên.
- App mới chạy với plugin cũ (không có khóa `mac_dinh`): `views_of` coi là `false`, không vỡ.
- Plugin có chế độ `Tiến độ` do người dùng tự đặt tên sau khi bỏ `Tiến độ` dựng sẵn: đổi tên, xóa, đặt mặc định, ghi đè được bình thường như mọi chế độ đã lưu khác.

## Rủi ro & lưu ý thực thi

- `GLOSSARY.md` không có ở gốc repo `ahworkflow` (đã kiểm khi đọc tài liệu đầu vào).
- Các test cũ đòi `Tiến độ` (`BG-107` ở app và các test ở plugin) sẽ được cập nhật ở bước 7 vì spec điều 1.2 đổi hợp đồng (ghi rõ lý do trong PR).
- `che-do-xem.json` dùng chung giữa app thật và bản thử: khi kiểm thử ở bước 9 phải sao lưu hoặc dùng bản sao.
- Xóa `Tiến độ2` là việc PO tự làm sau khi plugin mới phát hành, ghi rõ trong mô tả PR.

## Cần QA duyệt trước khi sang bước 5–7

1. Chốt điểm lệch **1.4** (`che_do_xem: "Tiến độ"` cũ): theo `spec.md` (rơi về `mac_dinh` của danh sách, rồi mới tới `ALL`) hay theo `plan.md` (luôn rơi về `ALL`)?
2. Chốt điểm **3.1 phụ** (bấm chuyển tab nguồn trong lúc đang mở tab đơn): giữ nguyên `ALL` hiện tại hay đổi sang dùng mặc định của nguồn mới?
