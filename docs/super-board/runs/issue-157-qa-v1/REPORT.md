# QA v1 · issue #157 · head 5d67299

Lệnh: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` (cả ba xanh; `draw.rs` 161 test qua, trong đó `the_canvas_text_is_not_selectable_but_the_rule_comes_with_the_app_css`).

| AC | Bằng chứng |
|---|---|
| 1. Chữ trên canvas không chọn được; ô nhập và bảng chi tiết vẫn chọn được | Test khóa lớp `select-none` trên phần tử `data-role="canvas"` và quy tắc `user-select:none` trong `app.css`. Test có sẵn `v36_03_the_shortcuts_live_on_the_canvas_not_around_the_inspector_text_boxes` khóa: canvas không chứa `<input>`/`<textarea>`, bảng chi tiết nằm sau canvas. Edge headless (cùng engine WebView2), HTML do `dioxus_ssr` dựng + `app.css` thật: `getComputedStyle(...).userSelect` = `none` ở phần tử canvas, mọi `text` SVG (7), mọi `button`, mọi khối; = `auto` ở `input` và đoạn chữ mô phỏng bảng chi tiết đặt ngoài canvas. |
| 2. Đúng ở cả hai theme | Cùng phép đo ở `theme-dark` và `theme-light`: kết quả giống nhau. Ảnh: chọn hết trang (`selectAllChildren`) rồi chụp 1000×640: `before-*` canvas bị bôi xanh, `after-*` canvas không bị bôi, phần ngoài canvas vẫn bôi. |

Ảnh: `before-dark-1000x640.png`, `after-dark-1000x640.png`, `before-light-1000x640.png`, `after-light-1000x640.png`. Cột bên phải là phần tử mô phỏng bảng chi tiết (ô nhập + đoạn chữ), không phải bảng thật. Chưa chạy cửa sổ thật và kéo chuột bằng tay; chưa thử cửa sổ hẹp hơn 1000×640 (lớp này không phụ thuộc kích thước).

## Test gaps (not written)
- Low: không có test chạy trên WebView thật cho thao tác kéo chuột; phép đo computed style ở trên thay cho nó.
- Low: các khối `foreignObject`/HTML thêm sau này trong canvas nếu có ô nhập sẽ bị `select-none` kế thừa; hiện canvas không chứa ô nhập (test có sẵn khóa).
