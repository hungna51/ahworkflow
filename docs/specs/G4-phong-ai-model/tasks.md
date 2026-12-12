# Tasks G4 (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc một nhánh, một PR vào `staging`. Test mã `A-..` ở `tests.md`. Việc đánh số theo thứ tự làm; T1 làm trước hết vì mọi việc sau dựa vào model giả.

## Nền
- **T1.** Thêm `ureq` vào `ahw-core`; đo thời gian build trước và sau, kiểm biên dịch trên Windows không cần công cụ cài thêm. `tests/support/fake_model.rs` (máy chủ model giả `openai` và `anthropic`, kịch bản JSON) và chế độ công cụ thử của `ahw-test-plugin`. Test A-00 (máy chủ giả chạy đúng kịch bản). Đọc tài liệu chính thức của `ureq` 3.x và ghi nguồn.
- **T2.** `ai/models.rs`, dịch vụ `ai.models`, `models.json` (ghi nguyên tử); lệnh `list/add/update/remove_model`. Test A-10, A-11.

## Nguồn model
- **T3.** `ai/provider.rs`: loại `openai`. Đọc tài liệu chính thức của OpenAI và của DeepSeek/Ollama (tên trường token, lỗi, `Retry-After`), ghi nguồn ở đầu file. Test A-01, A-07.
- **T4.** `anthropic` (đọc tài liệu chính thức Anthropic Messages, ghi nguồn). Test A-02.
- **T5.** `cli`: chạy dòng lệnh, stdin/stdout, cờ hủy và giết cây dùng lại G3, đọc `usage` nếu có. Test A-03.
- **T6.** Giới hạn song song theo model (`ai.limits`) và nghỉ theo `Retry-After`. Test A-08.
- **T7.** `redact`: thay giá trị biến khóa bằng `***` ở lỗi, sự kiện, `run.log`. Test A-09.

## Khối AI
- **T8.** `registry::register_ai`, `FieldKind::Model` và `FieldKind::List`, `Group::Ai`; cấu hình và cổng. Test A-12.
- **T9.** `ai/skill.rs` và `ai/tool.rs`: đọc skill (kiểm tên thư mục, 20 KB), `[[tool]]` trong `plugin.toml`, mức rủi ro, thi hành công cụ qua `run_process`. Test A-04, A-05.
- **T10.** `ai/mod.rs` vòng tác nhân: dựng prompt, lặp gọi, `max_steps`, cửa sổ 95%, hủy, hết giờ, retry; bốn sự kiện mới. Test A-06, A-13, A-14.

## Chi phí
- **T11.** `ai/cost.rs`: `cost_report` và `estimate`. Test A-15, A-16.
- **T12.** Lớp lệnh `assign_model`, `assign_all`, `ahw model/cost/assign`. Test A-17, A-18.
- **T13.** `examples/7-ai/`. Test A-19.

## Giao diện
- **T14.** Trang Cài đặt > Model và API, Thử kết nối. Test A-20, A-21.
- **T15.** Hàng tab và tab Model & Chi phí. Test A-22, A-23.
- **T16.** Inspector khối AI, khối trên canvas, `palette.rs`. Test A-24, A-25.
- **T17.** CSS, `strings.rs`, phím tắt, hai theme, 1000 x 640 và 375 x 700. Test A-26.
- **T18.** `cargo fmt`, `clippy`, `test`; bước 9 chạy tay: tối, sáng, 1000 x 640, 375 x 700, một lần có khóa thật (PO đặt biến môi trường); chụp ảnh vào `converge.md`.

## Soát lệch (bước 6)
Spec, plan, tasks khớp: A1-3 → T2, T14; B4-5 → T8; B5-6 → T10; B6 → T9; B7-8 → T9; B9 → T8 (không có công cụ sửa luồng); B10 → T10, T5; B11 → T6; B12 → T5; B13 → T10, T16; C14-15 → T15; C16-17 → T11; C18 → T15, T16; D19 → T12; D20 → T13. Nguồn model loại `openai` và `anthropic` (Q1) → T3, T4. Không có việc ngoài spec. Chỗ cần xem lại khi làm: (1) T10 phụ thuộc T3 đến T9 nên không song song với chúng; (2) hủy cuộc gọi đang bay là xấp xỉ (plan 10), nếu PO cần hủy thật phải đổi thư viện; (3) `FieldKind::Model` và `List` ở T8 có thể làm đỏ test khóa của Inspector, dừng và xin PO nếu có; (4) T1 phải xong trước mọi test mạng, và mọi test dùng model giả, không gọi mạng thật.
