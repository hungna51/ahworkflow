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

Trong mỗi thư mục: `workflow.json`; `input.json` (các chuỗi `ahw trigger <wf> src --text`); `expected/<khối>.<cổng>.json` (giá trị cổng ra không nối dây, theo thứ tự trigger); `expected/paused.json` (chỉ ở mẫu lỗi: khối phải dừng). Chạy thử: chép thư mục ra chỗ khác, `ahw trigger`, rồi `ahw step` lặp lại. Test: `crates/ahw-core/tests/t15_examples.rs`.
