# Tasks G5d2 (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc một nhánh, một PR vào `staging`. Test mã `AD-..` sẽ ở `g5d2-tests.md` (bước 7, PO khóa). Viết test trước, rồi mới viết code; không sửa test khóa. Cần G5a T5 (đã vào `staging`, PR #320) và G5d1 D3, D5, D7 (vòng tác nhân, công cụ sửa luồng, hộp chat) đã vào `staging`; M1 và M2 không cần d1 nên bắt đầu được ngay.

## Lõi (không giao diện)
- **M1.** `command.rs`: `Editor::detached(wf, ctx, types)` (cùng `edit_for`, `History`, `undo`, `redo`; `commit` không khóa, không `guard`, không ghi đĩa, không phát `WorkflowChanged`) và `Editor::commit_merged(edits, label)` (một revision, một bước hoàn tác, nhãn); `history.rs`: nhãn tùy chọn ở `Step`, chữ ký `record` cũ giữ nguyên. Test AD-01 đến AD-03.
- **M2.** `assistant/merge.rs`: hàm thuần `merge(base, live, draft, writers)`, `Key`, `Conflict`, `Blocked`, đổi mã khối trùng (J6), `validate`, sinh `Edit` theo thứ tự an toàn, `guard::check` (chặn a đến c). Test AD-04 đến AD-12.
- **M3.** `assistant/draft.rs` và `hub.rs`: `Draft` (nháp là `Editor::detached` + `base`), `draft.json` ghi nguyên tử (J12), `merge_now`, tóm tắt thay đổi, `FlowHub` (`editor_for` mở `Editor` ẩn khi tab đóng, bảng "ai sửa gần nhất" J4, khóa gộp theo workflow J16). Test AD-13 đến AD-17.
- **M4.** `assistant/compact.rs`, `session.rs` (`SessionEvent::Summary`, `SystemNote`, `replay_compacted`), `prompt.rs` (mục tóm tắt có nhãn "dữ liệu", J15): điều kiện 80%, điểm cắt giữ 16% tại tin người dùng, gọi tóm tắt qua `Provider` và `Limits`, che khóa, lỗi thì giữ lịch sử. Test AD-18 đến AD-23.

## Nối vào Trợ lý
- **M5.** `FlowAccess` (trait) đặt dưới công cụ luồng của D5; nháp tạo ở lệnh sửa đầu tiên (J8); `run`, `create_job`, `step`, `pause_block`, `resume_block` gọi `merge_now` trước, chặn (d) khi `LockedElsewhere`; tự gộp ở cuối lượt kết thúc bình thường, giữ nháp khi Dừng, lỗi hoặc bị từ chối; `undo` và `redo` của chat chỉ chạm nháp và từ chối khi chưa có nháp (J14). Cần D3 trả lý do kết thúc lượt (`TurnEnd`: bình thường, dừng, lỗi, bị từ chối); nếu D3 chưa có, M5 thêm. Test AD-24 đến AD-27.
- **M6.** `assistant/pool.rs`: `ChatPool` (trạng thái nghỉ, chạy, chờ xác nhận, có nháp; tối đa 3 đang chạy; `start_turn` trả `Full`; dừng riêng từng cuộc; thẻ xác nhận theo cuộc; chỗ gọi model xin qua `ai::Limits`; `recover` sau khi tắt giữa lượt, J17; tin hệ thống giữa các cuộc khi xung đột). Test AD-28 đến AD-31 và AD-41.
- **M7.** `actions.rs`: `ActionLog::with_chat` (thêm `chat`, không đổi chữ ký `record` và `Actor`), dòng `merge` và `conflict`; `report.rs`: dòng "Trợ lý" tách theo cuộc; che khóa ở `draft.json`, tóm tắt, tin hệ thống, `actions.jsonl`. Test AD-32 đến AD-34.

## Giao diện
- **M8.** `ahw-app/src/assistant.rs`: danh sách cuộc chat và trạng thái, "Chat mới", đổi tên, dừng từng cuộc, thẻ nháp (số thay đổi, Gộp, Bỏ nháp, tóm tắt), vạch "Đã tóm tắt N tin cũ", chỉ báo ở bong bóng, bàn phím và tên truy cập. Test AD-35 đến AD-37.

## Hoàn thiện
- **M9.** `ahw assistant chats` và `ahw assistant draft <id> --merge|--discard`, CSS (`node tools/app-css/build.mjs`), chuỗi, hai theme, 1000 x 640 và 375 x 700, ảnh chụp vào `converge.md`; bước 9 theo `g5d2-tests.md` (có một lần thử tóm tắt với model thật, PO). Test AD-38 đến AD-40.

## Chia việc hai máy
Phụ thuộc: M2 ← M1; M3 ← M1, M2; M4 ← D3; M5 ← M3, D5; M6 ← D3, D4, M5; M7 ← T5, M3, M6; M8 ← D7, M3, M6; M9 ← tất cả.

| Máy | Việc theo thứ tự |
|---|---|
| **Máy 2** | M1 → M2 → M3 → M4 (lõi thuần, không giao diện, không cần d1 trừ M4) |
| **Máy 1 (robot)** | M5 → M6 → M7 → M8 → M9 |

M1, M2, M3 không chờ d1 nên máy 2 làm được ngay sau khi xong thẻ đang cầm. M5 trở đi chờ D3, D5, D7 của d1.

## Soát lệch (bước 6)
- Spec 1, 3, 4 (ba cuộc, giới hạn song song, thẻ theo cuộc) → J9 → M6; tiêu chí 1 → AD-28 đến AD-31.
- Spec 2, 17 (trạng thái, danh sách, thẻ nháp, bàn phím) → M8; tiêu chí 17 → AD-35 đến AD-37 và kiểm tay.
- Spec 5 (chi phí) → M7; tiêu chí 16 → AD-33.
- Spec 6, 7 (nháp, điểm gộp) → J2, J8 → M1, M3, M5; tiêu chí 8, 9 → AD-13, AD-24 đến AD-26.
- Spec 8, 9, 10 (gộp ba bên, xung đột, chặn) → J1, J3, J5, J6, J7 → M2; tiêu chí 2 đến 7 → AD-04 đến AD-12.
- Spec 11 (một bước hoàn tác, nhật ký) → J7, mục 4 của plan → M1, M7; tiêu chí 11 → AD-02, AD-03, AD-32.
- Spec 12 (nháp trên đĩa) → J12 → M3; tiêu chí 10 → AD-14 đến AD-16.
- Spec 13 đến 16 (nén) → J10, J11, J15 → M4; tiêu chí 12 đến 14, 20 → AD-18 đến AD-23.
- Spec 18 (dòng lệnh) → M9; AD-38.
- Tiêu chí 15 (khóa không lộ) → M7; AD-34.
- Tiêu chí 18 (`undo` của chat) → J14 → M5; AD-27.
- Tiêu chí 19 (khôi phục sau khi tắt) → J17 → M6; AD-41.
- Hai gộp đồng thời → J16 → M3; AD-17 (xếp hàng) và tiêu chí 2.
- **Lệch đã sửa khi soát:** (1) plan mục 5 ghi M1 phụ thuộc T5; T5 đã vào `staging` (PR #320) nên M1 và M2 không còn chờ gì. (2) Điểm gộp "cuối lượt kết thúc bình thường" và "giữ nháp khi Dừng, lỗi, bị từ chối" cần vòng tác nhân báo lý do kết thúc lượt; plan chưa nêu thành yêu cầu, nay ghi ở M5 (D3 trả `TurnEnd` hoặc M5 thêm). (3) Test khôi phục sau khi tắt (tiêu chí 19) và hai gộp đồng thời chưa có mã `AD-..` trong plan; thêm AD-41 (M6) và dùng AD-17 (M3) khi viết `g5d2-tests.md`. (4) Plan để `FlowAccess` ở M5 nhưng M3 `Draft` đã cần giao diện trừu tượng cho công cụ luồng; M3 định nghĩa trait, M5 nối.
- **Không còn lệch.** Không có việc nào không có test, không có test nào không có việc.
