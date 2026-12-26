# G23: đối chiếu với spec

| Điểm trong spec | Chỗ làm | Test |
|---|---|---|
| Mục 5–8. Liệt kê, lọc, đếm, báo lỗi | `donai/lists.rs`, `coordinator.rs`; plugin `liet-ke-don` | G23-01, 02, 04; I-HD-15 |
| Mục 9–11. Xem một đơn, ai đã trả lời | `coordinator.rs`, `teams.rs` | G23-05, 06, 07, 12 |
| Mục 12–14. Tình trạng phiên có dữ liệu Lists | `coordinator.rs`, `status.rs` | G23-08, 13 |
| Mục 15–20. Cách hiểu, thứ tự, đơn giao trùng | `lists.rs`, lời dặn ở `claude_turn.rs` | G23-01, 02, 03, 13 |
| Mục 21–22. Chỉ đọc, công cụ khác bị chặn | `coordinator.rs`, `claude_turn.rs` | G23-09, 11; G19-127 |
| Mục 23. Đã đọc tin thì mở phiên phải hỏi | `assistant/agent.rs` | G23-10 |
| Mục 24–26. Phiên đơn không đổi, tài khoản AI | Không sửa | Test G19 cũ |

## Giới hạn đã biết

- Mục 23 tính theo **từng lượt**, đúng chữ của spec. Tin đã đọc ở lượt trước vẫn nằm trong cuộc chat, nên lượt sau mở phiên thì không có thẻ hỏi. Hỏi cả các lượt sau thì sau lần xem đơn đầu tiên, mọi lần mở phiên đều hỏi.

## Làm kèm

- Nộp hoàn thành tag người phụ trách ở cột 担当者 (spec G19 mục 46e). Trước đây ô "Người phụ trách" trong Cài đặt để trống thì tag người check. Test: G19-236.
- Thử thật ngày 26/12/2026 lộ lỗi: plugin `context-mode` trong Claude Code của người dùng cất mọi kết quả trên 4 KB vào kho riêng, đọc lại bằng công cụ `ctx_search`. Phiên đơn và Điều phối mở với `--strict-mcp-config` nên không có công cụ đó: AI không thấy danh sách đơn và trả lời sai. Nay AHW tắt riêng plugin này khi mở các phiên đó; cấu hình của người dùng giữ nguyên. Test: G23-14.
