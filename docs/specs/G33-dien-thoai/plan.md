# G33: Kế hoạch

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Điện thoại và máy tính bảng Android xem và điều khiển AHWorkflow đang chạy trên máy PO.

**Architecture:** `ahw-app` chạy thêm một máy chủ HTTP nhỏ chỉ nghe ở địa chỉ Tailscale. Nó dùng lại `Intake`, `OrderAi::view`, `OrderAi::act`, `don::rows`; không viết lại logic. Trang web nằm trong exe. APK là một `WebView` viết bằng Java, lo khóa máy, vân tay, thông báo.

**Tech Stack:** Rust, `tiny_http`, `ring` (đã có trong cây thư viện), `qrcode`; HTML, CSS, JS thuần; Java + Android SDK 34, build bằng `aapt2`, `javac`, `d8`, `apksigner`, không dùng Gradle.

**Spec:** `g33-spec/spec.md` (PO duyệt 01/01/2027)

## Global Constraints

- Mã, chú thích, commit viết tiếng Anh. Chữ trên màn hình, PR viết tiếng Việt.
- `unsafe_code = "forbid"`. `cargo` chạy trên AI-OFT, không chạy trên máy PO.
- Mặc định tắt. Tắt thì không mở cổng nào.
- Chỉ nghe ở địa chỉ trong `100.64.0.0/10`; từ chối máy gọi ngoài dải đó.
- Mã ghép dùng một lần, hết hạn sau 5 phút.
- Việc phải có vân tay: gửi lên Teams, Làm đơn, Chạy lượt bị lỡ, bật tắt Tự nhận và gửi đơn, cho phép thẻ xin phép, xác nhận dữ liệu. Máy chủ kiểm chữ ký.
- Màn hình khóa chỉ có mã đơn và loại việc.
- Gửi thử Teams chỉ ở đơn 132307.
- Không đưa khóa, mã ghép, nội dung tin vào nhật ký.

## Review Focus

1. Bấm Gửi hai lần hoặc mạng rớt giữa chừng: đúng một tin. (T3)
2. Chữ từ Teams có thẻ HTML: hiện thành chữ, không chạy. (T5)
3. Tailscale bật sau AHWorkflow, hoặc đổi địa chỉ: cổng tự mở lại, không cần khởi động lại app. (T3)
4. Đơn đã bị máy tính xử lý trước: báo không còn chờ. (T2)
5. Nhật ký dài hàng nghìn dòng: trang vẫn mở nhanh, chỉ gửi phần mới. (T2)

## Cách nói chuyện

- `Authorization: Bearer <id>.<khóa>`; máy chủ chỉ lưu SHA-256 của khóa.
- Việc cần vân tay: lấy `GET /api/so` (số dùng một lần, 60 giây), ký `số + "\n" + thân` bằng khóa ECDSA P-256 trong Android Keystore (mỗi lần dùng phải qua vân tay), gửi kèm `X-AHW-So` và `X-AHW-Ky`.
- QR chứa `http://<địa chỉ>:47110/ghep#<mã>`. Trang đó có nút tải APK và nút mở app bằng `ahw://ghep`. Không cần thư viện quét mã trong APK: dùng camera có sẵn của máy.

## Đợt 1

### T1. Máy đã ghép và chữ ký
**Files:** Create `crates/ahw-core/src/phone.rs`; Modify `crates/ahw-core/src/lib.rs`, `crates/ahw-core/Cargo.toml`
**Produces:** `Phones::open(dir) -> Phones`; `begin(now_ms) -> String`; `pair(code, name, public_key, now_ms) -> Result<Paired, PairError>`; `check(bearer, now_ms) -> Option<Phone>`; `nonce(phone_id, now_ms) -> String`; `signed(phone_id, nonce, body, signature, now_ms) -> bool`; `remove(id)`; `list()`

- [ ] Test: mã dùng lần hai bị từ chối; sau 5 phút bị từ chối; khóa sai bị từ chối; gỡ xong `check` trả `None`; số dùng lần hai, quá 60 giây, của máy khác, thân bị đổi: `signed` trả `false`; tệp lưu không chứa khóa; tệp hỏng thì báo lỗi, không coi như trống.
- [ ] Chạy đỏ, viết mã, chạy xanh, commit.

### T2. Dữ liệu và việc làm
**Files:** Create `crates/ahw-app/src/phone/api.rs`; Modify `quy_trinh/don.rs` (cho `rows`, `marks`, `told` dùng được từ `phone`)
**Consumes:** `Intake`, `Model`, `OrderAi`
**Produces:** `Api::look() -> Value`; `Api::session(id, after) -> Result<Value, String>`; `Api::act(Act, by_phone) -> Result<Value, String>`; `Act::needs_finger() -> bool`

- [ ] Test: nhóm và bước khớp `don::told`; thẻ đã hết trả "Thẻ này không còn chờ."; `after` chỉ trả dòng mới; mọi `Act` trong danh sách vân tay trả `true`.
- [ ] Chạy đỏ, viết mã, chạy xanh, commit.

### T3. Máy chủ
**Files:** Create `crates/ahw-app/src/phone/{mod,http}.rs`; Modify `main.rs`, `Cargo.toml`
**Produces:** `phone::start(Intake, Arc<SettingsStore>) -> Handle`; `tailnet() -> Option<Ipv4Addr>`

- [ ] Test qua cổng thật ở 127.0.0.1: không khóa 401; thiếu chữ ký 403; cùng chữ ký gửi lại 403; máy ngoài dải bị từ chối; thân quá 256 KB 413; tắt công tắc thì cổng đóng; đường dẫn lạ 404.
- [ ] Chạy đỏ, viết mã, chạy xanh, commit.

### T4. Trang Cài đặt "Điện thoại"
**Files:** Create `crates/ahw-app/src/phone/page.rs`; Modify `settings.rs`, `strings.rs`, `ahw-core/src/settings.rs`, `assistant/app/viec.rs`

- [ ] Công tắc, tình trạng Tailscale, mã QR, danh sách máy, nút Gỡ. Test vẽ bằng `dioxus-ssr` như các trang khác.

### T5. Trang web
**Files:** Create `crates/ahw-app/assets/phone/{index.html,app.js,app.css}` từ `mau-dien-thoai.html`

- [ ] Việc AI, Phiên, hai bản màn hình. CSP `default-src 'self'; img-src 'self' data:`. Thử bằng Playwright với máy chủ thật và dữ liệu giả: chữ có thẻ HTML, xoay khi đang gõ, mất kết nối.

### T6. APK
**Files:** Create `android/` (`AndroidManifest.xml`, `src/.../*.java`, `build.ps1`)

- [ ] Chỉ nhận địa chỉ trong `100.64.0.0/10`. Khóa trong Keystore, `setUserAuthenticationRequired(true)`. `FLAG_SECURE` tắt, không lưu cache. Kiểm chữ ký từ Java được `ring` nhận.

### T7. Kiểm với spec, PR, gộp, cài
- [ ] Nghiệm thu điều 1 tới 11, 17. `fmt`, `clippy`, `cargo test --workspace` (đổi `Cargo.toml`). Cài theo mục Build AHW.

## Đợt 2

### T8. Thông báo
- [ ] `GET /api/cho-tin?sau=<n>` giữ tới 50 giây. Dịch vụ chạy nền trong APK, bấm vào mở đúng việc. Chữ chỉ có mã đơn và loại việc.

### T9. Dữ liệu cần xác nhận
- [ ] Gọi công cụ `bang-chung` của plugin kho qua cùng đường với `plugin_kho_cho.rs` và `signed(...)`. Nghiệm thu điều 12 tới 16 trên bản sao kho.

## Đợt 3

### T10. Trợ lý
- [ ] `Assistant::lines`, `post`, `stop`, `decide_in`. Chat đang mở trên máy tính.

### T11. Máy
- [ ] Tình trạng, công tắc Tự nhận và gửi đơn (chữ ký), chọn thông báo, việc đã làm, gỡ máy này.

### T12. Converge, bài viết `converge.md`, cài bản cuối
