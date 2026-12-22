# G18c: kế hoạch, việc và test (phần app)

## Cách làm

- `ahw-core/src/plugin_kho.rs` đọc dữ liệu; `TabBody::Kho` là một kiểu màn hình như `bang_don`.
- `ahw-app/src/plugin_kho.rs` vẽ. Mọi thao tác là `Target::Query`, tức chạy lại lệnh của chính tab.
- `TabArea` nhường cả cảnh đang tải và cảnh lỗi cho màn hình này, vì mẫu vẽ chúng khác tab thường.
- Câu trả lời mới của kho không dựng lại màn hình, nên ô bên và chữ đang gõ còn nguyên.

## Test

| Test | Kiểm |
|---|---|
| `ahw-core/tests/g18c_kho_tri_thuc.rs` | Đọc dữ liệu, dữ liệu hỏng, nhận ra lệnh của tab |
| `plugin_kho::tests` | Ba cảnh, tìm kiếm, đếm việc chờ, quy chuẩn hai cấp, gợi ý, mọi ô và nút có tên |
| `plugin_tab::tests::a_new_answer_of_the_knowledge_store_keeps_the_screen` | Lỗi mạng giữ dữ liệu; câu trả lời mới giữ màn hình |

## Bước 9

Chạy component thật với plugin và kho thật (dữ liệu bịa) trong trình duyệt: 1360x800 và 375x812, mỗi cỡ cả nền tối và nền sáng.
Cửa sổ app thật chưa bấm thử được: WebView2 159 không mở cổng gỡ lỗi trên máy này, và chưa có người cho phép điều khiển cửa sổ.
