//! Every user-facing string lives here so a second language can be added in one place.

/// (key, Vietnamese text). Keys are unique and values are never empty (see tests).
pub const STRINGS: &[(&str, &str)] = &[
    ("app.title", "AHWorkflow"),
    ("app.subtitle", "Harness · Workflow · Plugin"),
    ("bell.label", "Thông báo"),
    ("bell.unread", "chưa đọc"),
    ("bell.read_all", "Đánh dấu đã đọc"),
    ("bell.empty", "Chưa có thông báo"),
    ("bell.plugin", "Plugin không nạp được"),
    ("nav.label", "Điều hướng chính"),
    ("nav.workflow", "Workflow"),
    ("nav.collapse", "Thu gọn"),
    ("nav.expand", "Mở rộng"),
    ("workspace.empty", "Chưa mở workflow nào"),
    ("workflow.list.label", "Danh sách workflow"),
    ("tabs.label", "Workflow đang mở"),
    ("tab.close", "Đóng tab"),
    ("tab.add", "Thêm workflow"),
    ("tab.more", "Tùy chọn tab"),
    ("empty.title", "Chưa có workflow nào"),
    ("empty.create", "Tạo workflow"),
    ("empty.import", "Nhập từ thư mục"),
    ("error.title", "Không mở được workflow"),
    ("error.reason", "Lý do"),
    ("error.path", "Đường dẫn"),
    ("error.open_folder", "Mở thư mục"),
    ("list.create", "Tạo workflow"),
    ("list.import", "Nhập từ thư mục"),
    ("list.rename", "Đổi tên"),
    ("list.delete", "Xóa"),
    ("create.title", "Tạo workflow"),
    ("create.ok", "Tạo"),
    ("rename.title", "Đổi tên workflow"),
    ("rename.ok", "Đổi tên"),
    ("delete.title", "Xóa workflow"),
    ("delete.ok", "Xóa"),
    ("delete.question", "Xóa workflow"),
    (
        "delete.to_trash",
        "? Cả thư mục (hàng đợi, dữ liệu job) sẽ được chuyển vào Thùng rác.",
    ),
    (
        "delete.locked",
        "Không xóa được: workflow đang chạy hoặc đang được mở ở nơi khác.",
    ),
    ("dialog.cancel", "Hủy"),
    ("name.label", "Tên workflow"),
    ("name.empty", "Tên không được để trống."),
    ("name.forbidden", "Tên không được chứa ký tự"),
    ("op.failed", "Không thực hiện được"),
    ("import.title", "Chọn thư mục có workflow.json"),
    ("import.renamed", "Tên đã có, workflow được nhập với tên"),
    ("notice.close", "Đóng thông báo"),
    ("settings.title", "Cài đặt"),
    ("settings.back", "Quay lại Workflow"),
    ("settings.pages", "Trang cài đặt"),
    ("settings.appearance", "Giao diện"),
    ("settings.storage", "Lưu trữ"),
    ("settings.undo", "Hoàn tác"),
    ("settings.theme", "Sáng tối"),
    ("theme.dark", "Tối"),
    ("theme.light", "Sáng"),
    ("settings.accent", "Màu nhấn"),
    ("accent.blue", "Xanh dương"),
    ("accent.teal", "Xanh ngọc"),
    ("accent.indigo", "Chàm"),
    ("accent.purple", "Tím"),
    ("accent.pink", "Hồng"),
    ("settings.grid", "Hiện lưới canvas"),
    ("storage.data_dir", "Thư mục dữ liệu"),
    ("storage.open", "Mở thư mục"),
    ("canvas.label", "Canvas workflow"),
    ("canvas.fit", "Vừa khung"),
    ("canvas.title", "Bảng lắp ráp Workflow"),
    ("canvas.count", "{blocks} khối · {wires} dây nối"),
    (
        "canvas.hint",
        "Kéo từ cổng ra sang cổng vào để nối dây · Cuộn chuột để phóng to, thu nhỏ",
    ),
    ("canvas.toolbar", "Công cụ canvas"),
    ("canvas.zoom_out", "Thu nhỏ sơ đồ"),
    ("canvas.zoom_in", "Phóng to sơ đồ"),
    ("canvas.zoom_reset", "Đặt về 100%"),
    ("canvas.add", "+ Thêm khối"),
    ("wire.label", "Dây"),
    ("wire.draft", "Dây đang nối"),
    ("wire.tools", "Dây đang chọn"),
    ("wire.delete", "Xóa dây"),
    ("wire.color_default", "Màu mặc định"),
    ("wire.color_amber", "Vàng"),
    ("wire.color_red", "Đỏ"),
    ("wire.type_mismatch", "{from} không nối được vào {to}."),
    ("wire.cycle", "dây này tạo vòng qua các khối {blocks}."),
    (
        "wire.key_from",
        "Cổng ra {port}. Mũi tên hoặc Tab để đổi, Enter để bắt đầu nối, Esc để hủy.",
    ),
    (
        "wire.key_to",
        "Nối {from} tới {to}. Mũi tên hoặc Tab để đổi cổng vào, Enter để nối, Esc để hủy.",
    ),
    (
        "wire.key_none",
        "{from} không có cổng vào nào hợp lệ. Esc để hủy.",
    ),
    ("type.text", "chữ"),
    ("type.json", "JSON"),
    ("type.file", "file"),
    ("type.image", "ảnh"),
    ("type.folder", "thư mục"),
    ("kind.manual_input", "Đầu vào"),
    ("kind.folder_watch", "Theo dõi thư mục"),
    ("kind.process", "Xử lý"),
    ("kind.if", "Rẽ nhánh"),
    ("kind.split", "Tách"),
    ("kind.merge", "Gộp"),
    ("kind.write_files", "Ghi file"),
    ("palette.label", "Bảng khối"),
    ("palette.title", "Thêm khối"),
    ("palette.close", "Đóng"),
    ("palette.input", "Đầu vào"),
    ("palette.tool", "Chạy Tool"),
    ("palette.flow", "Điều phối"),
    ("palette.output", "Đầu ra"),
    ("palette.approval", "Duyệt tay"),
    ("kind.approval", "Duyệt tay"),
    ("palette.ai", "Phòng AI"),
    ("kind.ai", "Phòng AI"),
    ("approval.label", "Chờ duyệt"),
    (
        "approval.hidden",
        "job cũ hơn không hiện ở đây; dùng ahw pending để xem đủ",
    ),
    ("approval.none", "Không có job nào đang chờ duyệt"),
    ("approval.since", "tới lúc"),
    ("approval.data", "Dữ liệu"),
    ("approval.approve", "Duyệt"),
    ("approval.reject", "Từ chối"),
    ("approval.reason", "Lý do từ chối (không bắt buộc)"),
    ("approval.cancel", "Hủy job"),
    ("approval.confirm_cancel", "Bấm lại để hủy job này"),
    ("approval.error", "Không làm được:"),
    ("approval.no_run", "Chưa có engine của workflow này"),
    ("approval.open", "Mở thư mục"),
    ("palette.plugin_error", "Không nạp được plugin:"),
    ("canvas.add_error", "Không thêm được khối:"),
    ("canvas.rename_error", "Không đổi được tên khối:"),
    ("canvas.move_error", "Không di chuyển được khối:"),
    ("canvas.remove_error", "Không xóa được khối:"),
    ("canvas.connect_error", "Không nối được dây:"),
    ("canvas.disconnect_error", "Không gỡ được dây:"),
    ("canvas.color_error", "Không đổi được màu dây:"),
    (
        "canvas.jobs_pending",
        "khối {blocks} còn {jobs} job chưa xong. Chờ job chạy xong rồi xóa.",
    ),
    ("inspector.delete", "Xóa khối"),
    ("inspector.label", "Chi tiết khối"),
    ("inspector.activity", "Hoạt động khối"),
    (
        "inspector.empty",
        "Chọn một khối trên canvas để xem chi tiết",
    ),
    ("inspector.title", "Tên hiển thị"),
    ("inspector.description", "Mô tả"),
    ("inspector.no_description", "Chưa có mô tả"),
    ("inspector.kind", "Loại"),
    ("inspector.id", "Mã"),
    ("inspector.resize", "Kéo để đổi độ rộng Inspector"),
    ("inspector.tabs", "Các tab của Inspector"),
    ("inspector.tab_info", "Thông tin"),
    ("inspector.tab_status", "Trạng thái"),
    ("status.state", "Trạng thái khối"),
    ("status.running", "Đang hoạt động"),
    ("status.paused_error", "Tạm dừng vì lỗi"),
    ("status.paused_manual", "Tạm dừng do bạn tắt"),
    ("status.reason", "Lý do dừng:"),
    ("status.queue", "Hàng đợi"),
    ("status.waiting", "job chờ"),
    ("status.inflight", "job đang chạy"),
    ("status.head", "Job đầu hàng đợi:"),
    ("status.jobs", "Job của luồng"),
    ("status.no_jobs", "Chưa có job nào"),
    ("status.more", "Tải thêm"),
    ("status.log", "Nhật ký sự kiện"),
    ("status.no_log", "Chưa có sự kiện nào"),
    ("status.ev_queued", "vào hàng đợi"),
    ("status.ev_started", "bắt đầu chạy"),
    ("status.ev_finished", "chạy xong"),
    ("status.ev_paused", "tạm dừng vì lỗi:"),
    ("status.ev_cancelled", "đã hủy"),
    ("status.tool_run", "Lần chạy công cụ gần nhất"),
    (
        "status.cut",
        "Đầu ra dài, đã cắt; toàn văn ở run.log trong thư mục job",
    ),
    ("status.ev_awaiting", "chờ duyệt"),
    ("status.ev_approved", "đã duyệt"),
    ("status.ev_rejected", "đã từ chối"),
    ("status.ev_tool_run", "chạy công cụ:"),
    ("status.ev_exit", "mã thoát"),
    ("status.ev_changed", "luồng được sửa, bản"),
    ("status.open_folder", "Mở thư mục"),
    ("status.resume", "Chạy tiếp từ đây"),
    ("block.switch", "Bật hoặc tắt khối"),
    ("block.off", "Tắt"),
    ("block.switch_error", "Không bật tắt được khối:"),
    ("status.read_error", "Không đọc được trạng thái khối:"),
    ("job.title", "Chi tiết job"),
    ("job.passed", "Đã qua:"),
    ("job.none_passed", "chưa qua khối nào"),
    ("job.at", "Đang ở:"),
    ("job.no_waiting", "Không còn khối nào chờ job này"),
    ("job.children", "Job con"),
    ("job.no_data", "Không có dữ liệu"),
    ("canvas.config_error", "Không lưu được cấu hình khối:"),
    ("canvas.undo", "Hoàn tác"),
    ("canvas.redo", "Làm lại"),
    ("canvas.undo_error", "Không hoàn tác được:"),
    ("canvas.redo_error", "Không làm lại được:"),
    ("canvas.tidy", "Xếp gọn"),
    ("canvas.tidy_error", "Không xếp gọn được:"),
    ("canvas.hide_inspector", "Ẩn hoạt động"),
    ("canvas.show_inspector", "Hiện hoạt động"),
    ("config.title", "Cấu hình"),
    ("config.required", "Bắt buộc nhập"),
    ("config.not_number", "Nhập một số"),
    ("config.bad_expr", "Biểu thức sai cú pháp"),
    ("config.bad_value", "Giá trị không hợp lệ"),
    ("config.pick", "Chọn"),
    ("config.pick_dir", "Chọn thư mục"),
    ("config.pick_file", "Chọn file"),
    ("run.label", "Điều khiển chạy"),
    ("run.run", "Chạy luồng"),
    ("run.stop", "Dừng"),
    ("run.step", "Qua 1 nhịp"),
    (
        "run.step_note",
        "Chỉ qua 1 nhịp được khi engine đã dừng. Bấm Dừng trước.",
    ),
    ("run.error", "Không chạy được:"),
    ("engine.stopped", "Đã dừng"),
    ("engine.running", "Đang chạy"),
    ("engine.stopping", "Đang dừng..."),
    ("engine.elsewhere", "Đang chạy ở nơi khác"),
    ("engine.failed", "Engine dừng vì lỗi"),
    ("manual.label", "Tạo job"),
    ("manual.text", "Nội dung"),
    ("manual.drop", "Thả file vào đây"),
    ("manual.pick", "Chọn file"),
    ("manual.clear", "Bỏ file"),
    ("manual.create", "Tạo"),
    ("manual.created", "Đã tạo job:"),
    ("manual.error", "Không tạo được job:"),
    ("manual.missing", "File không còn tồn tại:"),
    ("manual.no_run", "chưa có phiên chạy nào"),
    ("watch.path", "Đang theo dõi:"),
    ("watch.none", "Chưa chọn thư mục theo dõi"),
];

/// Looks a string up by key. A missing key returns the key itself so the bug is visible on screen.
pub fn t(key: &'static str) -> &'static str {
    STRINGS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(key, |(_, v)| *v)
}

/// Vietnamese label of a block type; a type without one (a plugin) shows its own name.
pub fn kind_label(kind: &str) -> String {
    label("kind", kind)
}

/// Vietnamese name of a port type; a plugin type shows its own name.
pub fn type_label(ty: &str) -> String {
    label("type", ty)
}

fn label(prefix: &str, name: &str) -> String {
    let key = format!("{prefix}.{name}");
    STRINGS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or_else(|| name.to_owned(), |(_, v)| (*v).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn v15_01_keys_are_unique_and_values_not_empty() {
        let mut seen = HashSet::new();
        for (key, value) in STRINGS {
            assert!(!key.is_empty(), "empty key");
            assert!(seen.insert(*key), "duplicate key {key}");
            assert!(!value.trim().is_empty(), "empty value for {key}");
        }
    }

    #[test]
    fn v15_01_lookup_returns_value_or_key() {
        assert_eq!(t("nav.workflow"), "Workflow");
        assert_eq!(t("no.such.key"), "no.such.key");
    }
}
