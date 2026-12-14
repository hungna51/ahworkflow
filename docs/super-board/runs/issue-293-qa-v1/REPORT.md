# QA v1, issue 293 (G5b P6), head 2479a7a

Commands (worktree issue-293-qa, `AHW_SECRETS=memory`):
- `cargo fmt --all --check` ok
- `cargo clippy --workspace --all-targets -- -D warnings` ok
- `cargo test --workspace` ok: 120 result lines, 0 failed; PL-18 x2, PL-19 x2, PL-20 x2, PL-21 x3 green
- Locked tests of G1 to G5a: `git diff 8de58da..HEAD -- crates/*/tests examples` empty

Real app (`ahw-app.exe` debug build, WebView2 driven through UI Automation, own temp home, fake secret):
- Plugin page: list, switch toggle (writes `plugins.json`), install card with the commands, Cancel installs nothing, Confirm installs, nav gains "Plugin: Beta"
- Remove card: names blocks in use, says settings and keys are deleted; Cancel changes nothing; Confirm removes folder and the disabled flag
- "Plugin: Alpha" page: six controls; secret box empty, shows "Đã lưu (không hiện lại)", "Xóa khóa" button; the secret string is in no file under the data folder
- Dark 1000 x 680 and light, window 359 wide: no horizontal overflow

Findings (not fixed here):
1. Esc on the install or remove card cancels the card and also leaves Settings for Workflow (global Esc handler; same pattern at `storage_page.rs:247`). Low.
2. At 359 px the command lines in the install card break mid-word (`--kh/oi`). Nit.
