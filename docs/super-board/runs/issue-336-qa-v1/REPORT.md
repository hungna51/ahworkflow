# QA v1 — issue #336 (G5d2 M7), head eea1035

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `AHW_SECRETS=memory cargo test --workspace` | pass: 929 passed, 0 failed |
| `ad32_actions` (AD-32, AD-33, AD-34) | 4 passed |
| Existing tests changed | none (diff touches no test but the new `ad32_actions.rs`) |
| Real network in new tests | none (`FakeModel` only; no http/ureq in `ad32_actions.rs`) |
| `ahw assistant cost` on an empty data dir | `Trợ lý: 0 in, 0 out, 0.000000 USD` |
| UI | no UI file changed; screenshots not applicable |
