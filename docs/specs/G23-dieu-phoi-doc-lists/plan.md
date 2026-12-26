# G23: kế hoạch và danh sách test

## Số đo trước khi làm

Đọc cả nguồn Đơn hàng bằng plugin đang cài: 6,9 giây cho 3.828 dòng (26/12/2026). Dưới mức 10 giây của spec mục 10, nên mỗi lần hỏi đọc thẳng Lists, không dùng bản đồng bộ trên máy.

## Cách làm

| Chỗ | Việc |
|---|---|
| Plugin Teams, `liet-ke-don` | Trả thêm tổng số đơn, đơn đã xong hay chưa (theo cài đặt "Trạng thái đã xong"), tên các nguồn, và cột có tên bắt đầu bằng chữ được nêu |
| `donai/lists.rs` (mới) | Lọc, đếm, xếp nhóm, tìm đơn giao trùng. Ngày tính theo giờ Việt Nam |
| `donai/coordinator.rs` | `liet_ke_don`, `xem_don`; `tinh_trang` thêm dữ liệu Lists |
| `donai/teams.rs` | Tách phần "ai đã trả lời sau tin này" để dùng chung |
| `assistant/agent.rs` | Lượt đã chạy `xem_don` thì `mo_phien` hiện thẻ hỏi |
| `assistant/agent/claude_turn.rs` | `ToolSearch` chỉ nạp được công cụ `mcp__ahw__`; lời dặn mới cho Điều phối |

Lọc theo hạn làm ở AHW, không ở plugin: AHW phải đọc cả nguồn để tìm đơn giao trùng, kể cả đơn không khớp bộ lọc.

## Test

| Test | Kiểm |
|---|---|
| G23-01 | Đơn trong ngày: hạn hôm nay theo giờ Việt Nam, chưa xong, xếp đúng thứ tự, đếm đúng nhóm |
| G23-02 | Quá hạn, chưa ai nhận, theo người, theo trạng thái, khoảng ngày; STOP để riêng; danh sách bị cắt vẫn có tổng |
| G23-03 | Đơn giao trùng: có phiên AI chưa nộp, hoặc có bản vẽ trên máy; đơn đang check, chưa ai nhận, của AI thì không nêu; phiên không bị dừng |
| G23-04 | Không đọc được Lists: báo lỗi, không đưa đơn của AHW ra thay. Plugin cũ: báo cập nhật |
| G23-05 | Xem một đơn: cột, tin, ai trả lời và lúc nào; không đọc được chuỗi thì "chưa kiểm được" |
| G23-06 | Chuỗi dài: 15 tin mới nhất, mỗi tin cắt ngắn, có tổng số tin |
| G23-07 | Một mã ở hai nguồn: nêu cả hai. Danh sách chỉ đọc nguồn khác khi được nêu tên |
| G23-08 | Tình trạng phiên có trạng thái, hạn, người nhận trên Lists; Lists lỗi vẫn có phần của AHW |
| G23-09 | Chỉ chạy lệnh đọc của plugin; không có công cụ gửi, sửa, tải |
| G23-10 | Đã đọc tin của đơn thì mở phiên phải hỏi; chưa đọc thì chạy thẳng |
| G23-11 | `ToolSearch` chỉ nạp được công cụ của Điều phối |
| G23-12 | Hai tin gửi cùng chữ: mỗi tin có người trả lời riêng |
| G23-13 | Xem một đơn và tình trạng phiên cũng nêu đơn giao trùng |
| G19-236 | Nộp bài tag người phụ trách, không tag người check; không tìm ra người thì không gửi |
| I-HD-15 (plugin) | Tổng, đã xong, cột được nêu, tên nguồn |

G19-126 đổi danh sách công cụ từ hai thành bốn, theo spec mục 5.
