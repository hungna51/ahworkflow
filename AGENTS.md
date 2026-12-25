# Quy trình làm việc: Spec-Driven Development

AI làm cả 9 bước. Người chỉ duyệt 5 bước (1, 2, 3, 4, 7): dừng và chờ duyệt ở các bước này, các bước còn lại tự làm.

| # | Bước | Ai duyệt | Nội dung |
|---|------|----------|----------|
| 1 | Specify | PO | Viết spec: tính năng phải làm gì |
| 2 | Clarify | PO | Hỏi lại chỗ còn mơ hồ |
| 3 | Plan | Tech lead | Cách làm, công nghệ |
| 4 | Checklist | QA | Soát spec đủ và rõ chưa; thiếu thì quay lại bước 2 |
| 5 | Tasks | AI tự làm | Chia thành việc nhỏ |
| 6 | Analyze | AI tự làm | Soát spec, kế hoạch, việc có lệch nhau không |
| 7 | Test | QA | Viết bộ test rồi khóa lại |
| 8 | Implement | AI tự làm | Viết code tới khi test xanh |
| 9 | Converge | AI tự làm | So code với spec, thiếu thì làm tiếp |

Áp dụng cho tính năng mới hoặc thay đổi hành vi. Sửa lỗi nhỏ, chỉnh chữ hoặc style thì không cần đủ 9 bước.

## Trong dự án này

- Đọc trước: `docs/decisions.md` (quyết định đã chốt), `docs/spec/AHWorkflow_Spec.md` (spec gốc sản phẩm). `docs/DESIGN.md` chỉ mô tả giao diện, không thay spec tính năng.
- Spec của tính năng mới phải có mục "Trợ lý làm việc này bằng gì": nêu công cụ của trợ lý cho từng việc người dùng làm được, hoặc lý do chỉ người dùng làm (G22). Ghi việc đó vào `crates/ahw-core/src/assistant/app/viec.rs`.
- Mỗi giai đoạn (G0 đến G5) có thư mục `docs/specs/<giai-đoạn>/`, mỗi bước ghi vào một file:

  | Bước | File |
  |------|------|
  | 1, 2 | `spec.md` (câu hỏi mở ghi cuối file, chốt xong thì xóa khỏi danh sách) |
  | 3 | `plan.md` |
  | 4 | `checklist.md` |
  | 5, 6 | `tasks.md` (mỗi việc thành một GitHub issue, một nhánh, một PR) |
  | 9 | `converge.md` (bảng: mục spec, chỗ code/test chứng minh, còn thiếu gì) |

- Bộ test khóa lại ở bước 7: test Rust trong `crates/<crate>/tests/` (test tích hợp) và các workflow mẫu trong `examples/`. Sau khi người dùng duyệt, không sửa test để cho code qua. Test sai thì quay lại bước 7 và xin duyệt lại.
- Test tích hợp gộp vào **một chương trình** cho mỗi crate, không để mỗi tệp thành một chương trình riêng. Ở `ahw-core`: thêm tệp `tests/<tên>.rs` rồi khai báo `mod <tên>;` trong `tests/all.rs`; phần dùng chung gọi bằng `use crate::<tên>`. Chạy riêng một tệp: `cargo test -p ahw-core --test all <tên>::`.
- Bước 8 của tính năng mới xanh nghĩa là cả ba lệnh sau đều qua, giống CI; sửa lỗi hoặc chỉnh giao diện thì theo mục "Chọn test theo phần sửa":

  ```powershell
  cargo fmt --all --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  ```

- Bước 9, từ G2 trở đi (có giao diện): chạy thử ứng dụng, click đủ các điều khiển của tính năng, ở cả 2 theme (dark/light) và cửa sổ hẹp nhất cho phép.
- Code, comment, commit viết tiếng Anh. Spec, tài liệu, chuỗi giao diện viết tiếng Việt.
- Tiêu đề và thân PR viết tiếng Việt, kể cả PR do super-board tạo; người duyệt đọc tiếng Việt. Giữ nguyên định dạng của super-board (`<emoji> [type] scope: subject`, các khối `<!-- sb:... -->`, `Closes #N`); tên hàm, đường dẫn, lệnh giữ nguyên. Commit trong nhánh vẫn tiếng Anh.
- `main` luôn xanh. Không commit thẳng lên `main`; mọi thay đổi đi qua PR.
- Sơ đồ thư mục: sau khi merge PR làm đổi cấu trúc thư mục, hoặc khi qua một bước hay một giai đoạn, cập nhật `docs/folder-map.json` (mô tả đường dẫn mới, `current_phase`), chạy `node tools/folder-map/build.mjs` trên `main` rồi republish `target/folder-map/index.html` vào artifact có slug ghi trong file đó.

## Chọn test theo phần sửa

Trước khi chạy test, xem phần sửa đụng tới đâu, ghi ra test cần chạy rồi chỉ chạy những test đó. Test không thể bị ảnh hưởng thì bỏ qua.

| Phần sửa | Test cần chạy |
|---|---|
| Tài liệu, ghi chú | Không |
| Màu, chữ, khoảng cách, icon trong `ahw-app` | Test của đúng tệp vừa sửa (`cargo test -p ahw-app <tệp>::`), rồi mở app xem |
| Logic trong `ahw-app` | `cargo test -p ahw-app` |
| Một phần của `ahw-core` | Test của phần đó (`cargo test -p ahw-core --lib <phần>::`, `cargo test -p ahw-core --test all <tệp>::`); hàm đó có `ahw-app` gọi thì thêm `cargo test -p ahw-app` |
| Kiểu dữ liệu hoặc hàm dùng chung nhiều nơi, `Cargo.toml`, nâng thư viện, `tests/support/` | `cargo test --workspace` |

- Không chắc phần sửa ảnh hưởng tới đâu thì chọn dòng rộng hơn.
- Sửa mã Rust thì luôn chạy `cargo fmt --all --check` và `cargo clippy` cho gói vừa sửa.
- PR ghi rõ đã chạy test nào và vì sao bỏ phần còn lại. CI trên `main` vẫn chạy đủ `cargo test --workspace`.

## Chỉnh app theo ngày (PO sửa nhiều, gửi một lần)

- PO có thể gom nhiều chỗ chỉnh trong một ngày rồi gửi một lần cuối ngày, không phải đẩy từng chút. Làm trên một nhánh riêng `chinh-<ngày>` dựng từ `origin/staging` (worktree riêng, ví dụ `D:\dev\ahworkflow-chinh`), không sửa thẳng `staging`.
- Giữa ngày: chạy app để xem (`cargo run -p ahw-app` hoặc `cargo build --release -p ahw-app`), không chạy `cargo test`. Mỗi chỗ chỉnh xong lưu thành một commit trên máy, chưa đẩy.
- Cuối ngày: chạy `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` và `cargo test -p ahw-app` một lần, rồi đẩy nhánh và mở một PR vào `staging` (tiêu đề và thân PR tiếng Việt). PR trên 1500 dòng thì không tự gộp, chờ PO duyệt.
- CI vẫn chạy `cargo test --workspace`; không tắt, không bỏ qua, không sửa test cho code qua. Test chập chờn (`qa_lowering_concurrency_applies_to_new_takes`, `qa_concurrent_failures_keep_the_queue_order`, `t13_02`) thì chạy lại job lỗi.
- Bản app để PO thử: `D:\dev\ahworkflow\target\release\ahw-app.exe`; dữ liệu thử `D:\dev\ahw-test` (đặt `$env:USERPROFILE='D:\dev\ahw-test'` trước khi chạy). Không bao giờ ghi khóa API thật vào file hay lệnh.
- Gộp PR `staging` sang `main` bằng "Create a merge commit", không squash: squash làm hai nhánh tách lịch sử và PR lại báo xung đột.

<!-- super-board:begin v3.1.2 (managed; edits inside are overwritten on upgrade) -->
## Super Board

Board: Backlog · Ready · Building · QA · Review · Blocked · Done. Labels route: `qa` skips Building · `bug`, `feature`, none → built first.

| When | Use | NEVER |
|---|---|---|
| Set up / repair the board | `/super-board onboard` | DON'T hand-edit config mid-run |
| Check tickets before a run | `/super-board lint` | NEVER run with AC-less tickets |
| Drain the board | `/super-board run` | NEVER build, test or merge from the orchestrator |
| Board state / halt | `/super-board status` · `/super-board stop` | |
| Build one ticket | `/super-build` | NEVER build outside the card's worktree |
| QA a branch, or a live URL alone | `/super-qa` · `/super-qa <url>` | NEVER mark QA pass without evidence |
| Review a PR, merge | `/super-review` | NEVER `gh pr merge` direct — merge gate only |
| File bugs from Sentry, PostHog, PRs | `/super-collect` | DON'T file without a verifier pass |
| UI polish | `/ui-refine-loop` (human runs it) | board NEVER runs it |
| Diagram / explainer page | `/visual` | |
| Commit, pull, push this branch | `/git-sync` | NEVER force push or rebase shared history |

| Rule | Value |
|---|---|
| Config | `.claude/super-board/configs/<slug>.json` |
| Isolation | 1 card · 1 worktree · 1 branch |
| Merge | auto for normal changes · money, auth, destructive schema (DROP/TRUNCATE/RENAME) → human · PR > 1500 changed lines → human |
| Migrations | additive → robot migrates allowed DBs only · live DB ALWAYS → 🙋 needs you |
| Blocked card | block-template comment · last line `blocked-by:` · 🙋 = needs you |
| Secrets | NEVER read `.env`; key names via `.claude/bin/super-board-env-check.sh` |

## Writing (super-board)

| Thing | Format → `.claude/skills/super-board/references/writing-standard.md` |
|---|---|
| Commit, PR title | `<emoji> [type] scope: subject` + short bullets · ✨ feat 🐛 fix 🔧 chore ♻️ refactor 🧪 test 📝 docs |
| PR body | blocks: status · Problem · Solution · AC + proof · history · Before\|After · Risk — `super-board-pr-body.sh` |
| Ticket | Problem · Context · Fix · AC · Risk · Blocked by → `docs/agents/issue-tracker.md` |
| Comment | `[role] [label] status` · Did · ✅ Done · ❌ Not done · Next · ≤ 8 lines |
| PR author notes | file + critical inline review comments: Purpose · What changed · Why it matters → `pr-author-notes.md` |

- NEVER chain steps with arrows. One step per line, lettered under Where.
- NEVER link screenshots. Embed a raw URL pinned to a sha.
- DON'T repeat file lists in status comments. DON'T write "Not verified" or "Next" in a PR body.
<!-- super-board:end -->
