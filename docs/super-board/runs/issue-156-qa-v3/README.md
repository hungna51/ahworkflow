# QA v3 for #156 against `c900cab`

- Gate: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` (GATE_EXIT 0, `cargo-test.log`).
- R1 (reviewer round 1): `main.rs` `show_tab` is used by left bar open, create, import, bell; import error sets `View::Workflow`. Test `show_tab_leaves_settings_for_the_opened_workflow` passes.
- S-01…S-10 tests in `shell.rs` and `settings.rs` pass.
- Screenshots: SSR of `Shell` with `View::Settings` (the `in_shell` helper in `settings.rs` tests) with `assets/app.css` inlined, shot in headless Edge at 1920×1080 and 1000×640; 375×667 through a 375×667 iframe, cropped.
