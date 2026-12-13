# QA #216 v1 — G4 T6 `ai.limits`

Head tested: `4bb7055` (branch `issue-216-gioi-han-song-song-retry-after`, base `staging` @ `7bc4af1`).

| AC | Result | Proof |
|---|---|---|
| 1. `ai.limits` caps calls per model by `max_parallel`, app-wide; waiter checks cancel every 100 ms; `Retry-After` wait capped at 60 s | pass | `a08_01` (peak 2 of 5 at the fake server), `a08_02` (per model), `a08_03` (cancel seen < 250 ms, no slot taken), `a08_04` (freed slot wakes waiter), `a08_05` (0 counts as 1); `ai/limits.rs` `CANCEL_POLL = 100 ms`; `provider.rs:38` `MAX_RETRY_AFTER = 60 s`, `provider.rs:290`; A-07 green |
| 2. A-08 green; G1-G3 tests green; fmt, clippy, test workspace green | pass | `cargo fmt --all --check` 0 · `cargo clippy --workspace --all-targets -- -D warnings` 0 · `cargo test --workspace` 573 passed, 0 failed (`cargo-test-workspace.log`) · A-07 + A-08 10 runs in a row, 20/20 ok (`a07-a08-repeat.log`) |
| 3. No real network; no API key in any file | pass | fake model binds `127.0.0.1:0`; A-08 model has empty `key_env`; PR diff has no key; repo grep finds only fake test keys (`sk-ant-test-1`) |

## Test gaps (not written)
- Medium: the 60 s cap on `Retry-After` has no test (one would wait 60 s); the cap is one `min()` at `provider.rs:290`.
- Low: a 429 wait does not check the cancel flag; belongs to A-13 (T10 cancel).
- Low: no fairness order among waiters (`notify_all`); spec does not ask for one.
