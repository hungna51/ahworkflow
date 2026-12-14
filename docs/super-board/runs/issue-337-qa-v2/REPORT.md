# QA v2 - issue #337 (G5d2 M8), head fc456a5

Gates on fc456a5: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace` (AHW_SECRETS=memory) all green; AD-35, AD-36 x2, AD-37 x2 and
`m8_drafts_and_cards_scroll_in_a_strip_and_the_input_stays_last` pass.

UI: HTML from `dioxus_ssr` (`ChatBox`, same render as the tests) + `app.css`, loaded in a
375x700 / 1000x640 iframe (headless Chrome), dark and light. Not the native window (no model here).
The temporary dump test was not committed.

Fixed: v1 overflow. 375x700, dialog 76..620 (typical) / 61..605 (worst case):
input 546..596 and Send 568..596 stay inside the box with list open + draft + confirm card + error + undo.

New defect (AC4): the strip for drafts and cards is capped at 20% of the box (108 px of 544).
A typical draft card (1 change, no error) is 128 px, Gop / Bo nhap are at 481..511 while the strip ends at 492
(1000x640) and 541..571 vs 552 (375x700): the buttons are cut in half. With a 3-line summary they are fully hidden
(513..543 vs 492). The strip scrolls but shows no cue, and the messages area above keeps ~80 px of empty space.
With the list open, the confirm card (Cho phep / Tu choi) is under the draft card, also out of sight.
