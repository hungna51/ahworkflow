# Plugin mẫu

Thư mục này giữ các plugin mẫu của G5b. Không nằm trong `examples/` vì mọi thư mục con của `examples/` là một workflow (test `v11_catalog` và `t15_examples` đếm chúng).

| Thư mục | Minh họa |
|---|---|
| `don-mau/` | Một khối (`don_mau`), một công cụ (`don_mau_tra_cuu`), hai mục cài đặt (`so_dong`, `che_do`), một tab trả bảng; dữ liệu đơn giả, không gọi mạng. Cần Python 3 (`python`) trên PATH |

Cài: `ahw plugin install plugins-mau/don-mau`, hoặc ở trang Plugin của Cài đặt. Test: `crates/ahw-core/tests/pl27_sample.rs`.
