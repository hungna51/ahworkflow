# G1: Kế hoạch (bước 3)

Trạng thái: duyệt 2026-12-04.

Cách làm cho `spec.md`.

## 1. Crate và module

Giữ hai crate (Q10). Mọi thứ của G1 nằm trong `ahw-core`:

| Module | Việc |
|---|---|
| `types` | Kiểu cổng: `text`, `json`, `file`, `image` (con của `file`), `folder`, và kiểu plugin khai báo kèm kiểu cha. Hàm `can_connect(from, to)` |
| `model` | `Workflow`, `Block`, `Port`, `Wire` đọc từ `workflow.json`. Kiểm tra: kiểu dây, vòng (sắp xếp topo), cổng tồn tại, `schema_version`, biên dịch trước biểu thức CEL |
| `context` | `Context` giữ dịch vụ theo khóa và bus sự kiện. Mọi đăng ký trả về một `Registration`; drop nó là gỡ đăng ký (kiểu Harness) |
| `registry` | Bộ đăng ký loại khối. Mỗi loại khối mô tả cổng, cấu hình, và một hàm chạy `run(job, inputs) -> outputs`. Khối có sẵn và khối plugin đăng ký y như nhau |
| `blocks` | Khối có sẵn: `manual_input`, `folder_watch`, `process`, `if`, `split`, `merge`, `write_files` |
| `plugin` | Đọc `plugins/<tên>/plugin.toml`, đăng ký các loại khối tiến trình của plugin |
| `store` | Bố cục thư mục, hàng đợi trên đĩa, ghi file nguyên tử (ghi file tạm rồi đổi tên) |
| `events` | Kiểu `Event`, ghi `runs/<job>/events.jsonl`, phát lên bus |
| `engine` | Bộ lập lịch: chạy liên tục (`run`) hoặc từng nhịp (`step`) |

Dòng lệnh `ahw` là một `[[bin]]` trong `ahw-core` (`src/bin/ahw.rs`), không thêm crate thứ ba. G2 sẽ gọi thẳng thư viện, không qua dòng lệnh.

## 2. Thư mục một workflow khi chạy

```
workflows/<wf>/
  workflow.json
  state/
    blocks/<khối>.json           trạng thái khối: running | paused_error | paused_manual, lỗi cuối
    queues/<khối>/<seq>_<job>.json   hàng đợi, seq tăng dần giữ thứ tự
    inflight/<khối>/<seq>_<job>.json   job đang chạy (đã lấy khỏi hàng đợi, giữ seq cũ để trả về đúng chỗ)
    gather/<merge>/<job-cha>.json    Merge chế độ gom: cần bao nhiêu job con, đã có bao nhiêu
  workspaces/<khối>/<job>/
    in/<cổng>/                   đầu vào khối nhận được
    out/<cổng>/                  đầu ra; phần không dây giữ lại ở đây
    done.json                    đánh dấu khối đã chạy xong job này
  runs/<job>/events.jsonl
```

Job id là ULID (sắp xếp theo thời gian). Job con là `<job-cha>.<thứ-tự>`.

## 3. Một khối xử lý một job (thứ tự chống mất dữ liệu)

1. Đổi tên file hàng đợi đầu tiên sang `inflight/`. Khối tạm dừng thì không lấy.
2. Chạy khối với `in/`, ghi kết quả vào `out/`. Lỗi: thử lại theo `retry` (nghỉ 1s, 2s, 4s...). Hết lượt: trả job về **đầu** hàng đợi, ghi `paused_error`, phát sự kiện `BlockPaused`.
3. Ghi `done.json`.
4. Giao hàng theo từng dây: cổng nối một khối thì đổi tên `out/<cổng>` sang `workspaces/<khối-sau>/<job>/in/<cổng>`; nối nhiều khối thì chép cho các khối trước, đổi tên cho khối cuối. Rồi thêm job vào hàng đợi khối sau. Mỗi bước giao kiểm tra trước nên chạy lại không bị trùng.
5. Xóa file `inflight/`.

**Khôi phục khi mở lại:** job trong `inflight/` có `done.json` thì làm tiếp từ bước 4; không có thì trả về đầu hàng đợi và chạy lại khối đó (story 14).

## 4. Khối điều phối

- **If:** biểu thức CEL, biến `data` là json của job, `files` là danh sách tên file. Biên dịch lúc nạp workflow; lỗi lúc chạy là lỗi khối. Thư viện: crate `cel`.
- **Split:** đầu vào json mảng hoặc thư mục; thư mục thì sắp theo tên file. Tạo N job con, ghi `gather/<merge>/<job-cha>.json` với N cho Merge gom phía sau (tìm Merge gom gần nhất theo đường đi).
- **Merge nhánh:** chạy khi `in/` có đủ mọi cổng cho job đó.
- **Merge gom:** nhận job con, chờ đủ N, gộp theo thứ tự thành một gói cho job cha rồi đi tiếp bằng job id cha.

## 5. Khối tiến trình (plugin)

`plugin.toml` khai báo loại khối: tên, cổng vào ra kèm kiểu, lệnh chạy. Engine chạy lệnh với thư mục làm việc là workspace của job. Stdin nhận `{ "job", "inputs": { cổng: đường dẫn hoặc json } }`; stdout trả `{ "outputs": { cổng: ... } }`. Mã thoát khác 0, stdout sai định dạng, hoặc quá `timeout` (mặc định 10 phút) đều là lỗi. Stderr ghi vào nhật ký.

## 6. Lập lịch

Tokio, mỗi khối một vòng lặp lấy việc từ hàng đợi của nó; job con chạy song song tới giới hạn `concurrency` của khối (mặc định 1, Split không giới hạn job con nhưng khối sau vẫn theo `concurrency` của chính nó). `step` chạy mỗi khối tối đa một job rồi dừng. Nhánh độc lập không chờ nhau vì mỗi khối có hàng đợi riêng.

## 7. Dòng lệnh

`ahw run <wf>` chạy engine ở tiền cảnh tới khi Ctrl+C (bật theo dõi thư mục). `ahw trigger`, `pause`, `resume`, `step`, `job`, `validate` thao tác trên thư mục workflow; nếu engine đang chạy thì nó thấy thay đổi ở `state/`. Chốt ở T7: mỗi vòng lặp khối quét hàng đợi của mình mỗi 50 ms (không dùng `notify`, tránh lệch giữa các hệ điều hành; `notify` chỉ dùng cho `folder_watch`, T14).

## 8. Thư viện thêm vào

`serde`, `serde_json`, `toml`, `cel`, `notify`, `tokio`, `ulid`, `thiserror`, `clap` (chỉ cho bin `ahw`); dev: `tempfile`. Bản cụ thể chốt lúc làm.

## 9. Test (bước 7)

- `crates/ahw-core/tests/`: test tích hợp theo từng tiêu chí nghiệm thu, mỗi tiêu chí một file.
- Plugin giả: `[[bin]] ahw-test-plugin` trong `ahw-core`, hành vi điều khiển qua cấu hình khối (trả kết quả, lỗi N lần rồi qua, treo để test timeout). Test gọi nó qua `CARGO_BIN_EXE_ahw-test-plugin`, không cần PowerShell hay Python.
- Test kill: chạy bin `ahw` thành tiến trình con, kill giữa chừng, chạy lại, so thư mục.
- `examples/`: 5 workflow mẫu trong tiêu chí nghiệm thu, có test chạy chúng.

## 10. Thứ tự việc (nháp cho bước 5)

1. `types` + `model` + kiểm tra workflow (`ahw validate`)
2. `store`: hàng đợi, ghi nguyên tử, bố cục thư mục
3. `context` + `registry` + `events`
4. `engine` với `manual_input`, `write_files`, `ahw-test-plugin`; `run`, `trigger`, `step`
5. Tạm dừng, thử lại, `pause` / `resume`, khôi phục sau kill
6. `process` + `plugin.toml`
7. `if` (CEL)
8. `merge` nhánh, `split` + `merge` gom
9. `folder_watch`
10. `ahw job`, `examples/`, `converge.md`
