//! Every user-facing string lives here so a second language can be added in one place.

/// (key, Vietnamese text). Keys are unique and values are never empty (see tests).
pub const STRINGS: &[(&str, &str)] = &[
    ("app.title", "AHWorkflow"),
    ("bell.label", "Thông báo"),
    ("nav.label", "Điều hướng chính"),
    ("nav.workflow", "Workflow"),
    ("workspace.empty", "Chưa mở workflow nào"),
    ("workflow.list.label", "Danh sách workflow"),
    ("tabs.label", "Workflow đang mở"),
    ("tab.close", "Đóng tab"),
    ("empty.title", "Chưa có workflow nào"),
    ("empty.create", "Tạo workflow"),
    ("empty.import", "Nhập từ thư mục"),
    ("error.title", "Không mở được workflow"),
    ("error.reason", "Lý do"),
    ("error.path", "Đường dẫn"),
    ("error.open_folder", "Mở thư mục"),
    ("settings.title", "Cài đặt"),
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
];

/// Looks a string up by key. A missing key returns the key itself so the bug is visible on screen.
pub fn t(key: &'static str) -> &'static str {
    STRINGS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(key, |(_, v)| *v)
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
