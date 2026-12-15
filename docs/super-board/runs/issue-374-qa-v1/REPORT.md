# QA v1 - issue 374 (actions log table at 1000 px)

Method: SSR markup of `ActionsTable` (temporary test, discarded) inside the Settings frame, with the committed
`crates/ahw-app/assets/app.css`, in a browser at 1000x700 and 375x700, both themes. `node tools/app-css/build.mjs --check`: up to date.

| AC | Result |
|---|---|
| 1000x700: no horizontal scroll, Undo visible | pass, both themes: wrapper scrollWidth 728 = clientWidth 728; every Undo button right edge <= 1000 |
| No mid-word break in Object and Command | pass: `overflow-wrap: break-word`, `word-break: normal`, no `break-all` |
| Fits at 375 px, both themes | pass with realistic rows: 343 = 343, Undo right edge 358 <= 375. Fails only with a 65-char unbroken target (scrollWidth 527 > 343, wrapper scrolls) |
| Screenshots both themes, 1000 and 375; check-ui + cargo test green | cargo fmt/clippy/test --workspace green (this run). `docs/prototype/tools/check-ui.mjs` not run: it checks the prototype HTML, red 7 lines R-39 before this PR (builder report) |

Not the real WebView2 window (no debug port): SSR + app.css in a browser.
At >= 1600 px the table is a table again (display: table, no overflow).
