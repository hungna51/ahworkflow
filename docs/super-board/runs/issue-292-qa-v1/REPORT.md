# QA issue #292 · v1 · head `f11334d`

Gate (worktree `issue-292-plugin-settings`, Windows):

- `cargo fmt --all --check`: ok
- `cargo clippy --workspace --all-targets -- -D warnings`: ok
- `cargo test --workspace`: 120 test binaries, 773 passed, 0 failed, 1 ignored

Locked tests (`g5b-tests.md`):

| ID | Test | Result |
|---|---|---|
| PL-11 | `pl11_settings.rs` `pl11_unsaved_settings_read_as_their_declared_defaults`, `pl11_five_plain_kinds_save_and_read_back` | ok |
| PL-12 | `pl11_settings.rs` `pl12_bad_values_name_the_key_and_leave_the_file_alone` | ok |
| PL-13 | `pl13_env.rs` `pl13_block_and_tool_get_their_own_plugin_settings`, `pl13_a_changed_value_reaches_the_next_run_without_a_reload` | ok |
| PL-14 | `pl13_env.rs` `pl14_a_secret_lives_in_the_store_reaches_the_process_and_never_a_file_or_log`, `pl14_a_secret_without_a_key_store_is_refused` | ok |

AC2: the new tests use `MemStore` and `tempfile`; no network, no Credential Manager, no Recycle Bin (grep of the new files finds none).

AC3: PL-14 scans every file under the data folder (settings.json, run.log, run.json) after an ok run and a failing run that echoes the key on stderr; only `***` is found, and the error holds `***`.

AC4: no UI change in this PR (plugin settings page is P6).

Test gaps (not written, Medium):

- `actions.jsonl` and the chat log are not touched by P4; the assistant path that could log a setting arrives with P8 (`set_plugin_setting`) and needs its own check there.
- Branch is 1 commit behind `staging` (`82d4bbc`, a UI string); the merge gate rebases.
