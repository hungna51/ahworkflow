# Hợp đồng tab Đơn (plugin ↔ AHW)

Áp dụng từ G14 v2 (việc B1). Mọi tên trường dưới đây đã có trong code; chỗ nào **mới** thì ghi rõ. Mọi ví dụ là dữ liệu bịa.

Lệnh: `teams-plugin tab don [nguon [tai_khoan]]`. Đối số CLI giữ nguyên. **Tab trong app không có input `tai_khoan`**: tab luôn dùng tài khoản mặc định `mac_dinh_workflow`; đối số `tai_khoan` thứ hai của lệnh CLI và công cụ vẫn có (G14 điều 2).

Hai kiểu trả lời, chọn theo stdin:

- Stdin **không có** khóa `truy_van`: bảng cũ (`view: "sections"`, chế độ xem của SharePoint), như trước.
- Stdin **có** khóa `truy_van` (kể cả `{}`): bảng dạng dữ liệu, mô tả dưới đây (`view: "bang_don"`).

## Vào

```json
{
  "inputs": { "nguon": "Đơn hàng" },
  "truy_van": {
    "che_do_xem": "ALL",
    "nhom": [{ "cot": "TT" }, { "cot": "HAN" }],
    "sap_xep": { "cot": "SL", "giam": true },
    "loc": {
      "TT": ["Đang check", "Chưa triển khai", ""],
      "NL": ["@Me"],
      "HAN": { "tuong_doi": "qua_han" }
    },
    "lo": 100,
    "con_tro": "…"
  }
}
```

| Khóa | Ý nghĩa |
|---|---|
| `inputs.nguon` | Tên nguồn (như cũ). Bỏ trống thì nguồn đầu. |
| `che_do_xem` | `ALL` hoặc tên chế độ xem đã lưu. Vắng thì dùng **chế độ mặc định** của danh sách (`ALL` khi chưa đặt). Tên không còn thì dùng chế độ mặc định của danh sách (nếu mặc định cũng không còn/lỗi thì `ALL`) và ghi vào `ghi_chu`. |
| `nhom` | Tối đa **2 cấp**, mỗi phần tử `{cot}` (tên trong của cột). Cột trùng hoặc quá 2 cấp: lỗi. |
| `sap_xep` | `{cot, giam}` hoặc `null`. Một cột. Cột cũng là cột nhóm thì chỉnh chiều của nhóm đó. |
| `loc` | Đối tượng `{<cột>: giá trị}`. Giá trị là **danh sách** (HOẶC trong một cột; giữa các cột là VÀ; tối đa 50 giá trị mỗi cột) hoặc `{"tuong_doi": …}`. |
| `lo` | Số đơn mỗi trang, 1 đến 500, mặc định 100. |
| `con_tro` | Chuỗi nhận ở trang trước (`con_tro` của trả lời). Chuỗi mờ: AHW chép lại, không sửa; nó mang dấu vân tay của truy vấn (không kể `lo`), nên cùng `con_tro` mà đổi `nhom`, `sap_xep`, `loc`, `che_do_xem` thì lỗi "`con_tro` không hợp lệ". Gửi kèm đúng `nhom`, `sap_xep`, `loc`, `che_do_xem` của trang đầu. |
| `tag` | **Mới (B6).** Danh sách tên tag (xem mục Tag): đơn thuộc **một trong** các tag (HOẶC), giao (VÀ) với chế độ xem và `loc`. `null`, `[]` và `["Tất cả"]` không lọc. Các tag phải **cùng một cột** (khác cột: lỗi "cùng một cột"; AHW thay tag cũ trước khi gửi). Tên lạ hoặc tag đã ẩn: lỗi "Không có tag". `con_tro` mang dấu vân tay của tag như của `loc`. |
| `ids` | **Mới (B5).** Danh sách `id` đơn (số hoặc chuỗi số), tối đa **500**, bỏ trùng. Plugin thêm `ID In (…)` (AND) vào truy vấn, ghép với `nhom`, `sap_xep`, `loc`, `che_do_xem`. Nhiều hơn 500 hoặc không phải số: lỗi, không gửi gì. `null`, `[]`, vắng: chạy như cũ. **Thứ tự:** nếu không có `sap_xep` và không nhóm, dòng trả về theo **đúng thứ tự `ids`** (thứ hạng của tìm kiếm), phân trang bằng `con_tro` kiểu vị trí (`lo` dòng một trang, `tong` ở trang đầu); có `sap_xep` hoặc `nhom` thì theo SharePoint như thường. |
| `tim` | **Mới (B5).** `{chuoi, nguoi?: [tên]}`. Plugin tự chạy `kho tim` rồi truy vấn `ids` như trên; xem "Tìm kiếm". Chuỗi rỗng và không có `nguoi`: coi như không tìm. Không đi cùng `ids` (lỗi). |
| `mo_tab` | **Mới (B5).** `true` ở lần mở tab: plugin chạy một vòng đồng bộ tăng dần ở nền (mặc định chỉ chạy khi kho cũ hơn 5 phút). |

Quy tắc ghi đè: `nhom`, `sap_xep`, `loc` nếu **có mặt** (kể cả `[]`, `null`, `{}`) thì thay phần tương ứng của chế độ xem; vắng thì lấy của chế độ xem. Nhờ đó AHW gửi trạng thái đang làm việc mà không phải lưu chế độ xem.

Giá trị trong `loc`:

- `"…"` thường: bằng giá trị đó. Cột ngày: `YYYY-MM-DD`. Cột số: chữ số. Cột Có/Không: `"Có"` hoặc `"Không"`.
- `""` (chuỗi rỗng): ô trống.
- `"@Me"`: người đang đăng nhập (chỉ cột người; email của tài khoản mặc định).
- `{"tuong_doi": "qua_han" | "hom_nay" | "7_ngay"}` (chỉ cột ngày): quá hạn (nhỏ hơn hôm nay **và** trạng thái không phải "Đã hoàn thành", "Đã nhập giá"; cột trạng thái lấy theo vai `trang_thai` của nguồn), đúng hôm nay, từ hôm nay đến 7 ngày tới. Danh sách trạng thái xong là cài đặt `trang_thai_xong` của plugin (ngăn cách `,` hoặc `;`; mặc định "Đã hoàn thành", "Đã nhập giá"). Nguồn chưa gán vai `trang_thai` thì chọn "Quá hạn" báo lỗi nêu vai thiếu.

Cột sai tên, giá trị sai dạng, quá giới hạn (50 giá trị mỗi cột, 100 giá trị tất cả các cột; không lọc và không sắp xếp được cột nhiều dòng; không sắp xếp được cột nhiều giá trị): lệnh thoát mã 1, thông báo tiếng Việt ở stderr nêu cột; không gửi truy vấn dữ liệu.

Lọc, nhóm, sắp xếp chạy **trên SharePoint** (CAML `ViewXml` trong `RenderListDataAsStream`), nên số đếm đúng cả khi chưa tải hết.

- Không sắp xếp thì đơn **mới nhất trước theo ngày tạo** (`Created` giảm dần).
- Cột nhiều giá trị (`nhieu: true`): nhóm theo cột đó thì plugin **giữ nguyên kết quả `GroupBy` của SharePoint**, một đơn nằm ở cả các nhóm của nó, đơn không có giá trị vào "(Trống)". Plugin không tự tách giá trị.

## Ra

```json
{
  "view": "bang_don",
  "nguon": "Đơn hàng",
  "che_do_xem": "ALL",
  "ap_dung": { "nhom": [], "sap_xep": null, "loc": {} },
  "ds_che_do_xem": [ { "ten": "ALL", "co_san": true, "mac_dinh": true, "ba": { "nhom": [], "sap_xep": null, "loc": {} } } ],
  "cot": [ { "ten": "TT", "ten_hien": "Trạng thái", "kieu": "choice", "nhieu": false,
             "lua_chon": [ { "gia_tri": "Đang check", "mau": "#F2C94C" } ] } ],
  "cot_hien": ["LinkTitle", "TT", "HAN"],
  "columns": ["Mã đơn", "Trạng thái", "Hạn"],
  "dong": [
    { "group": { "label": "Đang check", "count": 7, "level": 1 } },
    { "id": "12", "cells": ["AB-12", { "pills": [{ "label": "Đang check", "color": "#F2C94C" }] }, "2099-01-05"],
      "color": "#F5A9D0", "nhom": ["Đang check"] }
  ],
  "nhom": [ { "cot": "TT", "cap": 1 } ],
  "has_more": true,
  "con_tro": "…",
  "tong": 183,
  "ghi_chu": []
}
```

| Khóa | Ý nghĩa |
|---|---|
| `che_do_xem` | Chế độ xem đã áp dụng (sau khi rơi về `ALL` nếu tên không còn). |
| `ap_dung` | Bộ ba `{nhom, sap_xep, loc}` đã chạy thật (chế độ xem cộng phần ghi đè). Nút Nhóm, Sắp xếp, Filters theo đây. |
| `ds_che_do_xem` | Các chế độ xem: `ALL`, `Tiến độ` (`co_san: true`), rồi các chế độ xem đã lưu (`co_san: false`). `ba` là bộ ba của nó. |
| `cot` | **Mới.** Định nghĩa **mọi cột** (không ẩn) của danh sách, đọc từ SharePoint, **chỉ có ở trang đầu** (không có `con_tro` trong stdin). Xem dưới. |
| `cot_hien` | **Mới.** Tên trong của các cột hiện trong bảng, theo thứ tự: cột của chế độ xem mặc định của SharePoint; không đọc được thì cột có vai và `Title`. `columns` là tên hiển thị của chúng, cùng thứ tự. |
| `dong` | Các dòng của **một trang**, theo thứ tự hiện. Dòng đơn: `id`, `cells` (như cũ: chữ, `{pills}`, `{people}`), `color` (như cũ, nếu có). Dòng nhóm `{group: {label, count, level}}` (như cũ) **chỉ có khi đang nhóm**. `count` là cỡ nhóm do SharePoint đếm (cả phần chưa tải). |
| `dong[].nhom` | **Mới**, chỉ khi đang nhóm: nhãn các nhóm của dòng, cấp 1 rồi cấp 2. **Khóa dòng = (`nhom`, `id`)**: cùng một `id` có thể xuất hiện ở hai nhóm. |
| `nhom` | **Mới**, **chỉ khi đang nhóm**: `[{cot, cap}]`. |
| `has_more` | Còn trang sau. |
| `con_tro` | Gửi lại ở lần sau để lấy trang kế; `null` khi hết. Nhóm đang dở ở cuối trang sẽ được nối tiếp ở trang sau mà **không** có dòng nhóm lặp: AHW nối dòng vào nhóm cuối. |
| `tong` | Tổng số đơn khớp theo SharePoint (số tập hợp `ID`), hoặc `null` khi chưa biết (còn trang sau mà SharePoint không báo). Cột nhiều giá trị thì tổng không bằng tổng số đếm các nhóm. |
| `ghi_chu` | Danh sách chữ tiếng Việt để hiện cho người dùng (chế độ xem không còn, tệp lưu hỏng…). |

### `cot[]`

| Khóa | Ý nghĩa |
|---|---|
| `ten` | Tên trong (dùng trong `nhom`, `sap_xep`, `loc`). |
| `ten_hien` | Tên hiển thị. |
| `kieu` | Một trong `FieldKind` của AHW: `text`, `multiline`, `number`, `date`, `datetime`, `choice`, `multichoice`, `person`, `link`, `files`. Kiểu SharePoint không có ở đây (tra cứu, tính toán…) thì `text`. Cột Có/Không là `choice` với hai giá trị `Có`, `Không`. |
| `nhieu` | `true` khi cột cho phép nhiều giá trị (`AllowMultipleValues`, hoặc loại `*Multi`). Cột `person` nhiều giá trị: `kieu: "person"`, `nhieu: true`. |
| `lua_chon` | Chỉ `choice` và `multichoice`: `[{gia_tri, mau}]` theo thứ tự của danh sách; `mau` là màu `#RRGGBB` theo định dạng cột của SharePoint, không có thì màu trung tính. |
| `mau_nguoi` | Chỉ `person`, nếu cột định dạng màu. |

Kiểu ô và mẫu danh sách chọn do `kieu` quyết định, **không ghi cứng theo tên cột** (G14 nguyên tắc 2, 3).

## Chế độ xem

- Chỉ có sẵn **`ALL`** (không nhóm, không sắp xếp, không lọc; trang đầu là 100 đơn mới nhất). Chế độ dựng sẵn `Tiến độ` đã bỏ (xem `docs/specs/che-do-xem-mac-dinh/spec.md`); tên `Tiến độ` giờ đặt được cho chế độ đã lưu.
- Chế độ xem đã lưu = tên + `{nhom, sap_xep, loc}`, lưu **trên máy** theo danh sách (`che-do-xem.json` trong thư mục dữ liệu của plugin), kèm `mac_dinh: { <list_id>: <tên chế độ> }` (vắng khóa = `ALL`). Tệp này **tách** khỏi `views.json` của chế độ xem cũ. Tên không trùng (bỏ dấu, không phân biệt hoa thường) với `ALL` và chế độ xem khác; 1 đến 80 ký tự.
- Mỗi phần tử trong `ds_che_do_xem` có thêm `mac_dinh: true | false` (luôn đúng một phần tử `true`).
- Tệp lưu hỏng: tab báo trong `ghi_chu`, tệp giữ nguyên, không bị ghi đè bởi bất kỳ thao tác ghi nào.

### Lệnh `teams-plugin tab che-do-xem-luu [nguon]`

```json
{ "inputs": { "nguon": "Đơn hàng" }, "thao_tac": "luu", "ten": "Việc gấp",
  "truy_van": { "nhom": [], "sap_xep": null, "loc": { "TT": ["A"] } } }
```

`thao_tac`: `ds` (chỉ liệt kê), `luu` (`ten`, `truy_van`, `mau?`), `ghi_de` (`ten`, `truy_van`), `mau_ghi` (`ten`, `mau`), `doi_ten` (`ten`, `ten_moi`), `xoa` (`ten`), `mac_dinh` (`ten`), `bo_mac_dinh`. Trả `{view: "che_do_xem_ds", nguon, ds_che_do_xem, thong_bao}`. Lỗi: thoát mã 1, stderr tiếng Việt. `ALL` không đổi tên, không xóa, không ghi đè; đặt `mac_dinh` là `ALL` hoặc gọi `bo_mac_dinh` đều xóa khóa mặc định. Đổi tên chế độ đang mặc định thì giữ mặc định theo tên mới; xóa chế độ đang mặc định thì mặc định về `ALL`. Bộ ba của `luu` và `ghi_de` được kiểm bằng đúng bộ đọc của truy vấn (cột có thật, giá trị đúng dạng) nên chế độ xem sai không được lưu. Lệnh này không ghi gì lên SharePoint.

## Quy tắc màu dòng

- Mỗi chế độ xem (kể cả `ALL`) lưu tối đa **10** quy tắc màu trên máy trong `che-do-xem.json` (`DaLuu.mau`, riêng `ALL` ở `mau_all: { <list_id>: [...] }`), theo `docs/specs/mau-dong-theo-che-do-xem/spec.md`.
- Mỗi phần tử `ds_che_do_xem` có thêm `mau: [{ "cot", "dieu_kien", "gia_tri", "mau", "khong_con"?: true }]`.
- `dieu_kien`: `truoc_hom_nay`, `sau_hom_nay` (cột ngày `date`/`datetime`); `bang`, `chua` (cột `text`, `multiline`, `choice`, `multichoice`, `person`). `mau` là `#RRGGBB` (chuẩn hóa chữ hoa).
- Khi chế độ đang chạy có từ 1 quy tắc trở lên, plugin lấy màu quy tắc đầu tiên thỏa (không thỏa thì không tô màu; bỏ qua định dạng dòng của SharePoint). Cột của quy tắc đang hoạt động được plugin thêm vào `ViewFields` dù không nằm trong `cot_hien`.
- Cột của quy tắc không còn trong danh sách: bỏ qua khi tô và kèm `khong_con: true` trong `ds_che_do_xem[].mau`.
- `mau_ghi` (`ten`, `mau`) thay toàn bộ danh sách quy tắc sau khi kiểm; sai (quá 10, cột không có, điều kiện sai kiểu, thiếu giá trị cho `bang`/`chua`, hex sai) thì báo lỗi tiếng Việt và không ghi gì. `luu` nhận thêm `mau` tùy chọn để chép quy tắc khi "Lưu thành chế độ mới…".
- Đổi tên/xóa chế độ xem thì quy tắc đi theo/xóa theo. Tệp `che-do-xem.json` hỏng thì không ghi đè, tab báo `ghi_chu` và dùng màu SharePoint.

## Quy tắc tự động (Auto)

Lệnh: `teams-plugin tab auto [nguon]`. Lưu trên máy tại `auto-rules.json` (tách riêng khỏi `che-do-xem.json`), theo `docs/specs/auto-quy-tac-bang-don/spec.md`.

`thao_tac`: `ds`, `kiem`, `them`, `sua`, `bat`, `xoa`, `chay_thu`, `chay`.
- Quy tắc thêm mới luôn bắt đầu ở trạng thái `bat: false`.
- `chay_thu` đánh giá điều kiện và trả `du_kien`, không ghi SharePoint, không gửi tin, không gọi workflow, không ghi dấu `da_xu_ly`.
- `chay` thực thi `cap_nhat_cot` (hỗ trợ `@today`), trả `thong_bao_app` và `workflow_goi` để app xử lý thông báo và gọi workflow có sẵn; tự tạm dừng sau 3 lần lỗi liên tiếp; giữ 50 lần chạy gần nhất trong `lich_su`.

## Tìm kiếm (B5, G15)

Trả lời có thêm `tim` khi yêu cầu có `tim`:

```json
"tim": { "tong": 640, "bi_cat": true, "tam": false, "dang_lap": false, "cu": false, "ids": [812, 77] }
```

| Khóa | Ý nghĩa |
|---|---|
| `tong`, `bi_cat` | Số đơn khớp trong kho; `bi_cat` đúng khi hơn 500 (chỉ 500 đơn xếp hạng đầu được hiện): AHW báo "Có N đơn khớp, chỉ hiện 500…". Khi `tam`, `tong` lấy từ SharePoint. |
| `ids` | Các `id` đã dùng, theo thứ hạng. Trang sau gửi lại **`ids`** này (không gửi `tim`) cùng `con_tro`, để kho đổi giữa chừng không làm lệch trang. Không có khi `tam`: trang sau gửi lại `tim`. |
| `tam` | Kho chưa có hoặc đang lập: tìm tạm bằng `Contains` của SharePoint trên mã đơn (`Title`) và cột có vai `chu_y`; mọi từ phải khớp (ở mã đơn hoặc chú ý), khớp cả dấu. Nếu SharePoint từ chối `Contains` trên cột chú ý nhiều dòng thì chỉ tìm theo mã đơn (hỏi một lần, ghi vào `kho-tim-tam.json`). Tìm tạm **không tìm theo tên người**; chỉ có `nguoi` thì không trả đơn nào. |
| `dang_lap` | Kho đang lập: AHW ghi "Đang lập chỉ mục: chưa tìm được theo tên người". |
| `cu` | Kho cũ hơn 5 phút; plugin đã bắt đầu một vòng đồng bộ ở nền. |

Đồng bộ ở nền (G15 điều 4.1, 5.2): plugin chạy `kho dong-bo` thành **tiến trình con tách rời** (Windows: `CREATE_NO_WINDOW | DETACHED_PROCESS`) nên lệnh trả lời ngay. Lần mở đầu của (nguồn, tài khoản) hoặc kho còn `dang_lap`: lập kho (tối đa 600 giây một lượt; bị ngắt thì lần mở kế chạy tiếp từ lô cuối). Kho sẵn sàng: một vòng tăng dần khi `mo_tab` hoặc kho cũ hơn 5 phút, và sau khi plugin ghi lên danh sách (sửa đơn, lưu form, thêm tệp). Biến môi trường `AHW_TEAMS_KHONG_NEN` (có đặt là tắt) dành cho test.

Lệnh anh em của `tab don`, chạy như `tab che-do-xem-luu` (đổi phần cuối của lệnh tab; tài khoản mặc định của workflow; vào `{"chuoi": "…", "toi_da"|"gioi_han": n}`):

- `teams-plugin tab tim-goi-y [nguon]` → `{view: "tim_goi_y", goi_y: [{loai, gia_tri, so_don}], dang_lap}` (tối đa 6).
- `teams-plugin tab tim-nguoi [nguon]` → `{view: "tim_nguoi", nguoi: [{ten, so_don}]}` (danh sách "@").

Cả hai chỉ đọc kho trên máy (như `kho goi-y`, `kho nguoi`), không hỏi SharePoint.

## Tag lọc nhanh (G14 điều 10, 11)

Một bộ tag cho mỗi nguồn, dùng chung mọi chế độ xem. Mỗi tag lọc **một cột**: `{ten, cot, mau, mac_dinh, gia_tri: [..] | tuong_doi: "qua_han"}` (`gia_tri` gồm `""` cho ô trống). `Tất cả` luôn đứng đầu (`cot: ""`, không lọc, không ẩn, không sửa). `mau` là một trong 16 màu của `bang_mau`.

**Bộ mặc định** (lập từ cột, không ghi cứng trong logic):

- `Quá hạn`: có khi nguồn có cả vai `han` và vai `trang_thai`; là mục tương đối `qua_han` của cột hạn (cùng CAML với Filters; trạng thái xong lấy từ cài đặt `trang_thai_xong`).
- Nguồn đơn (mặc định): các tag của cài đặt `tag_mac_dinh` (mỗi tag `Tên` hoặc `Tên = giá trị, giá trị`, ngăn cách `;`; tên giá trị khớp lựa chọn của cột trạng thái không phân biệt hoa thường và dấu; dấu `*` là ô trống cộng mọi trạng thái chưa tag nào nhận). Bỏ trống thì dùng: Câu hỏi - Xác nhận, Đang check, Đang triển khai, Chưa triển khai / Khác (Khác = Chưa triển khai, trống và mọi trạng thái còn lại).
- Nguồn có tên trong cài đặt `nguon_tag_theo_trang_thai` (mặc định `Báo giá`): mỗi lựa chọn của cột trạng thái một tag (tối đa 8 tag đầu theo thứ tự của danh sách), phần còn lại cộng ô trống gộp vào `Khác`.

Tag tự tạo lưu trên máy, theo danh sách và theo **tài khoản** (`tag.json`, ghi nguyên tử), không chia sẻ. Tag của cột danh sách không còn thì không hiện. Tên không trùng (bỏ dấu, không phân biệt hoa thường) với tag nào, kể cả tag mặc định đang ẩn; 1 đến 40 ký tự.

### Lệnh `teams-plugin tab tag [nguon]`

Vào: `{ "inputs": {"nguon": "…"}, "thao_tac": "ds" | "dem" | "tao" | "sua" | "an" | "khoi-phuc" | "thu-tu", … }` (gạch dưới cũng được: `khoi_phuc`, `thu_tu`). Tab dùng tài khoản mặc định của workflow.

| `thao_tac` | Tham số | Việc |
|---|---|---|
| `ds` | | Liệt kê. Không gửi truy vấn dữ liệu. |
| `dem` | `che_do_xem` (mặc định `ALL`) | Thêm khóa `dem: {<tên tag>: số}`. Mỗi tag một truy vấn tổng hợp `ID.COUNT` (một dòng) trên SharePoint, **chỉ theo chế độ xem** (giữ `loc` của chế độ xem, bỏ nhóm và sắp xếp; không có ô tìm, không có Filters). `Tất cả` đếm chính chế độ xem. Tag không đếm được: `null` và một dòng `ghi_chu`. |
| `tao` | `ten`, `mau`, `loc` | Tạo từ `loc` như của truy vấn (đúng một cột; giá trị Filters đang tick, hoặc mục tương đối). Filters trống hoặc nhiều cột: lỗi. |
| `sua` | `ten`, `ten_moi?`, `mau?` | Đổi tên và/hoặc màu (tag mặc định cũng được; không sửa `Tất cả`). |
| `an` | `ten` | Tag mặc định thì ẩn, tag tự tạo thì xóa. Không ẩn `Tất cả`. |
| `khoi-phuc` | | Hiện lại tag mặc định đã ẩn, trả tên và màu gốc. Tag tự tạo giữ nguyên. |
| `thu-tu` | `ten: [tên theo thứ tự mới]` | `Tất cả` luôn đứng đầu; tên lạ: lỗi. |

Ra: `{view: "tag_ds", nguon, tag: [..], an: [tên gốc các tag mặc định đang ẩn], bang_mau: [16 màu], thong_bao, ghi_chu, dem?}`. Lỗi: thoát mã 1, stderr tiếng Việt, tệp không đổi. `tag.json` hỏng: `ds` và `dem` chạy với bộ mặc định và nêu tệp trong `ghi_chu`; các lệnh đổi từ chối và không ghi đè.

## Giới hạn đã biết

- Ô trống xếp **đầu** khi sắp xếp tăng dần (SharePoint làm vậy); spec G14 điều 6.3 muốn xuống cuối. Chưa xử lý, ghi ở `quyet-dinh.md`.
- Màu dòng lấy từ định dạng của chế độ xem mặc định của SharePoint; cột nào định dạng cần mà không nằm trong `cot_hien` thì không có giá trị khi tính màu.
- Sắp xếp theo cột chưa lập chỉ mục trên danh sách quá 5000 đơn có thể bị SharePoint từ chối; thông báo của Microsoft được chuyển nguyên văn.
