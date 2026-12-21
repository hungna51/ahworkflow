# Workflow mẫu (nghiệm thu G1)

Mỗi thư mục là một workflow chạy bằng `ahw` (xem `docs/specs/G1-engine/spec.md`, tiêu chí nghiệm thu).

| Thư mục | Minh họa |
|---|---|
| `1-chain` | Dây chuyền thẳng |
| `2-if` | Nhánh If |
| `3-merge-branch` | Merge nhánh |
| `4-split-gather` | Chia rồi gom |
| `5-broken` | Khối cố ý lỗi: `c` dừng với `paused_error` |
| `6-approval` | Khối Duyệt tay (G3): job thứ nhất duyệt, job thứ hai từ chối; `expected/approve.json` ghi quyết định theo thứ tự trigger |
| `8-goi-workflow` | Module gọi workflow khác (G11): gọi workflow `duoc-goi` (thư mục con cùng tên, nhập riêng vào thư mục dữ liệu) và gọi chính nó, có điểm dừng (job được gọi mang dữ liệu không còn là chuỗi nên đi ra `done`). `input.json` chỉ chạy nhánh dừng; nhánh gọi do `rw_examples.rs` (RW-32) chạy |
| `7-ai` | Khối AI (G4): model giả gọi công cụ `read` rồi trả lời; chạy không cần mạng, không cần khóa API. Chuỗi dừng ở khối `ai` (cổng `out` kiểu json không nối được vào `write_files`, cổng `in` kiểu file) |

Trong mỗi thư mục: `workflow.json`; `input.json` (các chuỗi `ahw trigger <wf> src --text`); `expected/<khối>.<cổng>.json` (giá trị cổng ra không nối dây, theo thứ tự trigger); `expected/paused.json` (chỉ ở mẫu lỗi: khối phải dừng); `model.json` (chỉ ở mẫu AI: kịch bản của model giả, test dựng máy chủ giả, khai báo model `fake` và công cụ `read` trong `$AHW_DATA_DIR`; chạy tay thì tự `ahw model add` rồi đặt công cụ vào `plugins/`). Chạy thử: chép thư mục ra chỗ khác, `ahw trigger`, rồi `ahw step` lặp lại. Test: `crates/ahw-core/tests/t15_examples.rs`.
