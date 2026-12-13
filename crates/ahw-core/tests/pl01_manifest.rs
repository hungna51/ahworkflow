//! G5b P1: the extended `plugin.toml` (PL-01) and per-plugin errors (PL-02).
//! See `docs/specs/G5-khung-plugin-tro-ly/g5b-tests.md`.

use std::fs;
use std::path::Path;

use ahw_core::context::Context;
use ahw_core::plugin::{self, SettingKind};
use ahw_core::registry;

fn write(dir: &Path, name: &str, toml: &str) {
    let d = dir.join(name);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("plugin.toml"), toml).unwrap();
}

const FULL: &str = r#"
[plugin]
title = "Đơn mẫu"
version = "0.1.0"
description = "Dữ liệu đơn giả"

[[block]]
kind = "don_mau"
command = ["python", "khoi.py"]
outputs = [{ name = "rows", type = "json" }]

[[tool]]
name = "doc_don"
description = "Đọc một đơn"
command = ["python", "cong_cu.py"]

[[setting]]
key = "ten"
label = "Tên"
kind = "text"
default = "x"

[[setting]]
key = "so_dong"
label = "Số dòng"
kind = "number"
default = 10
min = 1
max = 100
description = "Số đơn hiện"

[[setting]]
key = "bat"
label = "Bật"
kind = "bool"
default = true

[[setting]]
key = "che_do"
label = "Chế độ"
kind = "choice"
choices = ["nhanh", "day-du"]
default = "nhanh"

[[setting]]
key = "thu_muc"
label = "Thư mục"
kind = "dir"

[[setting]]
key = "khoa"
label = "Khóa"
kind = "secret"

[[tab]]
name = "don"
title = "Đơn hàng"
command = ["python", "tab_don.py"]
"#;

#[test]
fn pl01_reads_plugin_settings_and_tabs() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "don-mau", FULL);
    let ctx = Context::new();
    let loaded = plugin::load_info(&ctx, &dir.path().join("don-mau")).unwrap();
    let info = &loaded.info;
    assert_eq!(info.id, "don-mau");
    assert_eq!(
        (info.title.as_str(), info.version.as_str()),
        ("Đơn mẫu", "0.1.0")
    );
    assert_eq!(info.description, "Dữ liệu đơn giả");
    assert_eq!(info.blocks, ["don_mau"]);
    assert_eq!(info.tools, ["doc_don"]);
    assert_eq!(
        registry::kinds(&ctx)
            .iter()
            .filter(|k| *k == "don_mau")
            .count(),
        1
    );

    let kinds: Vec<_> = info.settings.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        [
            SettingKind::Text,
            SettingKind::Number,
            SettingKind::Bool,
            SettingKind::Choice,
            SettingKind::Dir,
            SettingKind::Secret
        ]
    );
    let n = &info.settings[1];
    assert_eq!((n.key.as_str(), n.label.as_str()), ("so_dong", "Số dòng"));
    assert_eq!((n.min, n.max), (Some(1.0), Some(100.0)));
    assert_eq!(n.default, Some(serde_json::json!(10)));
    assert_eq!(info.settings[3].choices, ["nhanh", "day-du"]);
    assert_eq!(info.tabs.len(), 1);
    assert_eq!(info.tabs[0].name, "don");
    assert_eq!(info.tabs[0].title, "Đơn hàng");
    assert_eq!(info.tabs[0].command, ["python", "tab_don.py"]);
}

#[test]
fn pl01_old_plugin_loads_as_before() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "cu",
        r#"
[[block]]
kind = "cu_khoi"
command = ["x"]

[[tool]]
name = "cu_tool"
description = "d"
command = ["x"]
"#,
    );
    let ctx = Context::new();
    let loaded = plugin::load_info(&ctx, &dir.path().join("cu")).unwrap();
    // No `[plugin]`: the folder name stands in for the title.
    assert_eq!(loaded.info.title, "cu");
    assert_eq!(loaded.info.version, "");
    assert_eq!(loaded.info.blocks, ["cu_khoi"]);
    assert_eq!(loaded.info.tools, ["cu_tool"]);
    assert!(loaded.info.settings.is_empty() && loaded.info.tabs.is_empty());
    assert_eq!(loaded.regs.len(), 2);
}

#[test]
fn pl02_one_bad_plugin_does_not_stop_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let block = |kind: &str| format!("[[block]]\nkind = \"{kind}\"\ncommand = [\"x\"]\n");
    write(dir.path(), "a", &block("ka"));
    write(dir.path(), "b", "[[block]]\nkind = \n");
    write(dir.path(), "c", &block("ka"));
    write(dir.path(), "d", &block("kd"));
    let ctx = Context::new();

    let report = plugin::load_all(&ctx, dir.path()).unwrap();
    let ids: Vec<_> = report.loaded.iter().map(|l| l.info.id.as_str()).collect();
    assert_eq!(ids, ["a", "d"]);
    let kinds = registry::kinds(&ctx);
    assert!(kinds.contains(&"ka".to_owned()) && kinds.contains(&"kd".to_owned()));

    assert_eq!(report.failed.len(), 2);
    let (who, err) = &report.failed[0];
    assert_eq!(who, "b");
    let text = err.to_string();
    assert!(
        text.contains("plugin.toml") && text.contains("line"),
        "{text}"
    );
    let (who, err) = &report.failed[1];
    assert_eq!(who, "c");
    assert!(err.to_string().contains("ka"), "{err}");
}

#[test]
fn pl02_load_dir_still_stops_at_the_first_error() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a", "[[block]]\nkind = \n");
    write(
        dir.path(),
        "b",
        "[[block]]\nkind = \"kb\"\ncommand = [\"x\"]\n",
    );
    let ctx = Context::new();
    assert!(plugin::load_dir(&ctx, dir.path()).is_err());
    assert!(!registry::kinds(&ctx).contains(&"kb".to_owned()));
}
