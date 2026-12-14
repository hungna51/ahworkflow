# QA #280 (PR #320) v1

Local tests: cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace

| Check | Result |
|---|---|
| fmt, clippy -D warnings | pass |
| cargo test --workspace | 728 passed, 0 failed, 1 ignored |
| E-13 .. E-16 (e13_actions.rs, e14_actions_cmd.rs) | pass |
| Merge with origin/staging (81f989c) | clean (git merge-tree) |
| Key value never in actions.jsonl | pass (E-15, E-16, CLI smoke: grep of the secret = 0) |
| No real network / Credential Manager | pass (MemStore, AHW_SECRETS=memory) |

CLI smoke (AHW_SECRETS=memory, empty AHW_DATA_DIR): model add, key set, key delete, purge 1000 --yes,
model remove each wrote one line; `ahw actions` newest first; `ahw actions user` 5 lines,
`assistant` 0 lines, bad who exits 2.

Gaps written (e17_actions_qa.rs): `purge_as` is one line and a failed job makes it not ok;
`ahw actions` order, filter and bad argument.

Test gaps not written (Low): `purge --yes` with nothing to purge still logs one line
(`dọn 0 job`); the GUI has no hook for the log warning yet (T6).
UI not changed beyond models_page wiring: no screenshots needed.
