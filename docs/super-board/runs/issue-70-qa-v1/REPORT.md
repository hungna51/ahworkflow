# QA v1 · issue #70 · PR #122 · head ca98bff

Local tests: `cargo test -p ahw-app`

| AC | Test (crates/ahw-app/src/tabs.rs) | Result |
|---|---|---|
| V17-01 | v17_01_tabs_are_named_by_the_catalog_open_selects_close_picks_a_neighbour, v17_01_the_left_bar_lists_every_catalog_workflow, v17_01_the_tab_bar_marks_the_selected_tab_and_labels_each_close_button | pass |
| V17-02 | v17_02_no_workflow_shows_create_and_import_buttons | pass |
| V17-03 | v17_03_a_broken_workflow_shows_reason_path_open_folder_and_no_run_button | pass |
| V17-04 | v17_04_opening_the_same_workflow_twice_keeps_one_tab | pass |

Gates (CI parity): `cargo fmt --all --check` ok · `cargo clippy --workspace --all-targets -- -D warnings` ok · `cargo test -p ahw-app` 14 unit + 3 integration passed.

Not verified: click-through in the running window. The dev build started (process up) but the
computer-use tool cannot grant a dev build that is not an installed app, so no screenshots.
ACs are HTML-structure checks (rendered with dioxus_ssr), so no viewport screenshots were taken.

Test gaps (not written, Medium/Low):
- Medium: no test fires the click handlers (list click opens a tab, x closes it) through the app wiring in main.rs; Tabs logic and rendered HTML are covered separately.
- Low: a selected tab whose workflow left the catalog keeps `selected` pointing at it, so the workspace shows the empty text while other tabs stay open. Not reachable until V18 refreshes the catalog.
