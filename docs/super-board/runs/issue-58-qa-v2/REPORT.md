# QA v2 - issue #58, PR #121 @ 2a44f48

- V5-01 to V5-09: green (`v5_command`, 9 tests).
- R1 fix (SetBlockConfig uses `BlockType::fields()`): `{"mode":"bogus"}` on `merge` is rejected naming `mode`; file and revision unchanged (`qa_v5_06_choice_outside_*`). A valid `Choice` with other keys unset is accepted and written (`qa_v5_06_valid_choice_*`, new in v2).
- fmt, clippy -D warnings, test --workspace: green, 198 tests. First test run hit linker LNK1102 (out of memory) on parallel links; re-run with `-j 2` is clean.
- Not written (Medium): keys not in `fields()` are accepted unchecked; required keys are not checked at edit time (by design, builder note).
