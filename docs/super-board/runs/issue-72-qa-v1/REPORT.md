# QA issue #72 (V19) v1, head 2e40a0d

Lệnh (giống CI), chạy trong worktree riêng:

    cargo fmt --all --check                                  -> qua
    cargo clippy --workspace --all-targets -- -D warnings    -> qua
    cargo test --workspace                                   -> ĐỎ

## Test V19 (crates/ahw-app/src/canvas/geometry.rs)

`cargo test -p ahw-app canvas::geometry`: 12 passed, gồm `v19_01` đến `v19_09`. AC V19-01 đến V19-09 đều có test và đều xanh.

## Lỗi: v15_02 đỏ (khóa ở V15)

    cargo test -p ahw-app --test v15_shell
    assets/app.css is stale: run node tools/app-css/build.mjs
    test v15_02_regenerating_css_gives_the_committed_file_with_every_used_class ... FAILED

Nguyên nhân: Tailwind quét `crates/ahw-app/src/**/*.rs`. File mới `canvas/geometry.rs` có chữ `fixed`, `block`, `grid`
(trong chú thích và tên), nên Tailwind sinh thêm `.fixed{position:fixed}.block{display:block}.grid{display:grid}`.
`node tools/app-css/build.mjs` trên head này đổi đúng một dòng của `assets/app.css`, và chỉ thêm ba lớp đó.

Hệ quả: `cargo test --workspace` đỏ, CI đỏ, vi phạm "main luôn xanh". Cần đổi code app (không sửa test V15):
đổi chữ trong `geometry.rs` để không sinh lớp thừa, hoặc chạy lại `node tools/app-css/build.mjs` và commit `app.css`.

## Khoảng trống test (Medium/Low, chưa viết)

- `View::fit` chưa có test: một khối thì zoom chạm 300% và khối nằm giữa khung; nội dung rộng hơn khung ở zoom 25% thì tràn (đã ghi trong chú thích).
- `tidy` chưa có test lũy đẳng (chạy hai lần ra cùng kết quả) và chưa thử nhiều khối trùng vị trí.
- `snap` làm tròn nửa ra xa số 0 (-15 thành -20); spec chỉ nói "số âm đúng", nên chốt hướng làm tròn khi V20/V22 cần.
