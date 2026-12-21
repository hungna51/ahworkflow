//! FL-G10-30: no assistant tool reads or writes the file open rules (spec item 28).

use ahw_core::assistant::tools::builtin_levels;

#[test]
fn fl_g10_30_no_assistant_tool_touches_file_open_rules() {
    for (name, description, _) in builtin_levels() {
        let text = format!("{name} {description}").to_lowercase();
        assert!(
            !text.contains("file_open_rules") && !text.contains("open rule"),
            "{name}"
        );
    }
    let source = include_str!("../src/assistant/tools.rs");
    assert!(!source.contains("file_open_rules"));
    assert!(!source.contains("FileOpenRule"));
}
