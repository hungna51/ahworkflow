# AHWorkflow: Tài Liệu Đặc Tả Chi Tiết Phần Mềm

**AHWorkflow** là nền tảng desktop điều phối luồng công việc AI (AI Workflow Orchestrator) kết hợp quản lý đơn hàng gia công cơ khí/kim loại tấm, tích hợp hệ sinh thái Plugin mở rộng, khung duyệt tệp đa tab kiểu IDE và hỗ trợ chạy đồng thời cả **LLM API** lẫn **AI CLI Agent** (`Claude Code CLI`, `Antigravity CLI`).

- **Bản xem trước giao diện (Interactive Prototype):** [ohta_teams_rust_preview.html](../prototype/ohta_teams_rust_preview.html)
- **Bộ nhận diện biểu tượng (Fluid-Flow Icon):** [ahworkflow_icon.svg](../../assets/ahworkflow_icon.svg), [ahworkflow_icon.png](../../assets/ahworkflow_icon.png), [ahworkflow_icon.ico](../../assets/ahworkflow_icon.ico)

---

## 1. Tổng Quan Kiến Trúc & Bố Cục Giao Diện

Giao diện được thiết kế theo phong cách tối giản, tương phản dịu mắt (lấy cảm hứng từ DeepSeek Harness), hỗ trợ **Chế độ Tối (Dark Mode)** mặc định và **Chế độ Sáng (Light Mode)**.

### 1.1. Bảng Màu Chủ Đạo (Dark Theme)
| Thành phần | Mã màu | Vai trò |
|---|---|---|
| Nền vùng làm việc chính (`--bg`) | `#151517` | Canvas sơ đồ luồng, vùng nội dung chính |
| Nền thanh bên & khung phụ (`--sidebar`, `--surface`) | `#1B1B1C` | Thanh điều hướng trái, thẻ chức năng, khung Files |
| Chữ chính (`--text`) | `#F3F4F6` | Tiêu đề, nhãn quan trọng |
| Chữ phụ (`--text-muted`) | `#9A9DA3` | Mô tả, phím tắt, thông số phụ |
| Màu nhấn (`--accent-c`) | `#7AAAFF` | Tab đang chọn, đường nối, nút hành động chính (tùy chỉnh được trong Cài đặt) |

### 1.2. Cấu Trúc 4 Vùng Màn Hình
```mermaid
flowchart LR
  subgraph Top["Thanh tiêu đề trên cùng (Top Header)"]
    H1["Logo AHWorkflow"]
    H2["Nút Thông báo (Badge số chưa đọc)"]
    H3["Nút Mở/Ẩn khung Files (Tô đặc khi mở)"]
  end

  subgraph Body["Khung làm việc chính"]
    L["Thanh điều hướng trái (Left Rail)<br/>Đơn hàng · Workflow · Plugin<br/>Menu người dùng & Nút thu gọn"]
    M["Vùng làm việc trung tâm (Main Content)<br/>Workflow / Đơn hàng / Plugin / Cài đặt"]
    R["Khung Files bên phải (Right Dock)<br/>Đa tab · Split View · Zoom toàn màn · Start Screen"]
  end

  F["Trợ lý AI nổi (Floating Assistant)<br/>Kéo thả vị trí tự do · Hội thoại nhanh"]
```

### 1.3. Thanh Điều Hướng Trái (Left Rail)
- **Các mục chính:**
  - `Đơn hàng`: Quản lý danh sách đơn hàng OHTA và kho đơn hoàn thành.
  - `Workflow`: Bảng lắp ráp sơ đồ luồng AI, phân bổ Model & chi phí, quản lý khối/luồng.
  - `Plugin`: Kho cài đặt và tạo Plugin mở rộng.
  - Các tab Plugin được ghim (`nav_tab`): tự động xuất hiện thêm trên thanh điều hướng khi người dùng ghim (ví dụ: *Thử nhanh 1 bản vẽ*, *Mẫu vẽ DXF*).
- **Khu vực người dùng góc dưới trái:**
  - Hiển thị ảnh đại diện và tên người dùng, bấm vào mở menu nổi gồm: **Settings (`Ctrl + ,`)**, **Feedback**, **Sign out**.
  - **Nút Thu gọn / Mở rộng (`#btn-collapse-rail`)**: dùng icon bảng bên trái đồng bộ với nút Files ở góc trên phải; khi đang mở rộng dải bên trái của icon được **tô đặc**, khi thu gọn chỉ còn viền mảnh và thu hẹp thanh điều hướng còn dạng icon (`w-14`).

---

## 2. Hệ Thống Workflow Dạng Nút (Node-Based Orchestrator)

Đây là phân hệ trung tâm của AHWorkflow, cho phép người dùng thiết kế, nối dây, mô phỏng và vận hành nhiều quy trình tự động hóa song song dưới dạng **tab trình duyệt** (có thể tạo thêm luồng mới bằng nút `+`).

### 2.1. Thanh Tiêu Đề Luồng & Sub-tabs
- Hiển thị tên luồng đang chọn, icon luồng và **dòng mô tả luồng riêng bên dưới** để không bị cắt cụt nội dung.
- Nút điều khiển nhanh: **Chạy luồng** (mô phỏng chạy liên tục theo nhịp) và **Qua 1 nhịp** (chạy từng bước để kiểm tra dữ liệu).
- 3 tab con trong mỗi Workflow:
  1. **Sơ đồ luồng**: Canvas kéo thả + Inspector bên phải.
  2. **Model & Chi phí**: Quản lý API/CLI Model, gán nhiều khối cho 1 API và ước tính chi phí.
  3. **Quản lý**: Quản lý danh sách khối, màu sắc dây nối luồng và Prompt điều phối tổng.

### 2.2. 6 Loại Phòng / Khối Chức Năng (`ROOM_TYPES`)
Mỗi khối trong sơ đồ thuộc một trong 6 loại chuẩn hóa, trao đổi dữ liệu qua gói thống nhất `{ data, files }`:

| Loại phòng | Nhãn | Màu nhận diện | Chức năng chi tiết |
|---|---|---|---|
| **Đầu vào / Trigger** | `ĐẦU VÀO` | `#22c55e` | Kích hoạt luồng thủ công, theo lịch Cron, theo dõi thư mục hoặc hàng đợi đơn hàng. |
| **Phòng AI Agent** | `PHÒNG AI` | `#7aaaff` | Chọn Model AI hoặc CLI Agent, gắn Prompt và bộ Tool/Skill để AI tự suy luận và gọi công cụ. |
| **Phòng Chạy Tool** | `PHÒNG TOOL` | `#f59e0b` | Thực thi trực tiếp script/CLI/Python/CAD/HTTP cố định với tham số ánh xạ `{{in.data}}`, `{{in.files}}`. |
| **Phòng Điều phối** | `ĐIỀU PHỐI` | `#a855f7` | Rẽ nhánh điều kiện (`If / Switch`), chia lô chạy song song (`Loop`) hoặc gom nhánh (`Merge`). |
| **Chờ người duyệt** | `DUYỆT TAY` | `#ec4899` | Human-in-the-Loop: tạm dừng luồng theo Run ID để kỹ sư xem trước, chỉnh sửa và bấm Duyệt / Yêu cầu sửa. |
| **Đầu ra / Thông báo** | `ĐẦU RA` | `#06b6d4` | Xuất tệp kết quả, ghi cơ sở dữ liệu/Sheet hoặc gửi báo cáo qua Teams/Email/Webhook. |

### 2.3. Tương Tác Trên Canvas Sơ Đồ Luồng
- **Kéo thả tự do**: di chuyển vị trí khối, pan nền canvas, phóng to / thu nhỏ (`-`, `100%`, `+`) và tự động căn vừa khung (`•••`).
- **Nối dây & Gỡ dây**: kéo từ cổng ra (Output Port) của khối này sang cổng vào (Input Port) của khối khác; hỗ trợ chọn dây nối, đổi màu phân biệt từng luồng dữ liệu, hoặc ngắt kết nối.
- **Bật / Tắt nhanh từng khối**: mỗi thẻ khối có công tắc gạt ngay trên góc để tạm bỏ qua khối khi chạy thử mà không cần xóa dây.
- **Cấu hình khối chi tiết (`#modal-node-control`)**:
  - Sửa tên khối, mô tả nhiệm vụ, chọn nhanh **Model / Bộ xử lý** từ danh sách `aiModels` (bao gồm cả API và CLI).
  - Chọn mức độ kiểm tra chất lượng (**M1 → M5**).
  - Thêm/xóa cổng vào (`ins`) và cổng ra (`outs`), chọn các Tool được cấp quyền cho khối, cấu hình số lần thử lại (`retry`).
- **Khung Inspector (Cột chi tiết bên phải Canvas)**:
  - Có thanh kéo đổi độ rộng linh hoạt.
  - Hiển thị tóm tắt nhiệm vụ khối, danh sách luồng vào/ra và **Terminal / Nhật ký thực thi** theo thời gian thực.

---

## 3. Phân Bổ Đa Model AI, API & CLI Agent (`Model & Chi phí`)

### 3.1. Quản Lý Nguồn Thực Thi (API & CLI)
Hỗ trợ đa dạng nhà cung cấp và chế độ thực thi:
- **LLM API:** `Google Gemini`, `DeepSeek`, `OpenAI`, `Anthropic`, `Local / Ollama`, `Custom API`.
- **AI CLI Agent (chạy trực tiếp qua dòng lệnh):**
  - **Claude Code CLI (`claude -p`)**: chạy tác vụ dạng agent qua `claude -p --output-format json --allowedTools "..."`.
  - **Antigravity CLI (`agy run`)**: chạy tác vụ tự động qua `agy run --headless --tools "..."`.

### 3.2. Mô Hình Phân Bổ 1 API → Nhiều Khối & Chạy Song Song
- **Thêm Model / Mode mới (`+ Thêm Model / API`)**: cho phép người dùng tự khai báo Tên chế độ, Nhà cung cấp, Model ID, API Key / Endpoint và đơn giá tham chiếu (`$/1M token`).
- **Gán linh hoạt (1 API đảm nhiệm nhiều khối)**:
  - Mỗi thẻ API hiển thị số lượng khối đang phụ trách và danh sách toàn bộ khối xử lý trong Workflow hiện tại.
  - Người dùng bấm trực tiếp vào từng thẻ khối để gán/chuyển sang API đó, hoặc bấm **Gán tất cả khối AI** để một API đảm nhiệm toàn bộ.
  - Mọi thay đổi đồng bộ tức thì lên thẻ khối trên sơ đồ luồng, cấu hình khối và lệnh chạy trong Inspector Terminal.
- **Khả năng chạy đồng thời (Concurrency)**:
  - Một API có thể xử lý nhiều khối chạy song song cùng lúc (khi các khối nằm ở nhánh độc lập hoặc chạy nhiều đơn cùng lúc), phụ thuộc vào giới hạn tốc độ (RPM/TPM) của nhà cung cấp.
  - Với các khối nối tiếp nhau, hệ thống giữ thứ tự tuần tự và tái sử dụng chung cấu hình API đó.

### 3.3. Ước Tính Chi Phí Vận Hành
- Cho phép nhập giả định **Số đơn / tháng** và **Số chi tiết / đơn**.
- Tự động tính **Tổng chi tiết / tháng**, **Chi phí API ước tính** theo hệ số mức kiểm tra **M1..M5** đang áp dụng.

---

## 4. Khung Files Đa Tab Kiểu DeepSeek (Right Dock)

Khung làm việc bên phải giúp tra cứu thư mục, xem nhanh dữ liệu, mở Terminal hoặc trình duyệt ngay cạnh sơ đồ Workflow.

### 4.1. Các Chế Độ Hiển Thị
- **Nút Mở / Ẩn ở góc trên cùng (`#btn-toggle-tree`)**: sử dụng icon bảng bên phải; khi khung đang mở, dải bên phải được **tô đặc**, khi ẩn chỉ còn viền mảnh.
- **Kéo đổi độ rộng (`#right-drawer-resizer`)**: kéo thả mượt mà từ 280px đến 760px.
- **Chia đôi khung (Split View `#rd-btn-split`)**: hiển thị đồng thời cây thư mục bên trái và nội dung xem trước tệp bên phải.
- **Phóng to toàn vùng làm việc (`#rd-btn-max`)**: mở rộng khung Files chiếm trọn khu vực trung tâm (tạm ẩn `#main-content`, giữ nguyên thanh điều hướng trái và thanh tiêu đề) để làm việc tập trung như trình quản lý tệp toàn màn hình.

### 4.2. Xem Nhanh Tệp & Đa Tab
- Mở nhiều tab cùng lúc (`Files`, tệp `.md`, `.json`, `.csv`, `.ps1`, `Terminal`, `Browser`, `Trợ lý AI`), có nút `+` mở nhanh các tệp quan trọng.
- **Chế độ xem thông minh**:
  - `.md`: chuyển đổi giữa chế độ đọc Markdown định dạng đẹp và chế độ Mã nguồn.
  - `.csv`: hiển thị dạng bảng dữ liệu trực quan.
  - `.json` / code: hiển thị font monospace dễ đọc.
- Hỗ trợ chuyển thư mục gốc (`VIRTUAL_FS`), tìm kiếm tệp theo tên và làm mới danh sách.

### 4.3. Màn Hình Khởi Đầu (`Start Screen`) Khi Đóng Hết Tab
Khi người dùng đóng hết các tab trong khung phải, khung không tự biến mất mà chuyển sang màn hình **Start** với 4 lựa chọn trung tâm:
1. **Workspace files (`Ctrl + P`)**: mở lại cây thư mục dự án.
2. **New terminal (`Ctrl + \``)**: mở tab Terminal PowerShell ngay trong khung.
3. **Browser (`Ctrl + T`)**: mở trình duyệt xem nhanh tài liệu nội bộ.
4. **Nút `+` (Thêm tab / công cụ)**: xổ danh sách chọn nhanh để người dùng tự thêm tệp dữ liệu hoặc Trợ lý điều phối AI vào khung.

---

## 5. Quản Lý Đơn Hàng (`Đơn hàng`)

- **2 tab kiểu trình duyệt:** `Đơn OHTA` (đơn đang xử lý) và `Kho hoàn thành` (đơn lưu trữ / tham khảo).
- **Bộ lọc & tìm kiếm nhanh:** tìm theo mã đơn, tên khách hàng, người phụ trách; nút lọc nhanh **Chỉ đơn của tôi**.
- **Trạng thái rõ ràng:** hỗ trợ đầy đủ trạng thái tải dữ liệu (loading), lỗi kết nối (error) và danh sách trống (empty state).
- **Tích hợp Plugin hành động (`order_action`)**: tự động hiển thị thêm các nút công cụ gắn vào màn hình đơn hàng (ví dụ: *Xuất nhanh Excel đơn*).

---

## 6. Hệ Sinh Thái Plugin Mở Rộng (`Plugin`)

Thiết kế theo kiến trúc "ổ cắm mở rộng" với **4 phạm vi gắn kết (`PLUGIN_SCOPES`)**:

| Phạm vi (`scope`) | Vị trí xuất hiện | Ví dụ có sẵn trong `TOOL_REGISTRY` |
|---|---|---|
| `workflow` | Cấp quyền cho Phòng AI / Phòng Tool trong sơ đồ | `CLI / PowerShell`, `Python Runner`, `File & Thư mục`, `HTTP / REST API`, `MCP Server`, `OHTA Teams & Lists`, `ZWCAD / AutoCAD`, `Trình duyệt tự động` |
| `order_action` | Nút hành động trên thanh công cụ Đơn hàng | `Xuất nhanh Excel đơn` |
| `nav_tab` | Tab giao diện riêng có thể ghim lên thanh bên trái | `Thử nhanh 1 bản vẽ` (`view-quick-lab`), `Mẫu vẽ DXF` (`view-templates`) |
| `app_hook` | Tác vụ chạy ngầm theo sự kiện hệ thống | `Đồng bộ nền Lists` (`on_startup`) |

- **Quản lý theo Nhóm công việc (`JOB_GROUPS`)**: *Công việc Đơn hàng*, *Công cụ DXF*, *Tự động hóa & AI*, *Hệ thống & Mạng*.
- **Tạo Plugin tùy ý (`#modal-new-plugin`)**: cho phép người dùng tự định nghĩa tên, phạm vi, nhóm công việc, lệnh thực thi (`cmd`) và bật/tắt hoặc ghim trực tiếp.

---

## 7. Trợ Lý Điều Phối Nổi (Floating AI Assistant)

- **Nút nổi (`#assistant-fab`) & Khung chat (`#assistant-panel`)**:
  - Có thể **kéo thả tự do** tới bất kỳ vị trí nào trên màn hình và tự lưu vị trí vào `localStorage`.
  - Hỗ trợ bật/tắt hoàn toàn trong mục Cài đặt chung.
  - Hiển thị model đang dùng (hỗ trợ cả LLM API và `Claude Code CLI` / `Antigravity CLI`) và ngôn ngữ phản hồi (Việt / Nhật / Song ngữ).

---

## 8. Cài Đặt Chung (`Settings` · `Ctrl + ,`)

Chia thành 4 nhóm cấu hình rõ ràng:
1. **Giao diện & Hiển thị**: chuyển Dark/Light Mode, chọn màu nhấn (`Accent Color`), bật/tắt lưới CAD trên canvas, thu gọn thanh điều hướng trái.
2. **Ngôn ngữ & Định dạng**: ngôn ngữ giao diện, ngôn ngữ phản hồi AI (Việt / Nhật / Song ngữ), đơn vị kỹ thuật (`mm` / `inch`).
3. **Trợ lý điều phối AI**: bật/tắt trợ lý nổi, chọn Model Trợ lý mặc định (gồm `DeepSeek V4.1`, `gemini-decision-1`, `Claude Sonnet`, `Claude Code CLI`, `Antigravity CLI`, `Local Model`), cấu hình API URL và API Key (có nút hiện/ẩn khóa).
4. **Quản lý File & Lưu trữ**: đường dẫn thư mục làm việc, thư mục Plugin, thư mục lịch sử chạy (`Runs`) và thời gian lưu giữ nhật ký.

---

## 9. Chuẩn Hiệu Năng & Khả Năng Truy Cập (Accessibility)

- **CSS tĩnh biên dịch sẵn (`<style id="tw-static">`)**: không phụ thuộc CDN Tailwind lúc chạy, mở nhanh và hoạt động hoàn toàn ngoại tuyến (offline-ready).
- **Hỗ trợ điều hướng bàn phím đầy đủ**:
  - Di chuyển giữa các tab (`role="tablist"`) bằng phím `ArrowLeft`, `ArrowRight`, `Home`, `End`.
  - Bẫy tiêu điểm (`manageDialog` focus-trap) cho tất cả hộp thoại modal (`modal-new-wf`, `modal-new-plugin`, `modal-node-control`, `mobile-nav-backdrop`) và đóng nhanh bằng `Esc`.
- **Tương thích màn hình cảm ứng**: tự động mở rộng vùng bấm tối thiểu trên thiết bị cảm ứng (`@media (pointer: coarse)`), kèm menu điều hướng dạng ngăn kéo cho màn hình nhỏ.
