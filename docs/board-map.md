# Bản đồ board AHWorkflow (giai đoạn G1)

File này do `tools/board-map/build.py` sinh ra, đừng sửa tay. Cập nhật: 2026-12-05 12:50.
Mũi tên A → B nghĩa là B phải đợi A xong. Màu là cột trên [board](https://github.com/users/hungna51/projects/1).

Tóm tắt: Xong 15.

```mermaid
flowchart LR
    T1["T1 · #7<br/>Kiểu cổng, luật nối dây"]:::Done
    T2["T2 · #8<br/>Đọc và kiểm tra luồng"]:::Done
    T3["T3 · #9<br/>Lưu hàng đợi, chống mất"]:::Done
    T4["T4 · #10<br/>Sự kiện và nhật ký"]:::Done
    T5["T5 · #11<br/>Danh sách loại khối"]:::Done
    T6["T6 · #12<br/>Xử lý một job"]:::Done
    T7["T7 · #13<br/>Chạy liên tục"]:::Done
    T8["T8 · #14<br/>Thử lại, tạm dừng"]:::Done
    T9["T9 · #15<br/>Hồi phục sau khi tắt"]:::Done
    T10["T10 · #16<br/>Gọi chương trình ngoài"]:::Done
    T11["T11 · #17<br/>Rẽ nhánh theo điều kiện"]:::Done
    T12["T12 · #18<br/>Gộp các nhánh"]:::Done
    T13["T13 · #19<br/>Chia việc, gom kết quả"]:::Done
    T14["T14 · #20<br/>Theo dõi thư mục"]:::Done
    T15["T15 · #21<br/>Xem job, luồng mẫu"]:::Done
    T1 --> T2
    T1 --> T5
    T4 --> T5
    T2 --> T6
    T3 --> T6
    T4 --> T6
    T5 --> T6
    T6 --> T7
    T7 --> T8
    T8 --> T9
    T6 --> T10
    T6 --> T11
    T6 --> T12
    T12 --> T13
    T7 --> T14
    T9 --> T15
    T10 --> T15
    T11 --> T15
    T13 --> T15
    T14 --> T15
    classDef Backlog fill:#e5e7eb,stroke:#6b7280,color:#111827,stroke-width:2px
    classDef Ready fill:#dbeafe,stroke:#2563eb,color:#111827,stroke-width:2px
    classDef Building fill:#fef3c7,stroke:#d97706,color:#111827,stroke-width:2px
    classDef QA fill:#ede9fe,stroke:#7c3aed,color:#111827,stroke-width:2px
    classDef Review fill:#cffafe,stroke:#0891b2,color:#111827,stroke-width:2px
    classDef Blocked fill:#fee2e2,stroke:#dc2626,color:#111827,stroke-width:2px
    classDef Done fill:#dcfce7,stroke:#16a34a,color:#111827,stroke-width:2px
```

| Việc | Issue | Cột | Làm gì | PR |
|---|---|---|---|---|
| T1 | [#7](https://github.com/hungna51/ahworkflow/issues/7) | Xong | Mỗi cổng mang loại dữ liệu nào (chữ, json, file, ảnh, thư mục) và khi nào hai cổng nối được: cùng loại, hoặc loại con nối vào loại cha. | [#23](https://github.com/hungna51/ahworkflow/pull/23) (MERGED) |
| T2 | [#8](https://github.com/hungna51/ahworkflow/issues/8) | Xong | Đọc `workflow.json` và từ chối luồng sai: dây sai loại, có vòng, cổng không tồn tại, file mới hơn engine. Có lệnh `ahw validate`. | [#27](https://github.com/hungna51/ahworkflow/pull/27) (MERGED) |
| T3 | [#9](https://github.com/hungna51/ahworkflow/issues/9) | Xong | Lưu hàng đợi job xuống đĩa theo cách ghi an toàn, tắt máy giữa chừng không mất dữ liệu. Có khóa để mỗi luồng chỉ chạy một engine. | [#25](https://github.com/hungna51/ahworkflow/pull/25) (MERGED) |
| T4 | [#10](https://github.com/hungna51/ahworkflow/issues/10) | Xong | Phát sự kiện khi job đi qua khối và ghi vào `events.jsonl`. Có kho dịch vụ chung cho khối và plugin. | [#24](https://github.com/hungna51/ahworkflow/pull/24) (MERGED) |
| T5 | [#11](https://github.com/hungna51/ahworkflow/issues/11) | Xong | Nơi khối có sẵn và plugin cùng đăng ký loại khối (cổng, cấu hình). Kèm plugin giả để chạy test. | [#28](https://github.com/hungna51/ahworkflow/pull/28) (MERGED) |
| T6 | [#12](https://github.com/hungna51/ahworkflow/issues/12) | Xong | Cho một job đi qua một khối theo 5 bước an toàn. Gồm `ahw trigger` (tạo job) và `ahw step` (chạy một nhịp). | [#29](https://github.com/hungna51/ahworkflow/pull/29) (MERGED) |
| T7 | [#13](https://github.com/hungna51/ahworkflow/issues/13) | Xong | Mỗi khối một vòng lặp riêng, nhiều job cùng lúc, nhánh độc lập không chặn nhau. Gồm `ahw run`. | [#33](https://github.com/hungna51/ahworkflow/pull/33) (MERGED) |
| T8 | [#14](https://github.com/hungna51/ahworkflow/issues/14) | Xong | Khối lỗi thì thử lại (nghỉ 1s, 2s, 4s…), hết lượt thì tạm dừng và giữ hàng đợi. Có `ahw pause` và `ahw resume`. | [#36](https://github.com/hungna51/ahworkflow/pull/36) (MERGED) |
| T9 | [#15](https://github.com/hungna51/ahworkflow/issues/15) | Xong | Mở lại sau khi bị tắt đột ngột: job chạy dở được chạy lại ở đúng khối, job đã xong chỉ giao tiếp, không giao hai lần. | [#37](https://github.com/hungna51/ahworkflow/pull/37) (MERGED) |
| T10 | [#16](https://github.com/hungna51/ahworkflow/issues/16) | Xong | Khối gọi plugin: JSON vào qua stdin, JSON ra qua stdout; mã thoát khác 0 hoặc quá 10 phút là lỗi. | [#32](https://github.com/hungna51/ahworkflow/pull/32) (MERGED) |
| T11 | [#17](https://github.com/hungna51/ahworkflow/issues/17) | Xong | Khối If: chuyển job sang nhánh true hoặc false theo biểu thức CEL, sai cú pháp bị từ chối khi nạp luồng. | [#34](https://github.com/hungna51/ahworkflow/pull/34) (MERGED) |
| T12 | [#18](https://github.com/hungna51/ahworkflow/issues/18) | Xong | Khối Merge chế độ nhánh: chỉ chạy khi job đã có dữ liệu ở mọi cổng vào. | [#31](https://github.com/hungna51/ahworkflow/pull/31) (MERGED) |
| T13 | [#19](https://github.com/hungna51/ahworkflow/issues/19) | Xong | Khối Chia tách danh sách thành job con chạy song song; Merge chế độ gom chờ đủ rồi gộp đúng thứ tự. | [#38](https://github.com/hungna51/ahworkflow/pull/38) (MERGED) |
| T14 | [#20](https://github.com/hungna51/ahworkflow/issues/20) | Xong | Mỗi file mới (đứng yên 2 giây) tạo một job; file được chép vào job, file gốc giữ nguyên. | [#35](https://github.com/hungna51/ahworkflow/pull/35) (MERGED) |
| T15 | [#21](https://github.com/hungna51/ahworkflow/issues/21) | Xong | Lệnh `ahw job` xem job đã qua khối nào và dừng vì sao; kèm 5 luồng mẫu trong `examples/` để nghiệm thu G1. | [#39](https://github.com/hungna51/ahworkflow/pull/39) (MERGED) |

Chi tiết từng việc: `docs/specs/G1-engine/tasks.md`. Bộ test khóa: `docs/specs/G1-engine/tests.md`.
