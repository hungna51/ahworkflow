# QA v2 — issue #82, head 59b3e5e

| Check | Result |
|---|---|
| `cargo fmt --all --check` | ok (`fmt.log`) |
| `cargo clippy --workspace --all-targets -- -D warnings` | ok (`clippy.log`) |
| `cargo test --workspace` | ok, 55 suites, 0 failed (`test.log`) |
| `cargo build -p ahw-app` | ok (`build.log`) |

## V27-03 (bounced in v1): unfinished number text
Chain checked link by link:
1. Chromium reports `value == ""` and `validity.badInput == true` for typed `1e` and `-`,
   and `badInput == false` for an emptied box (`badinput.html`, `badinput-result.txt`).
2. `document::eval` wraps the script in an `AsyncFunction` and sends its `return` value back
   (dioxus-desktop 0.7.10 `src/query.rs:79-80`), so `join::<bool>()` gets the flag.
3. `parse_box(.., bad_input=true)` returns `Err("Nhập một số")`; `submit` with `Err` only sets the
   error and never calls `on_commit` (`config_form.rs:132-149`); unit test
   `v27_03_a_wrong_value_shows_an_error_and_is_not_handed_on`.

Not run: a live click-through in the desktop app. Desktop control could not be approved in this
session (remote control), and the WebView2 debug port is disabled on this machine.
V27-01, 02, 04, 05 were run live in v1 on the same code (the fix touches only number boxes).
