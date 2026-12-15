# G6: Plan (bước 3)

Trạng thái: **bước 3 duyệt (tech lead, 2026-12-15)**. Đã sửa theo checklist bước 4 (mục 2, 4, 6). Chưa có tasks hay code. Nguồn: `spec.md` (đã chốt Q1 đến Q9, 2026-12-15).

## Nguyên tắc

- **Logic ở `ahw-core`, giao diện mỏng ở `ahw-app`** (như G2, G4, G5). Phần so phiên bản, đọc `latest.json`, tải, kiểm băm và chữ ký, chọn lệnh cài đều là hàm thuần hoặc hàm có thể giả mạng, test được không cần cửa sổ.
- **Không thêm công cụ cập nhật cỡ lớn.** `ahw-core` đã có `ureq`, `serde_json`, `zip`. Chỉ thêm ba crate nhỏ: `semver`, `sha2`, `minisign-verify`. Lý do không dùng `cargo-packager-updater`: nó tự gọi `process::exit(0)` sau khi chạy trình cài, bỏ qua đường thoát gọn của app (`Shutdown`), và chưa xác nhận được nó đọc `.exe` hay `.zip` (xem Spike S1).
- **Không phá gì đã có:** test khóa G1 đến G5 giữ xanh, không sửa. Đường thoát dùng lại `Shutdown::begin` và hộp hỏi "Dừng và thoát" của khay (`khay-he-thong.md`).
- **Không nút giả:** nút "Cập nhật" chỉ hiện khi có bản mới thật.
- **Khóa bí mật** không vào repo, log hay thông báo lỗi.

## 1. Cấu trúc mã

| Chỗ | Việc |
|---|---|
| `ahw-core/src/update.rs` (mới) | `Manifest` (đọc `latest.json`), `is_newer(current, latest)` (SemVer), `check(current, url)`, `download(&Manifest, dir)`, `verify(file, &Manifest, pubkey)` (SHA-256 rồi minisign), `install_command(file, exe)` (dựng lệnh cài) |
| `ahw-core/src/settings.rs` | thêm `auto_check_updates: bool` (mặc định `true`) và `last_notified_version: Option<String>` |
| `ahw-core/build.rs` hoặc hằng số | `UPDATE_PUBKEY` (khóa công khai minisign) và `MANIFEST_URL` là hằng số trong code, không đọc từ file |
| `ahw-app/src/update.rs` (mới) | tác vụ nền kiểm khi mở app; trạng thái: rảnh, đang kiểm, có bản mới, đang tải, lỗi; gọi `Shutdown` khi cài |
| `ahw-app/src/settings.rs` | mục "Cập nhật": số phiên bản, công tắc "Tự kiểm tra bản mới", nút "Kiểm tra ngay", nút "Cập nhật" khi có bản mới |
| `ahw-app/src/bell.rs`, `strings.rs` | thông báo "Có bản X", "Đã cập nhật lên X"; chuỗi mới ở `strings.rs` |
| `ahw-app/src/main.rs` | gọi kiểm lúc mở app (không lúc "mở lần hai", `instance.rs`); nối nút "Cập nhật" với đường thoát của khay |
| `ahw-app/Dioxus.toml` (mới) | cấu hình `dx bundle`: tên, identifier, publisher, icon, NSIS `install_mode = CurrentUser`, WebView2 bootstrapper |
| `tools/release/` (mới, Node) | `check-tag.mjs` (tag khớp `[workspace.package].version`), `make-latest-json.mjs` (băm, ghi chú, chữ ký → `latest.json`; ghi chú = tiêu đề PR đã gộp vào `main` từ tag trước, lấy bằng `gh pr list --state merged --base main --search "merged:>=<ngày tag trước>"`; không có tag trước thì "Bản đầu tiên"), `check-tag.mjs` cũng kiểm tag thuộc `main` (`git merge-base --is-ancestor`) |
| `.github/workflows/release.yml` (mới) | quy trình phát hành (mục 4) |

## 2. Dữ liệu

`latest.json`, tự định nghĩa (đơn giản hơn lược đồ của packager, chỉ một nền tảng):

```json
{
  "version": "0.1.0",
  "pub_date": "2026-12-20T09:00:00Z",
  "notes": "- Thêm cập nhật tự động\n- ...",
  "url": "https://github.com/hungna51/ahworkflow/releases/download/v0.1.0/AHWorkflow_0.1.0_x64-setup.exe",
  "sha256": "…64 ký tự hex…",
  "signature": "nội dung file .minisig"
}
```

- App đọc `https://github.com/hungna51/ahworkflow/releases/latest/download/latest.json`. Repo công khai và bản nháp không tính là "latest", nên người dùng chỉ thấy bản đã được PO duyệt.
- `settings.json` thêm ba trường, đều có mặc định, đọc được file cũ:

```json
{ "auto_check_updates": true, "last_notified_version": null, "last_run_version": null }
```

- `last_run_version`: phiên bản của lần chạy trước, để báo "Đã cập nhật lên X" một lần (mục 3 bước 6).

- `last_notified_version`: ghi sau khi báo một bản, để không báo lại (Q9). "Kiểm tra ngay" bằng tay vẫn báo lại bản đó.

## 3. Luồng trong app

1. Mở app: nếu `auto_check_updates` thì chạy nền `check`. `ureq` có thời gian chờ 10 giây. Lỗi bất kỳ: ghi `eprintln!`, không báo.
2. `is_newer` đúng và khác `last_notified_version`: đẩy thông báo vào chuông, ghi `last_notified_version`.
3. Người dùng bấm "Cập nhật" (nút đổi thành "Đang tải…", không bấm lại được): tải vào `%TEMP%\ahw-update\`, `verify`. Sai băm hoặc chữ ký: xóa file, báo "Bản tải về không hợp lệ". Tải dở: xóa file dở, báo "Không tải được bản X: <lý do>", không tự thử lại. Bấm "Hủy" ở hộp cài: giữ file đến lần kiểm sau.
4. Hỏi "Cài và khởi động lại?". Có workflow đang chạy: hộp hỏi của khay ("Dừng và thoát") đứng trước.
5. Đồng ý: `Shutdown::begin`, rồi chạy `install_command`, rồi thoát. Lệnh cài là một tiến trình tách rời: chạy `setup.exe /S`, chờ xong, mở lại `ahw-app.exe` (xem S2).
6. Lần mở sau, nếu số phiên bản khác lần trước (ghi `last_run_version` cùng chỗ `last_notified_version`), báo "Đã cập nhật lên X" một lần.

Dữ liệu người dùng nằm ngoài thư mục cài (`%USERPROFILE%\AHWorkflow\`), trình cài không đụng tới.

## 4. Quy trình phát hành (`release.yml`)

Chạy khi đẩy tag `v*` trên `main`. Hai job:

1. **`build`** (windows-latest, `environment: release-sign`, không người duyệt, giữ khóa ký): `check-tag.mjs`; cài `dioxus-cli` đúng bản `0.7.10`; `dx bundle --release --platform windows --package-types nsis -p ahw-app` ra `setup.exe`; ký minisign bằng secret `UPDATE_SIGNING_KEY`; `make-latest-json.mjs`; `gh release create --draft` đính `setup.exe`, `.minisig`, `latest.json`.
2. **`publish`** (`environment: release`, có người duyệt bắt buộc): `gh release edit --draft=false --latest`. Đây là chỗ PO bấm Approve (Q6).

Hai Environment: `release-sign` giữ secret `UPDATE_SIGNING_KEY` (+ mật khẩu khóa nếu có) và không có người duyệt; `release` chỉ có người duyệt bắt buộc, không giữ secret. Tách ra vì nếu khóa ở Environment có người duyệt thì job ký phải chờ duyệt trước khi PO được thử bản nháp, trái với Q6 (duyệt sau khi thử). Khóa không nằm trong secrets chung. PO giữ bản sao lưu khóa ngoài GitHub (Q4).

Các PR thường không đụng tới quy trình này; CI hiện có (`ci.yml`) giữ nguyên.

## 5. Spike (làm trước, ngắn, kết quả ghi vào `tasks.md`)

Những điều tôi chưa xác nhận được từ tài liệu và cần thử thật trước khi viết code chính:

- **S1.** `dx bundle ... --package-types nsis` có cho ra đúng một `setup.exe` dùng được không (bản `dioxus-cli` 0.7.10, lệnh và cờ chính xác), và trình cài có tự cài WebView2 khi thiếu không. Chạy trên Windows 11 sạch.
- **S2.** Cách mở lại app sau khi cài im lặng. Trình cài NSIS của `dx` có thể không tự mở app. Cách dự kiến: một tiến trình PowerShell tách rời (`Start-Process -Wait setup.exe /S` rồi `Start-Process ahw-app.exe`). Thử xem cờ `/S` có đúng và cài theo người dùng có không hỏi quyền quản trị.
- **S3.** Cách sinh cặp khóa và ký bằng minisign từ Node/CI (`rsign2` hay `minisign`), và `minisign-verify` đọc đúng chữ ký đó. Kiểm một chữ ký thật, không chỉ vector mẫu.
- **S4.** Ứng dụng đang chạy khóa file `ahw-app.exe` không: NSIS có đòi app đóng hẳn trước khi ghi đè không, và có cần chờ WebView2 con thoát (khay đã có đường thoát gọn dưới 2 giây).

Nếu S1 hoặc S2 không đạt: phương án dự phòng là tự đóng gói `.zip` của `ahw-app.exe` và thay file từ một tiến trình phụ (không có trình cài); cần hỏi lại PO vì đổi Q2.

## 6. Rủi ro và cách giảm

| Rủi ro | Cách giảm |
|---|---|
| Bản lỗi tới mọi máy | duyệt thủ công (Q6); bản nháp để PO thử trước; chữ ký + băm chặn bản bị thay |
| Mất khóa riêng | bản sao lưu của PO; quy trình thay khóa ghi trong `docs/` khi làm tasks |
| Cài hỏng giữa chừng | không cam kết bản cũ còn nguyên (spec đã bỏ); dữ liệu người dùng ở thư mục khác; người dùng chạy lại `setup.exe` tải tay; S4 thử xem có nâng lên cam kết được không |
| Máy không có mạng, GitHub lỗi | im lặng khi tự kiểm; chỉ "Kiểm tra ngay" hiện lý do |
| Phiên bản so theo chữ (`0.9.0` > `0.10.0`) | dùng `semver`; test A2 |
| Hạ bản do `latest.json` cũ bị phát lại | chỉ cài khi `is_newer` |

## 7. Thứ tự làm đề xuất (cho bước 5)

1. PR đổi `version` lên `0.1.0`, hiện số trong trang Cài đặt (A1, độc lập, nhỏ).
2. Spike S1 đến S4.
3. `ahw-core/src/update.rs` với test (A2, A3, A4).
4. Giao diện: mục Cài đặt, thông báo chuông, kiểm khi mở, đường cài và khởi động lại (A5, A6, A9).
5. `release.yml`, `Dioxus.toml`, `tools/release/` (A7).
6. Phát hành thử `0.1.0` rồi `0.1.1` để cập nhật thật (A8).

## 8. Câu hỏi cho tech lead

- **Q-plan-1.** Tự viết bộ cập nhật mỏng (mục 1) thay vì dùng `cargo-packager-updater`: đồng ý không? Đề xuất: đồng ý, vì giữ được `Shutdown` và ít phụ thuộc.
- **Q-plan-2.** Chữ ký bằng minisign (crate `minisign-verify`) thay vì tự dựng Ed25519 thô: đồng ý không? Đề xuất: đồng ý, đây là định dạng có sẵn công cụ ký.
- **Q-plan-3.** Cài `dioxus-cli` trong CI bằng `cargo install --locked dioxus-cli@0.7.10` (chậm vài phút, có cache) hay tải bản dựng sẵn nếu có? Đề xuất: `cargo install` có `Swatinem/rust-cache`, đổi sau nếu quá chậm.
