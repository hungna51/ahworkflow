# QA issue #227 v1

Head tested: `ed2e055` (branch `issue-227-g4-t17-css-strings-keyboard-shots`, merges clean with `staging` `c758eb5`).

| AC | Result | Proof |
|---|---|---|
| 1 strings, app.css, names, Tab order, themes, sizes | pass | `node tools/app-css/build.mjs` leaves `app.css` unchanged; no new string needed; `a26_01..03` green; shots `g4-t17-*` in both themes at 1000 x 640 and 375 x 700 |
| 2 A-26 green, G1-G3 green, fmt/clippy/test | pass | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`: 625 passed, 0 failed |
| 3 no network, no API key | pass | A-26 tests render SSR only (no reqwest/http in `a11y.rs`); key-pattern grep finds only the demo placeholder `sk-ahworkflow-demo-2026` in `docs/prototype/` (pre-existing) |
| 4 real-app shots | pass, with note | 1000 x 640 shots are the real app. The window minimum is 1000 x 640 (`window.rs:12`, locked by `v15_04`), so 375 x 700 shots render the component HTML with `app.css` in Edge headless. The 375 x 700 manual run stays in T18 (step 9). |

Test gaps (not written):
- Medium: the positive-`tabindex` check matches only values starting with 1 or 2 (`a11y.rs`, `assert_keyboard_reachable`); `tabindex="3"` would pass.
