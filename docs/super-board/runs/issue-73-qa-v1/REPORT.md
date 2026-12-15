# QA v1 · issue #73 (V20 canvas SVG) · head 02ba7c6

Verdict: PASS.

## Automated (worktree issue-73-qa)
- `cargo fmt --all --check` ok
- `cargo clippy --workspace --all-targets -- -D warnings` ok
- `cargo test --workspace -j 2` ok (all suites green). `-j` default hit LNK1102 (linker out of memory) on this machine, not a code fault.
- V20-01 to V20-05 each have a test in `crates/ahw-app/src/canvas/draw.rs` (lines 476, 496, 532, 558, 565), all green.

## Run in the real app (debug build, WebView2, fake profile with example workflows)
- Open workflow tab: canvas shows blocks (Vietnamese kind labels), typed port dots, wires, grid.
- Drag background with the mouse (pointer events): pan +150,+80 exact, saved to `state/view.json`.
- Wheel 3 notches at cursor: zoom 1.0 to 1.331 around the cursor, saved.
- **Căn vừa khung**: fits and centres the blocks (zoom clamped at 3.0 for a single block); saved.
- Light theme + grid off at the minimum window 1000x640: no grid, wires and blocks readable, fit works.
- 100 blocks and 197 wires opened in about 1 s, fit shows all, no error on stderr.
- A workflow with a cycle shows the error card, not a broken canvas.

## Test gaps (not written)
- Medium: pan, zoom and fit handlers have no automated test (only View math from V19 and the static drawing); verified by hand above.
- Medium: file drop together with pointer drag on WebView2 is not testable yet: no drop zone exists in this PR (comes with the Đầu vào block, spec story 10). Pointer drag alone works on WebView2.
- Low: a back-pointing wire loops outside the block bounds, so Fit ignores it (cosmetic).
