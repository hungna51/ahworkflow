# super-board run · ahworkflow · 2026-12-04

| Card | Lanes | Status | Column | Detail |
|---|---|---|---|---|
| #7 | build → qa → review | advanced | Done | PR #23 merged to staging as b40db3d, landing verified |
| #9 | build → qa → review | bounced | Ready | PR #25 conflicts with staging in crates/ahw-core/src/lib.rs (keep both mods); loop:rebase |
| #10 | build → qa → review | bounced | Ready | PR #24 R1: dropping a Registration deadlocks (context.rs:45, :116) |
| #10 | build → qa → review | human-gate | Blocked | PR #24 review clean (R1 fixed), merge gate exit 7: 477 > 400 lines; 🙋 merge request on #10 |
| #9 | build → qa → review | advanced | Done | PR #25 merged to staging as 8920ee9, landing verified |
| — | run end | stopped | — | only Blocked left (#10 🙋 size gate) |
| #8 | build → qa → review | human-gate | Blocked | PR #27 review sạch; merge gate exit 7: 548 > 400 dòng; 🙋 chờ người merge |
| #11 | build → qa → review | human-gate | Blocked | PR #28 review sạch (29 test xanh); merge gate exit 7: 538 > 400 dòng; 🙋 chờ người merge |
| #12 | build | blocked | Blocked | PR #29 (draft) 587 > 400 dòng; builder đề xuất tách T6a/T6b; ❓ chờ người quyết |
| #12 | review | human-gate | Blocked | PR #29 review sạch (T6-01..07 xanh, không finding); merge gate exit 7: 587 > 400 dòng; 🙋 chờ người merge |
| #13 | build → qa → review | human-gate | Blocked | PR #33 review sạch; merge gate exit 7: 408 > 400 dòng; 🙋 chờ người merge |
| #16 | build → qa → review | human-gate | Blocked | PR #32 review sạch (5/5 AC); merge gate exit 7: 545 > 400 dòng; 🙋 chờ người merge |
| #17 | build → qa → review | bounced | Ready | PR #34 review sạch nhưng merge gate exit 5: registry.rs xung đột với staging (merge block); loop:rebase |
| #18 | build → qa → review | advanced | Done | PR #31 merged vào staging (67c73f3), landing verified |
| #17 | build → qa → review | human-gate | Blocked | PR #34 rebase xong, review sạch (R1, R2 đã sửa); merge gate exit 7: 554 > 400 dòng; 🙋 chờ người merge |
| #19 | preflight | blocked | Blocked | trùng chỗ sửa `registry.rs` với PR #34 của #17 (⏳ blocked-by: 17); tự mở khi #17 đóng |
| #14 | build → qa | bounced | Ready | PR #36 QA v1 fail: T8-05 (hai job lỗi cùng lúc, concurrency 2, hàng đợi sai thứ tự 2,1,3; `Queue::return_front` store.rs:132); loop:rebuild-1 |
| #19 | preflight | blocked | Blocked | AC T13-05 cần pause/resume của #14 (⏳ blocked-by: 14); tự mở khi #14 đóng |
| #20 | build → qa → review | human-gate | Blocked | PR #35 review sạch (R1 Gap, R2 nit không chặn); merge gate exit 7: 539 > 400 dòng; 🙋 chờ người merge |
| #14 | build → qa → review | human-gate | Blocked | PR #36 rebuild xong, review sạch (R1, R2 should-fix không chặn); merge gate exit 7: 1084 > 400 dòng; 🙋 chờ người merge |
| #15 | build → qa → review | advanced | Done | PR #37 merged vào staging (e6e02b8), landing verified; 2 nit không chặn (R1, R2) |
| #19 | preflight | blocked | Blocked | trùng `engine.rs` với #15 (⏳ blocked-by: 15); tự mở khi #15 đóng |
| #19 | build | blocked | Blocked | PR #38 (draft) 564 > 400 dòng, đủ 5 AC, xanh cục bộ; builder đề xuất tách (split+cảnh báo / gather merge); ❓ chờ người quyết |
| #19 | review | human-gate | Blocked | PR #38 review sạch (T13-01..05 xanh, không finding); merge gate exit 7: 564 > 400 dòng; 🙋 chờ người merge |
| #21 | review | bounced | Ready | PR #39 R1: `ahw job` mất khối paused khi job tách ra hai khối sẵn sàng (report.rs:28, repro 'no block waiting' dù `c` còn paused_error); CI xanh, T15-02 đạt; loop:rebuild |
| #21 | preflight | halted | Ready | wave 14 halt: agent pre-flight đọc `pr list` thiếu `body,url` (do preflight.sh lỗi 'Argument list too long' trên Windows); halt giữ nguyên, claim giữ; #21 ở Ready (loop:rebuild-1), PR #39 draft chờ rebuild R1 |
| #21 | build → qa → review | human-gate | Blocked | PR #39 rebuild xong, review vòng 2 sạch (R1 đã sửa, CI xanh); merge gate exit 7: 988 > 400 dòng; 🙋 chờ người merge |
| #53 | build → qa → review | advanced | Done | PR #107 merged vào staging (0f0055b), landing verified |
| #54 | build → qa → review | advanced | Done | PR #109 merged vào staging (16f2b95), landing verified |
| #65 | build → qa → review | human-gate | Blocked | PR #108 review sạch (R1, R2 không chặn); merge gate exit 7: 813 > 400 dòng; 🙋 chờ người merge |
| #66 | build → qa → review | advanced | Done | PR #110 merged vào staging (4ed51be), landing verified; R1 Gap không chặn |
| #68 | build → qa → review | advanced | Done | PR #111 merged vào staging (95a0762), landing verified |
| #65 | human-gate → done | advanced | Done | PR #108 người merge vào staging (c7609dc), landing verified |
| #55 | build → qa | bounced | Ready | PR #114 QA v1 fail: V3-01 (`command` của plugin test kind Text nhưng plugin.rs:199 lưu mảng, validate() từ chối default của chính nó); loop:rebuild-1 |
| #56 | build → qa → review | human-gate | Blocked | PR #117 review sạch (R1, R2 không chặn); merge gate exit 7: 429 > 400 dòng; 🙋 chờ người merge |
| #64 | build → qa → review | bounced | Ready | PR #116 review sạch (R1..R3 nit) nhưng merge gate exit 5: xung đột `crates/ahw-core/Cargo.toml` với staging; loop:rebase |
| #72 | build → qa | bounced | Ready | PR #113 QA fail: `cargo test --workspace` đỏ ở v15_02 do geometry.rs đổi `assets/app.css` Tailwind; builder phải đổi từ hoặc sinh lại app.css; loop:rebuild-1 |
| #56 | human-gate → done | advanced | Done | PR #117 người merge vào staging (a1a45e3), landing verified |
| #55 | review | halted | Review | wave 3 halt: merge PR #116 (#64) lỗi 'merge commit cannot be cleanly created' do staging đổi khi #117 merge; PR #116 vẫn mở; halt đã lưu trữ (github-halt-20261205-192941.json); claim nhả, review chạy lại wave 4 |
| #64 | review | halted | Review | như trên; PR #116 đã được phiên chủ dự án giải xung đột lib.rs, 535 > 400 dòng, chờ người merge |
| #69 | qa | halted | QA | wave 3 halt giữa QA; 5 AC V16 đạt ở ec7acd2; chạy lại QA wave 4 |
| #72 | review | halted | Review | wave 3 halt trước khi ghi báo cáo review; chạy lại wave 4 |
| #55 | review | human-gate | Blocked | PR #114 review sạch (3 finding không chặn); merge gate exit 7: 2081 > 800 dòng (phần lớn log chứng cứ QA); 🙋 chờ người merge |
| #64 | review | advanced | Done | PR #116 merged vào staging (8efc189), landing verified |
| #72 | review | human-gate | Blocked | PR #113 review sạch; merge gate exit 7: 1421 > 800 dòng; 🙋 chờ người merge |
| #69 | qa → review | advanced | Done | PR #119 merged vào staging (a923559), landing verified |
| #58 | build | blocked | Blocked | PR #121 (draft) 549 dòng, cap cũ 400 nay 800 (#120) nhưng quyết định gộp hay chia thuộc người (❓); chờ người |
| #70 | build → qa → review | advanced | Done | PR #122 merged vào staging (c8553f8), landing verified; R1, R2 không chặn |
| #96 | preflight | blocked | Blocked | trùng chỗ sửa `main.rs`/`shell.rs`/`strings.rs` với #70 (⏳ blocked-by: 70); tự mở khi #70 đóng |
| #71 | build → qa → review | bounced | Ready | PR #123 review sạch (3 thread không chặn); merge gate exit 7: 971 > 800 dòng và xung đột `main.rs`, `app.css` với staging; loop:rebase, sẽ rebase sau #96 |
| #96 | build → qa → review | bounced | Ready | PR #124 review sạch; merge gate exit 5: xung đột `app.css`, `main.rs` với staging; loop:rebase |
| #96 | build → qa → review | advanced | Done | PR #124 merged vào staging (c0e442a), landing verified |
| #55 | human-gate → done | advanced | Done | PR #114 người merge vào staging (ecae342), landing verified |
| #72 | human-gate → done | advanced | Done | PR #113 người merge vào staging (6dcedec), landing verified |
| #98 | build → qa → review | advanced | Done | PR #125 merged vào staging (c4e759b), landing verified; R1 không chặn |
| #71 | build → qa → review | human-gate | Blocked | PR #123 rebase xong, review vòng 2 sạch (R1-R5 đã sửa); merge gate exit 7: 987 > 800 dòng; 🙋 chờ người comment done hoặc merge |
| #71 | review | advanced | Done | PR #123 merged vào staging (9b2dd3c) qua cổng merge sau khi cap lên 1500 (#126), landing verified |
| #58 | build → qa → review | bounced | Ready | PR #121 review R1 Bug: command.rs:203 tự suy `fields()` thay vì `BlockType::fields()`, SetBlockConfig nhận {"mode":"bogus"} (khoảng trống V5-06); 8 AC còn lại và 196 test xanh; loop:rebuild |
| #58 | build → qa → review | human-gate | Blocked | PR #121 review sạch (R1 đã sửa, 9/9 AC, 198 test xanh); merge gate exit 7: 2188 > 1500 dòng; 🙋 chờ người merge hoặc comment done |
| #73 | build → qa → review | advanced | Done | PR #127 merged vào staging (fd74adb), landing verified; R1-R3 không chặn |
| #102 | build → qa → review | halted | Review | wave 12 halt do agent review gọi `gh pr view 128 --json reviewThreads` (trường không hợp lệ), không phải lỗi dịch vụ; đã `--resume` bằng truy vấn đúng, review chạy lại wave 13 |
| #102 | review | advanced | Done | PR #128 merged vào staging (35e16ee), landing verified; lần chạy cổng đầu dính rustc ICE ở registry_qa.rs (không thuộc PR), chạy lại với jobs giới hạn đạt |
| #80 | preflight | blocked | Blocked | cần Command::RenameBlock chỉ có trong PR #121 (#58) và state.rs (⏳ blocked-by: 58); tự mở khi #58 đóng |
| #58 | human-gate → done | advanced | Done | PR #121 người merge vào staging (f5f37ae), landing verified |
| #59 | build → qa → review | advanced | Done | PR #129 merged vào staging (17a23af), landing verified |
| #74 | build → qa → review | advanced | Done | PR #130 merged vào staging (58ca331), landing verified; nit AddBlock lỗi chỉ in stderr tới V33 |
| #60 | build → qa → review | advanced | Done | PR #131 merged vào staging (7c70e4f), landing verified; nit R1 engine.rs:630 nuốt lỗi file revision hỏng |
| #80 | build → qa → review | human-gate | Blocked | PR #132 review sạch (R1 should-fix, R2 nit không chặn); merge gate exit 7: 1545 > 1500 dòng; 🙋 chờ người merge hoặc comment done |
| #61 | build → qa → review | advanced | Done | PR #133 merged vào staging (a896a0e), landing verified |
| #63 | build | blocked | Blocked | PR #135 (draft): V10 đạt 7/7 nhưng test khóa v6_06 (v6_history.rs:206-210) undo add-block khi job đang xếp hàng, trái V10-06 (phải từ chối); bot không sửa test khóa; ❓ chờ người quyết (thêm engine.step() trước undo trong test cần duyệt lại bước 7) |
| #67 | build → qa → review | advanced | Done | PR #134 merged vào staging (e1ae7eb), landing verified; 2 nit không chặn |
| #62 | build → qa → review | halted | Review/Ready | wave 19 halt: agent đọc `api rate_limit --jq` chuỗi thường (không phải JSON) nên helper coi là bằng chứng thiếu, không phải sự cố GitHub; đã `--resume --kind quota` bằng đọc đúng; chạy lại wave 20 |
| #88 | build → qa | halted | QA | cùng halt; QA v1 đạt 4/4 AC, đã đẩy d8ecbb4; còn đăng comment [qa], chuyển QA → Review, dọn worktree issue-88-qa |
| #62 | review | advanced | Done | PR #137 merged vào staging (a3295ab), landing verified |
| #88 | qa → review | advanced | Done | PR #136 merged vào staging (686fde6), landing verified |
| #104 | build → qa → review | advanced | Done | PR #138 merged vào staging (fd8a39c), landing verified; Verification miss không chặn: luồng đóng cửa sổ chưa thử ở cửa sổ thật |
| #80 | human-gate → done | advanced | Done | PR #132 người merge vào staging (e443235), landing verified |
| #63 | build → qa → review | advanced | Done | PR #135 đã merge vào staging (4e98401) trước khi review chạy (sau khi chủ dự án duyệt sửa v6_06, v8_03); review sạch, fmt/clippy/test xanh |
| #84 | build → qa | bounced | Ready | PR #139 QA v1 fail: V28-03 (log đầy 500 dòng, đang đọc phía trên bị trôi chữ) và bug Medium (sau step tab hiện '1 job đang chạy' vì engine phát Finished trước q.complete); loop:rebuild-1; test v9_reload_qa flaky một lần, 5 lần chạy lại đạt |
| #84 | build → qa → review | advanced | Done | PR #140 (vòng 2) merged vào staging (c02afb9), landing verified; R1 Bug nhẹ, R2 bằng chứng cuộn mô phỏng DOM chưa thử trên WebView2 |
| #75 | preflight | blocked | Blocked | trùng `canvas/draw.rs`, `state.rs`, `main.rs` với PR #139 (⏳ blocked-by: 84); tự mở khi #84 đóng |
| #75 | build → qa → review | advanced | Done | PR #143 merged vào staging (d147215), landing verified; R1-R3 không chặn, chạy WebView2 thật để bước 9 |
| #82 | build → qa | bounced | Ready | PR #142 QA v1 fail V27-03: ô số có chữ dở (`1e`, `-`) + Enter ghi `null` vào config không báo lỗi (settle_ms null bị engine.rs:389 đọc thành 0); 5 AC còn lại đạt; loop:rebuild-1 |
| #82 | build → qa → review | halted | Review | wave 25 halt (lần 4): agent review của #76 gọi `pr view 144 --json reviewThreads` (trường không hợp lệ, lặp lại nguyên nhân wave 12); đã `--resume`; PR #142 xung đột staging (app.css, canvas/draw.rs, inspector.rs) nên cần loop:rebase |
| #76 | build → qa → review | halted | Review | cùng halt do chính lane review gọi `reviewThreads`; PR #144 (draft); review chạy lại wave 26 |
| #90 | preflight | blocked | Blocked | trùng chỗ sửa `draw.rs`, `main.rs`, `strings.rs`, `app.css` với PR #142 (⏳ blocked-by: 82); tự mở khi #82 đóng |
| #76 | review | advanced | Done | PR #144 merged vào staging (7d8eafc), landing verified; R1 lý do dây trùng còn tiếng Anh (draw.rs:603), R2 chỉ kiểm bằng đọc code |
| #82 | review | bounced | Ready | PR #142 xung đột staging (draw.rs, app.css); code khớp 6/6 AC, fmt/clippy/test xanh; loop:rebuild-2 (rebase) |
| #82 | build → qa → review | human-gate | Blocked | PR #142 rebase xong, review vòng 2 sạch (R1 đã sửa; R2, R3 không chặn); merge gate exit 7: 3958 > 1500 dòng, trong đó 3271 dòng là log chứng cứ QA (`docs/super-board/runs/issue-82-qa-v1..v3`), code thật khoảng 690; 🙋 chờ người merge hoặc comment done |
| #78 | preflight | blocked | Blocked | trùng `main.rs`, `inspector.rs`, `strings.rs`, `app.css` với PR #142 (⏳ blocked-by: 82); tự mở khi #82 đóng |
| #100 | build → qa → review | bounced | Ready | PR #147 review R1 blocker: Editor giữ lại bị cũ khi đổi tên ở sidebar ghi lại workflow.json, Ctrl+Z hoặc sửa tiếp hoàn nguyên đổi tên; R2 nhãn nút góc bị xuống dòng ở 1000x640; test V36 xanh; loop:rebuild |
| #86 | build → qa → review | advanced | Done | PR #146 merged vào staging (8f1e914), landing verified |
| #82 | human-gate → done | advanced | Done | PR #142 người merge vào staging, landing verified |
| #100 | build → qa | bounced | Ready | PR #147 QA v2 fail: ở cửa sổ 1000x640 nút Undo (draw.rs:1030) bị bảng khối che ở cả hai theme, V36-01/R2 fail; V36-02..04, R1 và 336 test xanh; loop:rebuild-2 |
| #90 | build → qa → review | advanced | Done | PR #148 merged vào staging (3e76cfb), landing verified; 3 should-fix không chặn (thiếu test callback công tắc, tương phản công tắc tắt 1.16:1 dark / 1.45:1 light, đọc lại đĩa mỗi lần cập nhật UI) |
| #100 | build → qa → review | advanced | Done | PR #149 merged vào staging (9d22d7b), landing verified |
| #92 | build → qa → review | bounced | Ready | PR #150 review sạch (5/5 AC) nhưng merge gate exit 5: xung đột `crates/ahw-app/assets/app.css` với staging; loop:rebase; R1 bấm đúp tạo job trùng, R2 im lặng khi không có host (không chặn) |
| #92 | build → qa → review | human-gate | Blocked | PR #150 rebase xong, review sạch (R1, R2 đã sửa, V32-01..05 khớp); merge gate exit 7: 1759 > 1500 dòng (phần lớn là log chứng cứ QA); 🙋 chờ người merge hoặc comment done |
| #77 | build → qa | bounced | Ready | PR #151 QA v1 fail: gợi ý nối dây (draw.rs:1430) nằm dưới nút Undo/Redo/Fit ở 1000x640, cả hai theme, không đọc được; 3/4 AC đạt; loop:rebuild-1 |
| #77 | build → qa → review | human-gate | Blocked | PR #151 review sạch (4/4 AC; R1 Delete khi đang nối dây bằng phím còn trạng thái nối, R2 thiếu test lùi ở bước cổng vào không chặn); merge gate exit 7: 2569 > 1500 dòng; 🙋 chờ người merge hoặc comment done |
| #94 | build → qa → review | bounced | Ready | PR #152 review R1 Bug: main.rs:217 đọc cả log job cho mỗi sự kiện engine trước khi lọc BlockPaused (O(N^2)); V33-01..06 khớp, fmt/clippy/test xanh; loop:rebuild |
| #94 | human-gate → done | advanced | Done | PR #152 người merge vào staging (09d9c59), landing verified |
| #78 | build → qa → review | halted | Review | wave 33 halt: cổng merge PR #153 bị GitHub từ chối vì xung đột sau khi #152 merge; PR còn mở; chủ dự án cho phép lưu trữ halt; cần rebase rồi review lại |
| #78 | review | advanced | Done | PR #153 đã merge vào staging (35f46f2), landing verified; R1 handler click chưa test, R2 aria-pressed kèm nhãn đổi (không chặn) |
| #77 | review | bounced | Ready | PR #151 xung đột staging ở canvas/draw.rs sau khi #153 vào; V24-01..04 khớp, xanh; size 2569 > 1500 sẽ vẫn cần người; loop:rebase |
| #92 | review | human-gate | Blocked | PR #150 review vòng 3 sạch (head 0ac83de); merge gate exit 7: 1759 > 1500 dòng; done cũ gắn vào f77e3cd nên cần done mới; 🙋 chờ người |
| #77 | build → qa → review | bounced | Ready | PR #151 review vòng 3 @ 92acdf1: V24-01..04 khớp, xanh nhưng R1 (Delete không hủy nối dây bằng phím), R2 (thiếu test phím Prev ở bước cổng vào), R3 (class .ring thừa trong app.css) chưa sửa; loop:rebuild-2; size 2569 > 1500 vẫn cần người |
| #77 | build → qa → review | human-gate | Blocked | PR #151 @ 1f26c95 review sạch (4 finding đã sửa); merge gate exit 7: 2699 > 1500 dòng; 🙋 chờ người merge hoặc comment done |
| 106 | review | human-gate (1811 > 1500) | PR #154 @ a08c07e |
| 155 | review | advanced | Done | PR #159 merge vào staging (f358d04) |
| 157 | preflight | blocked | Blocked | chờ #155 (cùng sửa canvas/draw.rs) |
| 157 | review | advanced | Done | PR #160 merge vào staging (f5516ba) |
| 156 | qa | bounced | Ready | PR #162 QA v1 fail AC3 ở 375px: hai thanh w-56 che trang Cài đặt; loop:rebuild-1 |
| 156 | review | bounced | Ready | PR #162 review vòng 1: R1 tạo/nhập từ thanh trái vẫn ở trang Cài đặt; R2, R3 nit; loop:rebuild-2 |
| 156 | review | human-gate | Blocked | PR #162 sạch (R1 đã sửa); cổng merge exit 7: 2822 > 1500 dòng (~2200 là log/ảnh QA); chờ người |
| 156 | review | advanced | Done | PR #162 merge vào staging (2b69b71) sau duyệt của chủ dự án |
| 164 | qa | bounced | Ready | PR #165 QA v1: AC1, AC2 qua; menu + thiếu max-h/overflow-y-auto, 25 workflow không với tới (AC3, AC4); loop:rebuild-1 |
| 164 | review | advanced | Done | PR #165 merge vào staging (f77913f); R1 menu + thiếu role="menu", R2 test đọc mã nguồn (không chặn) |
| 170 | build | blocked | Blocked | đổi BLOCK_WIDTH 160 → 228 làm đỏ test khóa v19_09 (tidy) và v19_07 (fit); không sửa test khóa, hỏi chủ dự án; chưa có PR |
| 170 | build → qa → review | advanced | Done | PR #181 merge vào staging (be99aa0) qua cổng; chỉ sửa số liệu v19_07, v19_09 (PO phương án A); PO còn phải duyệt ảnh K8 |
| 174 | build | blocked | Blocked | PR #185 (draft) có W-01..W-10 xanh; 1 test khóa G2 đỏ: v20_03 (đường dây bắt đầu bằng M..C); không sửa, hỏi PO |
| 174 | build → qa → review | advanced | Done | PR #185 merge vào staging (2dd03a4); chỉ sửa 1 dòng assert v20_03 (PO duyệt); R1 dây cách 1-2 px trông như chạm, R2 chưa chạy tay app (không chặn) |
| 190 | build | blocked | Blocked | code + P-01..P-08 xanh, đã đẩy nhánh, chưa PR; 3 test khóa G2 đỏ: v39_01, v39_02 (a11y), v30_03 (run) vì cột bảng khối cố định bị bỏ; hỏi PO; chưa chụp ảnh b5 |
| 190 | build | blocked | Blocked | builder từ chối sửa 3 test khóa (v39_01, v39_02, v30_03): lời cho phép PO chỉ có trong thân issue/comment, không trong chat của builder; chưa PR |
| 190 | build → qa → review | advanced | Done | PR #195 merge vào staging (a3bee1b); 3 test khóa sửa đúng phạm vi PO (d426e6a); review không finding; cleanup hook của cổng xóa worktree ahworkflow-v3 và nhánh v3 không liên quan |
| 196 | review | bounced | Ready | PR #197 review vòng 1: R1 nút "Chạy luồng" bị tắt vẫn trông bật khi rê chuột (hover:opacity-90 đè opacity-50, run.rs:176); loop:rebuild |
| 196 | review | human-gate | Blocked | PR #197 sạch (R1 đã sửa, 445 test xanh, 4/4 AC); cổng merge exit 7: 3363 > 1500 dòng; chờ người merge hoặc comment done |
| 196 | review | merged | Done | PR #197 gộp tay (PO ủy quyền), fc0aa1c nằm trong origin/staging; 4/4 AC, 445 test xanh |
| 205 | qa → review | merged | Done | halt 2 lần do lệnh đọc PR review comment sai (đã sửa ở #229); PR #207 gộp c85c232, 488 test xanh, 1 finding đã sửa |
| 210 | build → qa → review | merged | Done | PR #236 (G4 T1) sạch, CI xanh, A-00 9/9, truth-check 88/100; PR vượt cap 1500 dòng (1670) nên chờ người, người gộp 9a7788b |
| 212 | build → qa → review | merged | Done | PR #241 gộp 53aa372 (T3 openai) |
| 213 | build → qa → review | merged | Done | PR #245 (T4 anthropic) bị PO gộp 7bc4af1 trước khi QA xong; QA và review chạy trên staging, xanh, 1 nit R1 không chặn |
| 216 | build → qa → review | merged | Done | PR #246 gộp 567dd6c qua cổng merge (T6 giới hạn song song, Retry-After); A-07, A-08 xanh; 3 nit R1-R3 không chặn |
| 215 | build → qa → review | merged | Done | halt 404 contents/ (sửa ở #248); PR #250 (T5 cli) vượt cap 1500 dòng (2076, khoảng 1700 là log QA) nên chờ người, người gộp 770adec; 3 nit R1-R3 không chặn |
| 217 | build → qa → review | merged | Done | halt 404 REST search/code (sửa ở #252); PR #254 (T7 redact) vượt cap 1500 dòng (1937, 1725 là log QA) nên chờ người, người gộp 508a165 |
| 220 | build → qa → review | merged | Done | PR #257 (T10 vòng tác nhân) gộp 28126e9 qua cổng merge; 2 nit R1 (cancel-race trước khi công cụ đầu chạy), R2 (slot max_parallel) không chặn |
| 221 | build → qa → review | merged | Done | PR #258 (T11 chi phí) vượt cap 1500 dòng (1618, 1124 là log QA) nên chờ người; người gộp 5d1eaff |
| 225 | build → qa → review | bounced | Ready | PR #262 (T15 tab Model và Chi phí) sạch, 617 test xanh, nhưng cổng merge exit 5: xung đột app.css với staging; gắn loop:rebase |
| 225 | rebase lượt 1 | bounced | Ready | staging đi tiếp (T16 #261) trong lúc QA và Review nên app.css lại xung đột; rebase lượt 2 sau khi máy 2 xong #223, #226 |
| 225 | build → qa → review | merged | Done | halt do gh project item-list thiếu đối số (sửa ở #263); PR #262 +3375 dòng, người gộp 89f0006; lượt Review chưa chạy |
| 227 | build → qa → review | merged | Done | PR #264 (T17 CSS, chuỗi, bàn phím, ảnh) gộp d5f9a79 qua cổng merge; 1 nit R1 (A-26 bỏ sót tabindex từ 3 trở lên) không chặn |
| 267 | build → qa → review | merged | Done | bug G4 F1 (ai.ping chưa có provider); lượt 1 dừng ở preflight vì lane không tìm thấy Python thật và nhầm file halt đã lưu, lượt 2 halt vì gh pr checks thoát mã 8 (sửa ở #269); PR #268 (+926 dòng) gộp b823b88 qua cổng merge; 1 Verification miss không chặn: chưa test phần nối provide_ping ở main.rs |
| 276 | build → qa → review | merged | Done | PR #285 (G5a T3 kho khóa) gộp 68a10bb; PO cho sửa test khóa t15_02 chỉ ở chỗ đặt `AHW_SECRETS=memory` cho tiến trình con |
| 279 | build → qa → review | merged | Done | PR #317 (G5a T4) gộp 04a151e; Review dừng vì test khóa `a18_cli_bin.rs` chạm Credential Manager thật, PO cho thêm đúng một dòng `AHW_SECRETS=memory` vào `Home::ahw`; thẻ bị planner bỏ qua cho tới khi thả bằng `blocked-by: 276` |
| 280 | build → qa | merged | Done | PR #320 (G5a T5 nhật ký thao tác) phiên điều phối gộp df989c8; lượt Review của wave bị bỏ |
| 281 | build → qa → review | merged | Done | PR #326 (G5a T6) gộp 878ef5f; PO cho sửa 2 test khóa e05 và v34_05 (thêm trang thứ 5 "Nhật ký thao tác") |
| 298 | build → qa → review | merged | Done | PR #339 (G5c F3) vượt cap 1500 dòng (2288, phần lớn là `gate.log` và ảnh QA) nên chờ người; người gộp bd9d015; PO cho sửa 4 test khóa (v12_settings, draw, a11y) |
| 292 | build → qa → review | merged | Done | PR #342 (G5b P4) gộp 8de58da qua cổng merge |
| 293 | build → qa → review | merged | Done | PR #345 (G5b P6) gộp 445408a; 3 phát hiện không chặn: Esc trên thẻ xác nhận ở Cài đặt (đã lập #348), lệnh bị ngắt giữa từ ở 359 px, prop `epoch` thừa |
| 306 | review | merged | Done | halt do `gh pr checks` thoát mã 8 khi CI còn chạy (lưu halt, chép helper từ staging, chạy lại Review theo PO); PR #349 (G5d1 D5) đã được người gộp f10dcf5 trước khi qua cổng; 2 nit test không chặn |
| 283 | build → qa → review | merged | Done | PR #353 (G5a T9, chỉ test và tài liệu) gộp 62e523c qua cổng merge; 3 phát hiện không chặn; chạy tay với khóa thật và ảnh app thật còn chờ PO (ghi ở `converge.md`) |
| 334 | build → qa → review | merged | Done | PR #362 (G5d2 M5) lần đầu bị cổng merge exit 5 (xung đột `tools.rs` với D6, D9), gắn loop:rebase; sau rebase gộp b1558a8 |
| 335 | build → qa → review | merged | Done | PR #368 (G5d2 M6 hồ chat) gộp ee995df qua cổng merge; 4 phát hiện không chặn R1 đến R4 |
| 336 | build → qa → review | merged | Done | PR #370 (G5d2 M7) gộp 3a1dd19 qua cổng merge; 2 phát hiện không chặn (R1 độ phủ test, R2 nhánh che khóa lặp) |
| 337 | build → qa | bounced | Ready | PR #371 (G5d2 M8) QA v1 fail ở 375 x 700: hàng Gửi/Dừng tràn hộp Trợ lý 53 px; loop:rebuild-1; QA v2 fail: dải 20% cắt nút Gộp và Bỏ nháp; loop:rebuild-2 |
| 337 | review | blocked | Blocked | review R1 Bug: tên cuộc chat lấy 40 ký tự đầu của tin đầu không qua Redactor nên khóa API lọt ra giao diện (`assistant.rs:398`); thẻ chạm rebuild_cap; PO đồng ý thêm một vòng (rebuild 3) |
| 337 | build → qa → review | merged | Done | PR #371 sạch sau vòng 3 (R1 đã sửa); cổng merge exit 7: 1530 > 1500 dòng; người gộp 50bff0a; R2 (chưa chạy app thật), R3, R4 không chặn |
| 338 | build → qa → review | bounced | Ready | PR #372 (G5d2 M9) review vòng 1: R1 `ahw assistant chats` lộ tiền tố khóa vì cắt 60 ký tự trước khi che, R2 một `draft.json` hỏng làm dừng cả danh sách, R3 thiếu test AD-38; loop:rebuild-1 |
| 338 | build → qa → review | merged | Done | PR #372 gộp 0ecf36f qua cổng merge sau vòng sửa 1; cả 3 phát hiện đã sửa |
| 374 | build → qa → review | merged | Done | bug bảng Nhật ký thao tác hẹp ở 1000 px; PR #375 (+64/−11) gộp 7ffd794 qua cổng merge; CI lần đầu đỏ do test chập chờn `qa_lowering_concurrency_applies_to_new_takes`, chạy lại xanh; 2 phát hiện không chặn (R1 Verification miss, R2 Gap) |
| 275 | máy 2 | merged | Done | PR #284 (G5a T1 múi giờ và định dạng ngày) gộp a0eda4c vào staging, 248 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 277 | máy 2 | merged | Done | PR #286 (G5a T7 lưu giữ và dọn dữ liệu) gộp 4905d47 vào staging, 739 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 278 | máy 2 | merged | Done | PR #318 (G5a T2 trang Ngôn ngữ và định dạng) gộp 0c2fefa vào staging, 377 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 282 | máy 2 | merged | Done | PR #340 (G5a T8 trang Lưu trữ và lưu giữ; nhãn trang đổi ở PR #341 (82d4bbc)) gộp f059222 vào staging, 575 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 288 | máy 2 | merged | Done | PR #311 (G5b P1 manifest mở rộng) gộp 3e00662 vào staging, 365 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 289 | máy 2 | merged | Done | PR #313 (G5b P2 PluginManager) gộp ad8756f vào staging, 433 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 290 | máy 2 | merged | Done | PR #316 (G5b P3 cài từ thư mục và zip, gỡ) gộp 403b05b vào staging, 818 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 291 | máy 2 | merged | Done | PR #315 (G5b P5 chạy tab plugin) gộp e9ade3a vào staging, 438 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 296 | máy 2 | merged | Done | PR #312 (G5c F1 files.rs danh sách thư mục an toàn) gộp 71949e1 vào staging, 325 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 297 | máy 2 | merged | Done | PR #314 (G5c F2 xem nhanh file) gộp 5f382b1 vào staging, 468 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 302 | máy 2 | merged | Done | PR #319 (G5d1 D1 nền Trợ lý) gộp 81f989c vào staging, 840 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 303 | máy 2 | merged | Done | PR #325 (G5d1 D2 bảng công cụ và mức quyền) gộp 79aa7d8 vào staging, 1102 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 304 | máy 2 | merged | Done | PR #327 (G5d1 D3 vòng tác nhân) gộp 27dbbdc vào staging, 832 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 305 | máy 2 | merged | Done | PR #328 (G5d1 D4 xác nhận trước khi làm) gộp abbf541 vào staging, 642 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 307 | máy 2 | merged | Done | PR #359 (G5d1 D6 công cụ plugin) gộp 3719890 vào staging, 302 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 308 | máy 2 | merged | Done | PR #357 (G5d1 D8 trang Trợ lý AI trong Cài đặt) gộp f68a451 vào staging, 546 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
| 309 | máy 2 | merged | Done | PR #355 (G5d1 D7 bong bóng nổi và hộp chat) gộp 308b41b vào staging, 1671 dòng đổi (vượt cap 1500 dòng); ghi từ hồ sơ PR, không có báo cáo từng lane |
| 310 | máy 2 | merged | Done | PR #361 (G5d1 D9 ahw assistant, chi phí chat, soát truy cập) gộp 54e227e vào staging, 380 dòng đổi; ghi từ hồ sơ PR, không có báo cáo từng lane |
