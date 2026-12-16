//! G10 FL-G10-03: `file_open_rules` round-trips and tolerates malformed entries without losing
//! other settings or valid rules.

use std::fs;
use std::process::Command;

use ahw_core::assistant::tools::Tools;
use ahw_core::context::Context;
use ahw_core::settings::{FileOpenRule, Settings, SettingsStore, Theme, load_settings};

#[test]
fn fl_g10_03_rules_round_trip_and_tolerate_malformed_entries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");

    // 1. Round-trip via SettingsStore.
    let (store, err) = SettingsStore::open(&path);
    assert!(err.is_none());
    let s = Settings {
        file_open_rules: vec![FileOpenRule {
            ext: "dxf".into(),
            program: r"C:\Tools\cad.exe".into(),
        }],
        ..Settings::default()
    };
    store.save(s.clone()).unwrap();
    let (reopened, err2) = SettingsStore::open(&path);
    assert!(err2.is_none());
    assert_eq!(reopened.get().file_open_rules, s.file_open_rules);

    // 2. Non-array `file_open_rules` keeps valid `theme` and `accent` and emits stderr warning.
    let non_array = dir.path().join("non_array.json");
    fs::write(
        &non_array,
        r##"{"theme":"light","accent":"#123456","file_open_rules":"bad"}"##,
    )
    .unwrap();
    let (store_non_arr, open_err) = SettingsStore::open(&non_array);
    assert!(open_err.is_none(), "non-array rules must not fail load");
    let got = store_non_arr.get();
    assert_eq!(got.theme, Theme::Light);
    assert_eq!(got.accent, "#123456");
    assert!(got.file_open_rules.is_empty());

    // 3. Array mixing invalid rule (`ext: "a/b"`), missing field, and one valid rule.
    let mixed = dir.path().join("mixed.json");
    fs::write(
        &mixed,
        r##"{
            "theme": "light",
            "accent": "#123456",
            "file_open_rules": [
                {"ext": "a/b", "program": "C:\\cad.exe"},
                {"ext": "txt"},
                {"ext": ".DXF", "program": "C:\\Tools\\cad.exe"}
            ]
        }"##,
    )
    .unwrap();
    let loaded = load_settings(&mixed).expect("malformed rule entries must not fail load");
    assert_eq!(loaded.theme, Theme::Light);
    assert_eq!(loaded.accent, "#123456");
    assert_eq!(
        loaded.file_open_rules,
        vec![FileOpenRule {
            ext: "dxf".into(),
            program: r"C:\Tools\cad.exe".into(),
        }]
    );

    // 4. Verify stderr warning is written when ignoring broken entries.
    let exe = std::env::current_exe().unwrap();
    for probe in [&non_array, &mixed] {
        let out = Command::new(&exe)
            .args(["fl_g10_03_stderr_probe", "--exact", "--nocapture"])
            .env("AHW_G10_STDERR_PATH", probe)
            .output()
            .unwrap();
        assert!(out.status.success(), "{:?}", out);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("file_open_rules"),
            "expected stderr warning mentioning file_open_rules for {}: {stderr}",
            probe.display()
        );
    }
}

#[test]
fn fl_g10_03_stderr_probe() {
    let Ok(path) = std::env::var("AHW_G10_STDERR_PATH") else {
        return;
    };
    let (store, err) = SettingsStore::open(path);
    assert!(err.is_none());
    let _ = store.get();
}

#[test]
fn fl_g10_30_assistant_tools_cannot_read_or_edit_file_open_rules() {
    let dir = tempfile::tempdir().unwrap();
    let host = std::sync::Arc::new(MockToolHost);
    let tools = Tools::new(Context::default(), dir.path(), host);
    for info in tools.specs() {
        let name = info.spec.name.to_ascii_lowercase();
        let desc = info.spec.description.to_ascii_lowercase();
        let schema = info.spec.input_schema.to_string().to_ascii_lowercase();
        assert!(
            !name.contains("open_rule")
                && !name.contains("file_open")
                && !desc.contains("file_open_rules")
                && !schema.contains("file_open_rules")
                && !schema.contains("luật mở"),
            "assistant tool must not expose file_open_rules: {:?}",
            info.spec.name
        );
    }
}

struct MockToolHost;

impl ahw_core::assistant::tools::Host for MockToolHost {
    fn engine(&self, w: &str) -> Result<std::sync::Arc<ahw_core::host::Host>, String> {
        Err(w.to_owned())
    }
    fn open_workflow(&self, w: &str) -> Result<(), String> {
        Err(w.to_owned())
    }
}
