# QA #64 v1 · head `a885934`

Lệnh (giống CI), chạy trong `.claude/worktrees/issue-64-qa`:

| Lệnh | Kết quả | Log |
|---|---|---|
| `cargo fmt --all --check` | xanh | `fmt.log` |
| `cargo clippy --workspace --all-targets -- -D warnings` | xanh | `clippy.log` |
| `cargo test --workspace` | xanh, `v11_catalog` 9/9 | `test.log` |

| AC | Test | Kết quả |
|---|---|---|
| V11-01 | `v11_01_list_names_and_block_counts_skips_folders_without_workflow` | ✅ |
| V11-02 | `v11_02_create_makes_valid_empty_workflow_clean_unique_folder` | ✅ |
| V11-03 | `v11_03_rename_changes_name_only` | ✅ |
| V11-04 | `v11_04_delete_calls_trash_with_path_and_keeps_folder_on_failure` | ✅ |
| V11-05 | `v11_05_delete_refused_while_engine_lock_held` | ✅ |
| V11-06 | `v11_06_import_copies_files_skips_run_data_numbers_duplicates` | ✅ |
| V11-07 | `v11_07_open_broken_workflow_names_reason_and_path` | ✅ |
| V11-08 | `v11_08_import_without_workflow_json_errors` | ✅ |
| V11-09 | `v11_09_all_examples_import_and_open` | ✅ |

Các test khớp từng dòng V11 trong `docs/specs/G2-canvas/tests.md` (trên `main`), không nới.

## Test gaps (not written)
- Medium: `SystemTrash` (thùng rác Windows thật) không có test tự động.
- Low: `delete` thả khóa rồi mới gọi thùng rác; engine giành khóa trong khe đó thì vẫn xóa.
- Low: xóa thất bại để lại `state/engine.lock` (thư mục và `workflow.json` còn nguyên).
- Low: `name` rỗng (`""`) rơi về tên thư mục chưa có test riêng.
