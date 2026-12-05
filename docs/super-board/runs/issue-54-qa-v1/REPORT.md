# QA #54 · v1 · `6f9513e`

Không có giao diện, nên không có ảnh chụp màn hình.

| AC | Test | Kết quả |
|---|---|---|
| V2-01 | `v2_01_defaults_map_keys_to_defaults_and_null_for_required` | xanh |
| V2-02 | `v2_02_values_are_checked_by_kind` | xanh |
| V2-03 | `v2_03_required_field_left_empty_is_rejected` | xanh |
| V2-04 | `v2_04_defaults_match_the_config_g1_blocks_read` + toàn bộ test G1 | xanh |

Lệnh chạy (khớp CI), cả ba đều qua:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Soát khoảng trống test

Không có khoảng trống mức High. Mức Medium/Low, không chặn:

- Trường bắt buộc kiểu Bool nhận `false` và kiểu Number nhận `0` (không coi là trống): hành vi đúng nhưng chưa có test ghim.
- `validate_config` trả lỗi của trường đầu tiên sai: chưa có test ghim thứ tự.
- Trường chọn mà danh sách lựa chọn chứa `""`: `""` được coi là trống, không phải lựa chọn.
- Trường tùy chọn kiểu Number nhận `""` thì hợp lệ (coi là trống).
