# QA v3 · issue #82 · PR #142

Head tested: `3576bbc` (staging merged into the branch to clear the conflict in `draw.rs` and `app.css`).

| Check | Result | Log |
|---|---|---|
| `cargo fmt --all --check` | ✅ | `fmt.log` |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ | `clippy.log` |
| `cargo test --workspace` | ✅ 326 passed, 0 failed | `test.log` |

| AC | Test | Result |
|---|---|---|
| V27-01 | `config_form::tests::v27_01_each_kind_gets_its_own_control` | ✅ |
| V27-02 | `config_form::tests::v27_02_labels_and_help_come_from_the_field_not_the_key` | ✅ |
| V27-03 | `config_form::tests::v27_03_a_wrong_value_shows_an_error_and_is_not_handed_on` | ✅ |
| V27-04 | `config_form::tests::v27_04_a_right_value_is_one_set_block_config_with_that_key`, `v27_04_the_same_value_is_not_handed_on` | ✅ |
| V27-05 | `config_form::tests::v27_05_a_required_field_left_empty_is_marked` | ✅ |
| V27-06 | `config_form::tests::v27_06_a_plugin_key_without_description_takes_its_kind_from_the_default` | ✅ |
| Inspector | `inspector::tests::v27_the_info_tab_ends_with_the_config_form_of_the_block_type` | ✅ |

Merge check: the `set_config` handler in `canvas/draw.rs` (sends `Command::SetBlockConfig`, wired as `on_config`) is the same code as at `8ca70ae`; only its place in the file moved.

Live app: not re-run in v3. v1 ran V27-01/02/04/05 live in both themes; v2 verified the V27-03 fix at browser and test level. The merge changed no form code.
