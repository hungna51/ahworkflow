# Tasks G6 (bước 5, AI tự làm; bước 6 ở cuối)

Mỗi việc một nhánh, một PR; mỗi việc thành một GitHub issue theo `docs/agents/issue-tracker.md` (chưa tạo, chờ PO cho phép). Mã tiêu chí `A..` ở `spec.md`. Test viết ở bước 7 trước khi làm T2 trở đi; không sửa test khóa. Việc do người làm (PO) ghi riêng ở "Việc của PO".

## Nền
- **T0.** Spike S1 đến S4 của `plan.md` mục 5. Kết quả ghi vào `spikes.md` cạnh file này (lệnh `dx bundle` chính xác, cờ cài im lặng, cách mở lại app, cách ký minisign, S4 có nâng được cam kết "bản cũ còn nguyên" không). Không merge code vào `main`. Chặn: T5, T7. Nếu S1 hoặc S2 không đạt: dừng, hỏi lại PO (đổi Q2).
- **T1.** (A1, A9 một phần) Đổi `[workspace.package].version` từ `0.0.1` lên `0.1.0`. Cài đặt thêm trang "Cập nhật" (`Page::Update`, cuối danh sách; sửa hai test khóa G5 theo `tests.md`) chỉ có dòng "Phiên bản" lấy từ `CARGO_PKG_VERSION`; chuỗi ở `strings.rs`. Độc lập, nhỏ, PR đầu tiên.

## Lõi (`ahw-core`)
- **T2.** (A2, A3) `ahw-core/src/update.rs`: `Manifest` (đọc `latest.json`, thiếu trường hoặc hỏng thì lỗi có kiểu), `is_newer` (crate `semver`), `check(current, url)` với thời gian chờ 10 giây; `settings.rs` thêm `auto_check_updates`, `last_notified_version`, `last_run_version`. Thêm crate `semver`. Độc lập với T6.
- **T3.** (A4) Cùng module: `download(&Manifest, dir)` (xóa file dở khi lỗi), `verify` (SHA-256 rồi minisign, thêm `sha2`, `minisign-verify`), `install_command(file, exe)` dựng lệnh cài (theo kết quả S2). Test dùng máy chủ giả trên `127.0.0.1` và một chữ ký tạo bằng khóa thử; không gọi mạng thật. Sau T2, T0 (S2, S3).

## Giao diện (`ahw-app`)
- **T4.** (A3, A6) `ahw-app/src/update.rs`: tác vụ nền kiểm khi mở app (không tính "mở lần hai"), trạng thái, thông báo "Có bản X" vào chuông một lần cho mỗi phiên bản; mục "Cập nhật" thêm công tắc "Tự kiểm tra bản mới" và nút "Kiểm tra ngay" (hiện kết quả hoặc lý do lỗi). Sau T1, T2.
- **T5.** (A5, A8 một phần) Nút "Cập nhật" (đổi thành "Đang tải…" khi tải), hộp "Cài và khởi động lại?", nối với `Shutdown::begin` và hộp "Dừng và thoát" của khay; chạy `install_command` rồi thoát; "Hủy" giữ file đã tải; lần mở sau báo "Đã cập nhật lên X" một lần (`last_run_version`). Sau T3, T4, T0.

## Phát hành
- **T6.** (A7, A10) `tools/release/check-tag.mjs` (tag khớp `version`, tag thuộc `main`), `tools/release/make-latest-json.mjs` (băm, chữ ký, ghi chú từ tiêu đề PR), `crates/ahw-app/Dioxus.toml`. Có test Node cho hai script. Độc lập với T2 đến T5.
- **T7.** `.github/workflows/release.yml`: job `build` (`environment: release-sign`, tạo bản nháp) và job `publish` (`environment: release`, chờ duyệt). Sau T6, T0 (S1, S3) và "Việc của PO" mục a, b.

## Hoàn thiện
- **T8.** (A9) CSS (`node tools/app-css/build.mjs`), tên truy cập và thứ tự Tab cho mục "Cập nhật", hai theme, 1000 x 640 và 375 x 700, ảnh chụp app thật vào `converge.md`. `cargo fmt`, `clippy`, `test` xanh. Sau T5.
- **T9.** (A8) Phát hành thử `v0.1.0` rồi `v0.1.1` bằng quy trình thật, cập nhật app thật từ `0.1.0` lên `0.1.1` trên Windows 11, ghi kết quả vào `converge.md`. Sau T7, T8 và "Việc của PO" mục c.

## GitHub issue (đã tạo 2026-12-15)

T0 #390, T1 #391, T2 #392, T3 #394, T4 #395, T5 #396, T6 #393, T7 #397, T8 #398, T9 #399. Mỗi issue ghi nhánh nền `test/g6-red-tests` (có test khóa và khung hàm).

### Nhánh cho PR (PO chốt 2026-12-15)

PR của T1 đến T8 đi vào nhánh tích hợp `test/g6-red-tests`, không vào `staging`, vì test khóa còn đỏ và `main` phải xanh. Khi T1 đến T6 xong và `cargo test --workspace` xanh, mở **một** PR từ `test/g6-red-tests` vào `staging` (tiêu đề và thân tiếng Việt). Mỗi việc làm xong thì không sửa test, chỉ làm cho test của nó xanh.

## Việc của PO (người làm, AI không làm thay)
- a. Sinh cặp khóa minisign theo hướng dẫn trong `spikes.md`; cất bản sao lưu khóa riêng ngoài GitHub (Q4).
- b. Tạo hai GitHub Environment: `release-sign` (không người duyệt) với secret `UPDATE_SIGNING_KEY` là khóa riêng; `release` chỉ thêm người duyệt, không để secret. Không gửi khóa qua chat hay file trong repo.
- c. Bấm Approve ở job `publish` cho `v0.1.0` và `v0.1.1`.

## Thứ tự và chia việc
- Làm ngay song song: T0, T1, T6 (không phụ thuộc nhau).
- Rồi: T2, sau đó T3 và T4 song song (T3 cần T0).
- Rồi: T5, T7, rồi T8, cuối cùng T9.
- Hai việc không đụng cùng file thì làm hai máy: T2 và T6 an toàn; T3 và T4 chạm `ahw-core/src/update.rs` và `ahw-app/src/update.rs` khác nhau nên cũng an toàn.

## Bước 6: soát lệch spec, plan, tasks (2026-12-15)

| Tiêu chí | Việc phủ | Ghi chú |
|---|---|---|
| A1 | T1 | |
| A2, A3 | T2, T4 | |
| A4 | T3 | |
| A5 | T5 | cần giả `Shutdown::any_busy`; xem lệch 2 |
| A6 | T4 | test đếm số yêu cầu tới máy chủ giả |
| A7, A10 | T6 | |
| A8 | T5, T9 | cần hai bản phát hành thật; xem lệch 3 |
| A9 | T1, T8 | |

Phát hiện khi soát:

1. **Không lệch giữa spec, plan, tasks** về dữ liệu, luồng và quyết định Q1 đến Q9; checklist bước 4 đã sửa các chỗ lệch trước đó.
2. **Cần xác nhận khi làm T5:** hộp hỏi "Dừng và thoát" của khay (`main.rs` quanh dòng 247 đến 272) có tách ra gọi lại được không. Nếu không, T5 tách nó thành hàm dùng chung trước, giữ hành vi cũ và test khóa G5 (`khay-he-thong.md`, TR-01 đến TR-03) xanh.
3. **A8 không tự động hóa được:** cần hai bản phát hành thật và bước Approve của PO, nên chỉ kiểm bằng tay ở T9. Ghi rõ trong `converge.md`.
4. **Việc của PO (a, b) chặn T7 và T9:** nếu chưa làm, T7 viết được nhưng không chạy thử được.
5. **Chưa có test nào cho `release.yml`** (T7); kiểm bằng lần chạy thật ở T9. Rủi ro đã ghi ở `plan.md` mục 6.

Không phát hiện mâu thuẫn chặn bước 7.
