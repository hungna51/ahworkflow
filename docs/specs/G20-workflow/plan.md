# G20: kế hoạch, checklist, chia việc

Spec: [spec.md](spec.md), PO duyệt 24/12/2026 cùng [bản mẫu 4](mau-4.html).
Mã: `hungna51/ahworkflow`, nhánh `feat/g20-workflow` từ `de56593`. Build, test, chạy thử trên AI-OFT.

## 1. Cách làm

Dùng lại máy móc G19, không dựng bộ chạy mới:

| Cần | Đã có | G20 thêm |
|---|---|---|
| Phiên chính của đơn, hàng đợi 5 phiên | `order_ai/hub.rs`, `donai/board.rs` | Không |
| Giao việc cho phiên, giữ khi tắt app | `donai/inbox.rs` (`Delivery`) | Điều kiện tạo `Delivery` có `Origin::Local` |
| Người được phép, quyền theo độ khó | `donai/settings.rs`, `donai/tools.rs` | Không nới |
| Chuông | `Notice`, `bell.rs` | Dòng có nút mở phiên |
| Đọc danh sách đơn | bản lưu danh sách, `order_sync.rs` | Đổi dòng thành `Don` để lọc |
| Gọi Claude Code | `claude/cli.rs` | Một lượt không công cụ, trả JSON |
| Màn hình kho | plugin `ohta-kho` | Nút nhảy vào mục |

**Phiên phụ (điều 21, 22):** là subagent của Claude Code trong phiên chính. Kết quả và lỗi tự về phiên chính, không cần AHW nối. Skill `ohta-lamdon` đã làm bước check độc lập theo cách này.

**Đang ở bước nào (điều 23):** đọc nhật ký phiên, lấy skill hoặc subagent được gọi gần nhất rồi so với `skill` của khối. Không khớp khối nào thì ghi "Không rõ đang ở bước nào". Không phải sửa skill.

**Thư mục skill:** `~/.claude/skills/<tên>` là bản cài chép từ OHTA_TOOL, có dòng ghi đường dẫn bản gốc. Sơ đồ và bản sửa ghi vào bản gốc; đoạn vừa sửa ghi luôn vào bản cài để lượt chạy sau dùng ngay. Không có dòng đó thì bản cài là bản gốc.

## 2. Tệp dữ liệu

| Tệp | Nội dung |
|---|---|
| `<skill>/so-do.json` | Khối, đường nối, liên kết kho, đoạn skill của từng khối, mã băm `SKILL.md` lúc vẽ |
| `<skill>/ban-cu/SKILL.<giờ>.md` | Bản skill trước mỗi lần lưu |
| `AHWorkflow/quy-trinh/quy-trinh.json` | Danh sách quy trình và điều kiện mở phiên của máy này |
| `AHWorkflow/quy-trinh/da-khop.json` | Đơn đã khớp điều kiện nào, lượt giờ nào đã chạy |
| `AHWorkflow/mo-ta/<mã>.json` | Một sơ đồ mô tả; bản cũ ở `mo-ta/cu/` |
| `AHWorkflow/workflows/cu/` | Ba workflow cũ |

## 3. Chia việc

| Mã | Việc | Chỗ sửa | Cần xong trước |
|---|---|---|---|
| W1 | Sơ đồ của skill: đọc, ghi, soát, báo cũ, thay đúng một đoạn, giữ bản cũ | `ahw-core/src/quy_trinh/{so_do,skill}.rs` | |
| W2 | Điều kiện: nhiều điều kiện, lọc, giờ, lỡ lượt, chỉ khớp một lần | `quy_trinh/dieu_kien.rs` | |
| W3 | Sơ đồ mô tả: lưu, bản cũ, khối con, nguồn đổi, xuất HTML | `quy_trinh/mo_ta.rs` | |
| W4 | Trợ lý: skill ra sơ đồ, sơ đồ ra đoạn skill, nguồn ra sơ đồ mô tả | `quy_trinh/tro_ly.rs` | W1, W3 |
| W5 | Bộ vẽ SVG chung và màn hình SKILL | `ahw-app/src/quy_trinh/` | W1 |
| W6 | Màn hình Mô tả | như trên | W3, W5 |
| W7 | Bảng điều kiện, dịch vụ nền, chuông, Chạy, Chạy thử, cất workflow cũ, bốn tab mặc định | như trên, `main.rs`, `shell.rs` | W2, W5 |
| W8 | Kho dữ liệu "Gồm những gì", Quy trình đang dùng | `plugin_kho*.rs`, repo kho | W5, phần kho 4 cấp |

Mỗi phần một commit, có test trước. Mở PR xếp chồng: lõi (W1 đến W4), màn hình (W5, W6), chạy thật (W7, W8). Đợt 2 (gỡ mã cũ) là PR riêng sau khi đợt 1 chạy ổn.

## 4. Checklist soát spec

| Câu hỏi | Trả lời |
|---|---|
| Sơ đồ và skill lệch nhau thì theo bên nào? | Skill (điều 4, 14) |
| Skill bị sửa ở ngoài lúc đang sửa? | So mã băm ngay trước khi ghi, khác thì dừng (điều 17) |
| Đoạn của khối không còn trong skill? | Khối ghi "Chưa rõ", không ghi đè (điều 12, 17) |
| Hai điều kiện cùng khớp một đơn? | Cùng quy trình: mở một lần. Khác quy trình: hỏi trên chuông (điều 30) |
| Đơn đang khớp sẵn lúc vừa đặt điều kiện? | Tính là đã thấy, không mở hàng loạt; Chạy thử vẫn liệt kê |
| Đọc danh sách đơn hỏng? | Không coi là danh sách rỗng, giữ nguyên sổ đã khớp |
| Đổi giờ máy, tắt máy qua đêm? | Chỉ báo lỡ lượt của hôm nay (điều 33c) |
| Tệp cài đặt hỏng? | Không tự mở phiên nào, báo rõ, không ghi đè tệp |

## 5. Dễ sai khi dùng thật

- Danh sách đơn đọc thiếu trang rồi coi đơn vắng mặt là đơn mới.
- Bật Tự mở khi có sẵn hàng chục đơn khớp, mở cả loạt.
- Tên skill có `..` hoặc ký tự lạ, ghi ra ngoài thư mục skill.
- Trợ lý trả đoạn skill không có trong tệp; phải soát từng đoạn có thật.
- `SKILL.md` dùng CRLF; thay một đoạn không được đổi kiểu xuống dòng của phần còn lại.

## Đợt 5: sơ đồ ngang, đơn đang chạy và chờ (PO duyệt 26/12/2026)

Mẫu: [mau-5-ngang.html](mau-5-ngang.html). Spec: mục 11, 11a, 11j–11l, 23a, 24a–24h, 12i–12k.

**Cách làm**

- `quy_trinh/ngang.rs` xếp sơ đồ một quy trình theo khung đang có: kho tri thức ở trên, kho dữ liệu ở dưới, các bước đi qua lại ở giữa. Chọn số cột để ít hàng nhất mà chữ còn đọc được. Khung quá nhỏ thì vừa chiều ngang, cuộn dọc. Dây kho chỉ đi qua khe giữa các khối.
- `order_ai/now.rs` gộp bốn nguồn: phiên đang chạy, hàng chờ của bảng phiên, việc trong hộp chưa giao, đơn chờ bạn. Nhật ký phiên chỉ đọc lại khi tệp đổi.
- `quy_trinh/chay.rs`: `Track` đọc bước và giờ của phiên, `add_matches` thêm dòng chuông khớp điều kiện mà chưa chạy.
- `quy_trinh/don.rs`: danh sách, khung tiến độ, và phần trả lời cho trợ lý.
- Trợ lý có công cụ đọc `process_orders`.

**Việc**

| # | Việc | Test |
|---|---|---|
| 1 | Xếp sơ đồ ngang, số bước, dòng "Khi:" trong khối | wf_100–103; wf_40–43 giữ nguyên |
| 2 | Giờ từng bước, lời nhắc bước khi skill đổi chỗ khác | wf_95, wf_108, wf_110 |
| 3 | Gộp đơn chạy, chờ, khớp điều kiện | wf_104, 105, 109 |
| 4 | Danh sách, tiến độ, sơ đồ sáng theo đơn | wf_106, 107, 111 |
| 5 | Công cụ của trợ lý | g22_what_runs_and_waits_is_read_without_asking, g22 về bảng công việc |

**Checklist soát spec**

- Mỗi nhóm của danh sách nói rõ gồm gì, ghi gì, có nút nào: đủ.
- Phiên không báo bước: ghi "Không rõ", không đoán. Bước bị bỏ qua: "Không báo".
- Đơn vừa xếp hàng vừa còn việc trong hộp, vừa khớp điều kiện vừa có phiên: chỉ hiện một dòng.
- Tắt mở lại app, chưa đọc được danh sách đơn từ Teams, không có đơn nào: có nói.
