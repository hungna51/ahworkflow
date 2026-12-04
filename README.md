# AHWorkflow

Công cụ desktop điều phối luồng việc dạng khối nối dây, viết bằng Rust. Dùng chung cho nhiều loại tác vụ; xử lý đơn OHTA là một trường hợp dùng.

## Tài liệu

- `docs/spec/AHWorkflow_Spec.md`: spec gốc của sản phẩm
- `docs/decisions.md`: các quyết định kiến trúc đã chốt
- `docs/specs/<giai-đoạn>/`: spec, plan, tasks của từng giai đoạn (G0 đến G5)
- `docs/prototype/`: bản giao diện HTML tham chiếu
- `docs/DESIGN.md`: hướng thiết kế giao diện

## Cấu trúc

- `crates/ahw-core`: engine, không phụ thuộc giao diện
- `crates/ahw-app`: ứng dụng desktop (giao diện Dioxus từ G2)

## Phát triển

```powershell
cargo test --workspace
cargo run -p ahw-app
```

Mỗi PR phải qua `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` và `cargo test --workspace` (CI trên Windows).
