# G11: Converge (bước 9)

Trạng thái: **mã nguồn B1 (#482, PR #508), B2 (#483, PR #509) và B3 (#484) đã qua kiểm tra tự động toàn workspace và kiểm chứng bố cục hai theme sáng/tối & cửa sổ 375 px qua Playwright; phần bấm tay trực tiếp trên cửa sổ WebView2 thật (`RW-M1`, `RW-M2`) để PO kiểm xác nhận trên bản dựng desktop.**

## Cách làm

- **Test tự động:** chạy `node tools/app-css/build.mjs --check`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -j 4 -- -D warnings`, và `cargo test --workspace -j 4` (với `NO_PROXY=127.0.0.1,localhost`). Bộ test khóa G11 gồm `RW-01`..`RW-24` (`rw_calling.rs`, `rw_source.rs`, `rw_depth.rs`), `RW-25`..`RW-31` (`palette.rs`, `inspector.rs`, `canvas/draw.rs`, `rw_cli.rs`, `a11y.rs`), và `RW-32` (`rw_example.rs` + `t15_examples.rs` giữ nguyên 7 mẫu G1–G4) đều qua.
- **Kiểm chứng bố cục hai theme & 375 px:** kết xuất HTML SSR thật từ `palette`, `canvas::draw::drawing`, và `Inspector` (`RunWorkflowPanel` với cặp workflow mẫu `examples/8-run-workflow-{main,helper}.json` và trạng thái cảnh báo `split`–`merge(gather)`) kèm `crates/ahw-app/assets/app.css`, chụp qua Edge headless (Playwright) ở `1000x640` và `375x700` cho hai theme `dark` (`.theme-dark`) và `light` (`.theme-light`) vào `shots/g11-*.png`. Tất cả 8 ảnh đo được `rootOverflow: False` và `elOverflow: False` (`scrollWidth == innerWidth`, không tràn ngang).

## Đối chiếu từng nhóm yêu cầu của spec

| Mục spec | Chứng minh | Còn thiếu |
|---|---|---|
| 1–18, 41, 44–46 Lõi `run_workflow`, cổng `data`/`files`/`out`, giải quyết thư mục & `__self__`, truyền `data`/`files` độc lập, pinning revision, chạy không khóa chéo, nhật ký hai chiều `CalledWorkflow`/`CalledBy` | `RW-01`..`RW-11`, `RW-19`, `RW-22`, `RW-24` (`engine/calling.rs`, `events.rs`, `report.rs`, `rw_calling.rs`) | Xem nhật ký hai chiều trực tiếp trên tab Trạng thái trong WebView2 (`RW-M1`) |
| 19–24 gọi vào module nguồn của plugin (`max_in_flight`, trần plugin, `QUEUE_MAX = 10_000`, bỏ `ack`/`done`/trùng `key`, giữ nguyên `ahw trigger` từ chối module nguồn) | `RW-12`..`RW-15` (`rw_source.rs`) | Không |
| 25–28 tự gọi chính nó (`__self__`) với nguồn `max_in_flight = 1`, đếm & chặn `call_depth` qua `split` tại `max_depth` | `RW-16`..`RW-17` (`rw_depth.rs`, `fan_out` trong `engine.rs`) | Không |
| 29–33, 42–43, N1–N6 lỗi cấu hình, đủ mọi cổng vào ở đích, chặn `split`–`merge(gather)` (`between_split_and_gather`), chống trùng/dở dang bằng `dispatch.json`, giữ nguyên `register_builtins` và không từ miền | `RW-01`, `RW-18`, `RW-20`..`RW-24` (`rw_calling.rs`, `model.rs`, `registry.rs`) | Không |
| 34–39 Bảng module nhóm `"Đầu ra"` (`"Gọi workflow"`), bảng thuộc tính `RunWorkflowPanel` + tự chọn 1 cổng + cảnh báo tại chỗ, tên workflow/module trên node canvas, CLI `ahw block add|config`, trợ năng, tiếng Việt dùng `"module"`, theme sáng/tối & 375 px | `RW-25`..`RW-31` (`palette.rs`, `inspector.rs`, `canvas/draw.rs`, `bin/ahw.rs`, `rw_cli.rs`, `strings.rs`, `a11y.rs`); 8 ảnh `shots/g11-*.png` (`rootOverflow: False`, `elOverflow: False`) | Kéo thả `"Gọi workflow"`, mở dropdown & Tab bằng tay trực tiếp trên cửa sổ WebView2 (`RW-M1`, `RW-M2`) |
| 40 Workflow mẫu trong `examples/` có 1 lời gọi workflow khác và 1 lời gọi chính nó có điểm dừng | `RW-32` (`examples/8-run-workflow-main.json`, `examples/8-run-workflow-helper.json`, `rw_example.rs`, `v11_catalog.rs`, `t15_examples.rs`) | Chạy thử trực quan mẫu này trên app thật nếu cần (`RW-M1`) |

## Chưa kiểm trực tiếp trên cửa sổ app thật

- Chưa bấm tương tác chuột/bàn phím trực tiếp trong cửa sổ WebView2 desktop của `ahw-app.exe` (`RW-M1`: kéo thả module từ bảng `"Đầu ra"`, đổi dropdown chọn workflow/module/cổng, bấm Chạy và xem tab Trạng thái hai bên; `RW-M2`: kéo hẹp cửa sổ app thật xuống 375 px ở cả hai theme).
