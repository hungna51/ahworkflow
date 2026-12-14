# QA issue #283 (G5a T9), v1

Head under test: `56d4922`, base `staging` f10dcf5.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test --workspace` | 836 passed, 0 failed, 1 ignored (E-30, needs the real Credential Manager) |
| E-26 `e26_01` to `e26_04` (`a11y.rs`) | pass |
| E-23 `e23_purge_*`, `e23_actions_*`, `e23_key_status_*` (`ahw-core/tests/e23_cli.rs`) | pass |
| `node tools/app-css/build.mjs` | `app.css` unchanged |
| Tests touch the network or the real Credential Manager | no: `AHW_SECRETS=memory`, `AHW_DATA_DIR` is a temp dir |
| Key value in files, logs, `actions.jsonl`, errors | none: E-23 scans the data dir after `ahw key status`; `e10_key_hygiene` still green |

Not covered (PO, step 9): a real key in Credential Manager, `cargo test -- --ignored` (E-30), real-app screenshots in both themes at 1000 x 640 and 375 x 700, a manual Tab pass. No UI code changed in this PR, so AC 4 does not apply to the diff.
