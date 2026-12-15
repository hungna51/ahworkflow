# QA v1 - issue #61 (V8: engine chạy job theo revision)

Head dưới test: `c131688`. Kết quả: PASS 4/4 AC.

| AC | Chứng minh |
|---|---|
| V8-01 | `v8_01_a_running_job_finishes_with_the_config_it_started_with` xanh |
| V8-02 | `v8_02_a_job_created_after_the_edit_uses_the_new_config` xanh |
| V8-03 | `v8_03_an_old_job_follows_the_wires_of_its_own_revision` xanh |
| V8-04 | `v8_04_a_job_run_again_after_a_kill_keeps_its_pinned_revision` xanh |

Cổng như CI: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace` (243 test, 0 lỗi) đều qua. Log: `cargo-test.log`.

Test bổ sung của QA (`crates/ahw-core/tests/v8_job_revision_qa.rs`, log `cargo-test-qa-gaps.log`):
- Job con của `split` và `merge` gather vẫn theo revision của job cha khi sửa `p` lúc con đang chờ: gom ra `["old","old","old"]`.
- Job ghim vào revision không có snapshot thì `step` trả lỗi, không chạy nhầm bản mới.

Không có UI trong thẻ này nên không có ảnh chụp.
