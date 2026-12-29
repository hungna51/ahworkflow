# G30 đợt 1: so mã với spec

Ngày: 28/12/2026. Spec: [spec.md](spec.md). Plan: [plan-dot-1.md](plan-dot-1.md).

| Điều của spec | Ở đâu trong mã | Kiểm bằng |
|---|---|---|
| 6 tới 9, 14, 18 danh sách công ty, khóa cất riêng | `ahw-core/src/cong_ty.rs`, `ahw-app/src/companies_page.rs` | `g30_01` tới `05`, `13`, `50`, `51`; mở app thử |
| 13 trạng thái kho | `cong_ty::check`, `company::use_health` | `g30_41`; app thử: kho tốt, kho thiếu khóa |
| 15 địa chỉ trả về kho khác | `Book::met` | `g30_16` |
| 16 không lấy dữ liệu công ty khác | `cong_ty::connect` | `g30_03`, `04`, `06`, `07` |
| 17 bỏ công ty | `Book::remove` | `g30_14`, `22`, `50` |
| 19 tới 22 chuyển kết nối cũ | `cong_ty::adopt`, `command::keep_as_secret` | `g30_08` tới `12`, `17`; app thử với cài đặt kiểu cũ |
| 23 tới 26 ô chọn công ty | `company::CompanyBar`, `key` của `Loaded` | `g30_40`; app thử |
| 27, 28 tab theo plugin và công ty | `plugin_tab::with_stores`, `company::NoCompany` | `g30_42` |
| 29 tới 31 đơn theo công ty | `cong_ty::for_turn`, `order_ai/hub.rs` | `g30_25`, `26`, `30`, `32`; app thử |
| 32 giá, quy trình theo công ty | `cong_ty::skill_fits` | `g30_27`, `31`; app thử |
| 34, 35 người sửa | `company::who`, `plugin_kho_bc::WhoBox` | test của hai tab kho; app thử |
| 77, 78 trợ lý | `assistant/app/companies.rs`, `ai/tool.rs`, `donai/tools.rs` | `g30_06`, `20` tới `24`, `28`, `33`, `34` |

## Chưa kiểm

- Gõ khóa kho vào ô bằng tay, và đổi công ty bằng cách bấm vào ô chọn. Công cụ điều khiển cửa sổ không cho làm hai việc này. Phần xử lý phía sau đã có test.
- Đổi công ty 20 lần khi mạng chậm (nghiệm thu 3). Màn hình cũ bị bỏ khi đổi, chưa đo trên mạng thật.
- Phiên AI thật trả lời theo kho của đơn (nghiệm thu 5). Công cụ đã có test, chưa chạy với model thật.
- Nền sáng và cửa sổ 520 px đã xem ở trang Các kho. Chưa xem 375 px.

## Khác với spec

- Điều 34: chưa đăng nhập thì nút sửa vẫn bấm được, nhưng hiện hộp báo cần đăng nhập và không gửi gì vào kho.
- Điều 35: công ty không dùng Teams thì lấy tên tài khoản Windows cho cả kho trên máy chủ, vì kho từ chối lần ghi không có tên người.
- Giá để tính CSV vẫn nằm ở plugin Làm đơn. Công ty khác không dùng tới được vì quy trình và skill `ohta-*` bị chặn.
