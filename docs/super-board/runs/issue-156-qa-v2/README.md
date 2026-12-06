# QA v2 for #156 against `64840bc`

- Gate: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` (exit 0, `cargo-test.log`).
- Screenshots: SSR of `Shell` with `View::Settings` and the Settings frame (the `in_shell` helper in `settings.rs` tests), inlined with `crates/ahw-app/assets/app.css`, shot in headless Edge.
- 375×667: Edge headless clamps windows to about 492px, so the page sits in a 375×667 `srcdoc` iframe.
- Click check: `elementFromPoint` at the centre of `theme-dark`, `theme-light` and "Quay lại Workflow" hits the button itself and the button is inside the viewport, at 1920, 1000 and 375px, both themes.
