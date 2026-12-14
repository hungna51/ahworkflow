# QA v1 - issue #337 (G5d2 M8), head c8905a7

Gates on c8905a7: `cargo fmt --all --check` ok, `cargo clippy --workspace --all-targets -- -D warnings` ok,
`cargo test --workspace` ok (AHW_SECRETS=memory; 0 failed; AD-35, AD-36 x2, AD-37 x2 pass).

UI: HTML from `dioxus_ssr` (the same `ChatBox` / `Bubble` the tests render) + `crates/ahw-app/assets/app.css`,
viewed in a browser at 1000x640 and 375x700, dark and light. Not the native window (no model for a real chat here).
Fixture: 4 chats (idle with draft, running, waiting, empty), one draft with 4 changes and a blocked reason,
a confirm card, summary bar, error and undo line.

Defect: 375x700, list open + draft card + error or undo line. Box is 76..620 px; the composer
(textarea + Send/Dung) is 606..673 px, 53 px outside the dialog, under the bubble (636..684).
Without error and undo the composer ends at 619 px (fits by 1 px).
