# QA v1 - issue #220 (G4 T10, ai agent loop)

Head tested: `0c4b993` (builder), plus QA test commit on top.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test --workspace` | pass (rc 0, no failures) |
| A-06 (`a06_ai_steps.rs`, 4 tests) | pass |
| A-13 (`a13_ai_cancel.rs`, 2 tests) | pass |
| A-14 (`a14_ai_window.rs`, 2 tests) | pass |
| Gap tests `a06_ai_timeout_qa.rs` (2 tests): `timeout_s` ends a slow call; `timeout_s` counts the whole loop | pass |
| No real network, no API key in diff | pass (fake model on localhost; grep for `sk-`, `api.openai`, `api.anthropic` over the diff: none) |

Test gaps not written (Medium): cancelling an in-flight model call only drops the result (plan 10); `Eq` dropped on `Event`.
