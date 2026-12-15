//! G6 U-08: the update fields in `settings.json` keep old files readable.

use std::fs;

use ahw_core::settings::{Settings, SettingsStore, load_settings};

#[test]
fn u08_old_file_reads_with_update_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, r#"{"theme":"light","accent":"blue","grid":false}"#).unwrap();
    let s = load_settings(&path).unwrap();
    assert!(s.auto_check_updates);
    assert_eq!(s.last_notified_version, None);
    assert_eq!(s.last_run_version, None);
    assert!(!s.grid);
}

#[test]
fn u08_update_fields_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (store, _) = SettingsStore::open(&path);
    let want = Settings {
        auto_check_updates: false,
        last_notified_version: Some("0.1.1".into()),
        last_run_version: Some("0.1.0".into()),
        ..Settings::default()
    };
    store.save(want.clone()).unwrap();
    assert_eq!(load_settings(&path).unwrap(), want);
}

#[test]
fn u08_broken_file_keeps_old_behaviour() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, "{ not json").unwrap();
    assert!(load_settings(&path).is_err());
    let (store, err) = SettingsStore::open(&path);
    assert!(err.is_some());
    assert_eq!(store.get(), Settings::default());
    assert!(store.get().auto_check_updates);
}
