# QA #205 · v2 · sau rebase lên `staging`

Bản kiểm: nhánh `issue-205-canvas-375px-6-diem-lech` @ `a56dcd3` (rebase lên `staging` @ `40ab6f5`; `staging` hiện ở `eb1a031`, chỉ đổi công cụ super-board, không đụng `crates/`).

## Chạy máy

- `cargo fmt --all --check`: qua
- `cargo clippy --workspace --all-targets -- -D warnings`: qua
- `cargo test --workspace`: qua, 488 test, 0 lỗi (240 test của `ahw-app`, gồm 10 test `g2c7_*` cho 6 điểm lệch)
- `node tools/app-css/build.mjs`: `app.css` sinh lại không đổi
- Không test khóa nào của G2/G2c bị sửa: so với `staging` không có thay đổi nào trong `*/tests/*` hay `examples/`

## Ảnh app thật

Không chụp lại: `git diff c2690f5 a56dcd3 -- crates/ahw-app` rỗng, nên cây mã giống hệt cây v1 đã chạy app thật. Ảnh nằm ở `docs/super-board/runs/issue-205-qa-v1/` và `docs/specs/G2c-workflow-visual/shots/b7-*`.

## Thread

Không có thread `[qa]` nào trên PR #207 (chỉ có ghi chú tác giả).
