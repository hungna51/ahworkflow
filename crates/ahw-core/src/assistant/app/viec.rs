//! What the user can do in the app and how the assistant does it (G22 items 37 to 39). A setting or
//! a command that is not written down here fails the tests below, so that the assistant does not
//! fall behind the app again.

/// How the assistant does something the user can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// With one of these tools.
    Tools(&'static [&'static str]),
    /// Only the user does it, and why.
    User(&'static str),
}

use By::{Tools, User};

/// By page, from the list made on 2026-12-25. Settings are in `config`, by their names.
pub const WORK: &[(&str, &str, By)] = &[
    // Điện thoại (G33)
    (
        "Điện thoại",
        "bật tắt cổng cho điện thoại, ghép máy, gỡ máy",
        User("đây là quyền vào AHWorkflow từ xa"),
    ),
    (
        "Điện thoại",
        "duyệt gửi, trả lời thẻ, mở và dừng phiên từ điện thoại",
        User("người dùng làm trên máy của họ; trợ lý có công cụ riêng trên máy tính"),
    ),
    // Workflow
    (
        "Workflow",
        "xem danh sách và nội dung sơ đồ Mô tả",
        Tools(&["diagram_list", "diagram_get"]),
    ),
    (
        "Workflow",
        "tạo, vẽ, sửa, đổi tên, xếp nhóm sơ đồ Mô tả",
        Tools(&["diagram_save"]),
    ),
    (
        "Workflow",
        "xem và lấy lại bản cũ của sơ đồ",
        Tools(&["diagram_restore"]),
    ),
    ("Workflow", "xóa sơ đồ", Tools(&["diagram_delete"])),
    (
        "Workflow",
        "xuất sơ đồ ra HTML, PNG",
        Tools(&["diagram_export"]),
    ),
    (
        "Workflow",
        "xem quy trình và các bước",
        Tools(&["process_list", "process_get"]),
    ),
    (
        "Workflow",
        "xem đơn đang chạy và chờ, tới bước nào",
        Tools(&["process_orders"]),
    ),
    (
        "Workflow",
        "bỏ đơn khỏi danh sách chờ",
        Tools(&["process_orders_drop", "order_ai"]),
    ),
    (
        "Workflow",
        "đánh dấu đơn hoàn thành rồi bỏ khỏi danh sách",
        Tools(&["order_edit", "order_ai"]),
    ),
    (
        "Workflow",
        "bỏ đơn đang có tin chờ duyệt gửi",
        User("bỏ thì tin đó bị từ chối, mà tin gửi khách và người check do người duyệt"),
    ),
    (
        "Workflow",
        "thêm, bỏ quy trình",
        Tools(&["process_add", "process_remove"]),
    ),
    (
        "Workflow",
        "sửa bước và liên kết của quy trình",
        Tools(&["process_diagram_save"]),
    ),
    (
        "Workflow",
        "đặt điều kiện, hẹn giờ, chạy thử điều kiện",
        Tools(&["process_rules", "process_try"]),
    ),
    ("Workflow", "chạy quy trình", Tools(&["process_run"])),
    (
        "Workflow",
        "tạo, sửa, lấy lại SKILL.md",
        Tools(&["skill_create", "skill_edit", "skill_restore"]),
    ),
    // Đơn
    (
        "Đơn",
        "lọc, sắp xếp, nhóm bảng đơn",
        Tools(&["orders_table"]),
    ),
    (
        "Đơn",
        "mở và đọc một đơn, chuỗi tin của đơn",
        Tools(&["order_get", "order_open"]),
    ),
    (
        "Đơn",
        "mở, xóa tệp của đơn",
        Tools(&["order_file_open", "order_file_delete"]),
    ),
    (
        "Đơn",
        "sửa cột của một hay nhiều đơn",
        Tools(&["order_edit"]),
    ),
    (
        "Đơn",
        "nhắn tin, trả lời, thả tim",
        Tools(&["order_message", "order_react"]),
    ),
    ("Đơn", "gửi check, gửi hoàn thành", Tools(&["order_send"])),
    (
        "Đơn",
        "phiên AI của đơn: xem, mở, nhắn, dừng, giữ ấm",
        Tools(&["order_ai"]),
    ),
    (
        "Đơn",
        "chế độ xem và màu theo điều kiện",
        Tools(&["order_views"]),
    ),
    ("Đơn", "nhãn", Tools(&["order_tags"])),
    ("Đơn", "luật Auto", Tools(&["auto_rules"])),
    (
        "Đơn",
        "bấm Gửi ở thẻ chờ duyệt của phiên đơn",
        User("chỗ người duyệt tin gửi khách và người check"),
    ),
    // Lịch (G28)
    (
        "Lịch",
        "xem lịch, ai nghỉ, tổng giờ, chỗ cần xem",
        Tools(&["calendar_get"]),
    ),
    (
        "Lịch",
        "tạo, sửa, giao, dời, bỏ phân, xóa việc",
        Tools(&["calendar_task"]),
    ),
    (
        "Lịch",
        "tạo, sửa, dời, xóa lịch hẹn",
        Tools(&["calendar_meeting"]),
    ),
    (
        "Lịch",
        "báo nghỉ, đổi ngày làm việc",
        Tools(&["calendar_day_off"]),
    ),
    (
        "Lịch",
        "thêm, sửa, bỏ nhân viên",
        Tools(&["calendar_people"]),
    ),
    (
        "Lịch",
        "đổi giờ làm, ngày làm trong tuần, ngày lễ",
        Tools(&["calendar_hours"]),
    ),
    // Các kho
    (
        "Các kho",
        "xem công ty, trạng thái kho, kiểm tra kho",
        Tools(&["company_list"]),
    ),
    (
        "Các kho",
        "thêm công ty, đổi tên, đổi nơi lưu kho",
        Tools(&["company_save"]),
    ),
    ("Các kho", "nhập khóa kho", Tools(&["set_key"])),
    ("Các kho", "bỏ công ty", Tools(&["company_remove"])),
    (
        "Các kho",
        "gắn danh sách đơn hoặc một đơn với công ty",
        Tools(&["company_assign"]),
    ),
    (
        "Các kho",
        "đổi công ty đang xem ở hai tab kho",
        Tools(&["company_show"]),
    ),
    // Cài đặt
    (
        "Cài đặt",
        "đọc và đổi các mục",
        Tools(&["settings_get", "settings_set"]),
    ),
    (
        "Cài đặt",
        "thêm, sửa, xóa, thử model",
        Tools(&["list_models", "model_save", "model_remove", "model_test"]),
    ),
    (
        "Cài đặt",
        "đặt, xóa khóa API và ô bí mật của plugin (người dùng gõ khóa vào thẻ)",
        Tools(&["key_status", "set_key", "delete_key"]),
    ),
    (
        "Cài đặt",
        "xem khóa API đã lưu",
        User("thông tin đăng nhập"),
    ),
    (
        "Cài đặt",
        "đăng nhập Microsoft",
        User("thông tin đăng nhập"),
    ),
    (
        "Cài đặt",
        "cài, cài đè, gỡ, bật, tắt plugin",
        Tools(&[
            "list_plugins",
            "install_plugin",
            "remove_plugin",
            "set_plugin_enabled",
        ]),
    ),
    ("Cài đặt", "dọn job cũ", Tools(&["purge"])),
    ("Cài đặt", "đọc nhật ký", Tools(&["read_log"])),
    ("Cài đặt", "hoàn tác", Tools(&["undo_change"])),
    ("Cài đặt", "tìm bản mới, tải và cài", Tools(&["app_update"])),
    // Khung app
    ("Khung app", "mở một trang", Tools(&["open_page"])),
    (
        "Khung app",
        "bảng Tệp: thêm, bỏ thư mục, mở tệp, tìm tệp",
        Tools(&["files_dock", "find_files"]),
    ),
    ("Khung app", "bỏ tệp vào Thùng rác", Tools(&["file_trash"])),
    (
        "Khung app",
        "dạy trợ lý một quy tắc, bỏ một quy tắc",
        Tools(&["rules"]),
    ),
    (
        "Khung app",
        "lịch hẹn của chat: xem, đặt, hủy",
        Tools(&["schedule"]),
    ),
    ("Khung app", "chuông thông báo", Tools(&["bell"])),
    (
        "Khung app",
        "chat của trợ lý: mới, mở, tìm, đổi tên",
        Tools(&["chats"]),
    ),
    (
        "Khung app",
        "tìm lời cũ trong mọi chat và phiên AI theo đơn, mở đúng chỗ",
        Tools(&["chat_search", "chats"]),
    ),
    (
        "Khung app",
        "trả lời thẻ xin phép và thẻ câu hỏi của trợ lý",
        User("trợ lý sẽ tự cho phép mình"),
    ),
    // Làm tới khi đạt (G31)
    ("Trợ lý", "đặt mục tiêu: hiện thẻ", Tools(&["goal_set"])),
    ("Trợ lý", "dừng mục tiêu", Tools(&["goal_stop"])),
    (
        "Trợ lý",
        "sửa thẻ mục tiêu, bấm Bắt đầu, làm tiếp sau khi mở lại AHW",
        User("trợ lý sẽ tự giao việc cho mình"),
    ),
    // Rút kinh nghiệm (G31)
    (
        "Rút kinh nghiệm",
        "xem bài học chờ duyệt",
        Tools(&["lesson_list"]),
    ),
    (
        "Rút kinh nghiệm",
        "yêu cầu rút kinh nghiệm một chat",
        Tools(&["lesson_learn"]),
    ),
    (
        "Rút kinh nghiệm",
        "nhận, sửa, bỏ bài học",
        User("quyết định trợ lý sẽ làm việc thế nào"),
    ),
    // Kho tri thức: the tools are the plugin's own.
    (
        "Kho tri thức",
        "xác nhận bằng chứng, xác nhận dòng dữ liệu, chọn một trong hai",
        User("kho cần dấu của người"),
    ),
    // Lỗi (G26): the list, the 8D sheets, the checklist and the standards are read with the
    // plugin's `xem_du_lieu`; an error, a line of a sheet and the group of an error are written
    // with its `sua_du_lieu`, as an offer a person takes.
    (
        "Kho tri thức",
        "nhận lỗi và nhận ý của phiếu 8D do AI đề nghị, ghi D1, D6, D8",
        User("kho không cho AI xác nhận, giao trách nhiệm hay đóng phiếu thay người"),
    ),
    // Kho dữ liệu: orders, plates, talk and the search for alike ones are the plugin's own tools.
    (
        "Kho dữ liệu",
        "xem bảng DuckDB, sơ đồ điểm, đường đi của vector",
        User(
            "hình để người xem; trợ lý đọc đơn, tấm, tin và dữ liệu tri thức bằng công cụ của plugin kho",
        ),
    ),
];

/// The command layer, by its functions that write the log.
pub const COMMANDS: &[(&str, By)] = &[
    ("add_model_as", Tools(&["model_save"])),
    ("update_model_as", Tools(&["model_save"])),
    ("remove_model_as", Tools(&["model_remove"])),
    ("remove_model_and_key_as", Tools(&["model_remove"])),
    ("undo_model_as", Tools(&["undo_change"])),
    ("set_key_as", Tools(&["set_key"])),
    ("delete_key_as", Tools(&["delete_key"])),
    ("reveal_key_as", User("xem khóa API: thông tin đăng nhập")),
    ("set_retention_as", Tools(&["settings_set"])),
    ("purge_as", Tools(&["purge"])),
    ("install_plugin_as", Tools(&["install_plugin"])),
    ("replace_plugin_as", Tools(&["install_plugin"])),
    ("remove_plugin_as", Tools(&["remove_plugin"])),
    ("set_plugin_enabled_as", Tools(&["set_plugin_enabled"])),
    ("set_plugin_setting_as", Tools(&["settings_set", "set_key"])),
];

/// The other functions of the command layer: no work of a user of the app.
#[cfg(test)]
const NO_WORK: &[&str] = &[
    // The parts of those above that write no log.
    "add_model",
    "update_model",
    "remove_model",
    "remove_model_and_key",
    "undo_model",
    "set_key",
    "delete_key",
    "reveal_key",
    "record_replace_error",
    // They only read.
    "list_models",
    "key_status",
    // Conversations of blocks, on the screen of old workflows that is no longer shown.
    "list_conversations",
    "delete_conversation",
];

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde::Serialize;

    use super::super::{RETIRED, config, rows};
    use super::*;
    use crate::assistant::AssistantSettings;
    use crate::assistant::tools::panel_levels;
    use crate::settings::Settings;

    fn fields(v: &impl Serialize, prefix: &str) -> BTreeSet<String> {
        let v = serde_json::to_value(v).unwrap();
        let keys = v.as_object().unwrap().keys();
        keys.map(|k| format!("{prefix}{k}")).collect()
    }

    #[test]
    fn g22_39_every_setting_is_written_down() {
        let mut there = fields(&Settings::default(), "");
        there.extend(fields(&AssistantSettings::default(), "assistant."));
        let mut known: BTreeSet<String> = (config::APP.iter().chain(config::ASSISTANT))
            .map(|k| k.0.to_owned())
            .collect();
        known.extend(config::INNER.iter().map(|k| (*k).to_owned()));
        // Not a field of these files: the orders the app takes by itself have a file of their own.
        let own = config::USER_ONLY.iter().filter(|k| k.0 != "auto_orders");
        known.extend(own.map(|k| k.0.to_owned()));
        assert_eq!(
            there, known,
            "mục cài đặt mới phải ghi vào APP, ASSISTANT, USER_ONLY hoặc INNER của config.rs"
        );
    }

    #[test]
    fn g22_39_every_command_is_written_down() {
        let source = include_str!("../../command.rs");
        let there: BTreeSet<&str> = (source.lines())
            .filter_map(|l| l.strip_prefix("pub fn ")?.split(['(', '<']).next())
            .collect();
        let known = COMMANDS.iter().map(|c| c.0).chain(NO_WORK.iter().copied());
        assert_eq!(
            there,
            known.collect(),
            "thao tác mới phải ghi vào COMMANDS, hoặc NO_WORK"
        );
    }

    #[test]
    fn g22_38_the_tools_named_are_there_and_none_is_left_out() {
        let there: BTreeSet<String> = (rows().iter().map(|r| r.name.to_owned()))
            .chain(panel_levels().into_iter().map(|t| t.0.to_owned()))
            .collect();
        let mut named = BTreeSet::new();
        for by in (WORK.iter().map(|w| w.2)).chain(COMMANDS.iter().map(|c| c.1)) {
            match by {
                Tools(names) => {
                    assert!(!names.is_empty());
                    named.extend(names.iter().map(|n| (*n).to_owned()));
                }
                User(why) => assert!(!why.is_empty()),
            }
        }
        assert!(named.iter().all(|n| !RETIRED.contains(&n.as_str())));
        assert_eq!(there, named);
    }
}
