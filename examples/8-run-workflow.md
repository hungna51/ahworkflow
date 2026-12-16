# Workflow mẫu G11: Gọi workflow khác và tự gọi có điểm dừng

Hai tệp JSON đặt trực tiếp trong `examples/` (giữ nguyên đúng 7 thư mục `1-chain`..`7-ai` cho các test khóa `v11_09` và `t15_02`):

- `8-run-workflow-main.json` -> đặt thành `<work>/main/workflow.json`
- `8-run-workflow-helper.json` -> đặt thành `<work>/helper/workflow.json`

Luồng chạy:
1. Trigger `src` với `"go"`: `cond` đi nhánh `true`, `call_helper` gọi sang `helper.step`, rồi `call_self` tự gọi chính `main` (`__self__`) vào `cond` với payload trả về từ `call_helper`.
2. Lần chạy 2 tại `cond`: `data != 'go'` nên rẽ nhánh `false` sang `done` và kết thúc gọn.
3. Chạy `helper` (`ahw step <work>/helper`) để xử lý job được gọi ở `step`.
