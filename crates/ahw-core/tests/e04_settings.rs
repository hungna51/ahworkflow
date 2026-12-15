//! G5a T1: new settings fields keep old files readable (E-04).

use std::fs;

use ahw_core::format::DateFormat;
use ahw_core::settings::{LengthUnit, Settings, SettingsStore, load_settings};

#[test]
fn e04_old_file_reads_with_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, r#"{"theme":"light","accent":"blue","grid":false}"#).unwrap();
    let s = load_settings(&path).unwrap();
    assert_eq!(s.utc_offset_min, None);
    assert_eq!(s.date_format, DateFormat::Dmy);
    assert_eq!(s.length_unit, LengthUnit::Mm);
    assert_eq!(s.retention_days, None);
    assert!(!s.grid);
}

#[test]
fn e04_new_fields_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (store, _) = SettingsStore::open(&path);
    let want = Settings {
        utc_offset_min: Some(420),
        date_format: DateFormat::Ymd,
        length_unit: LengthUnit::In,
        retention_days: Some(30),
        ..Settings::default()
    };
    store.save(want.clone()).unwrap();
    assert_eq!(load_settings(&path).unwrap(), want);
}

#[test]
fn e04_broken_file_keeps_old_behaviour() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, "{ not json").unwrap();
    assert!(load_settings(&path).is_err());
    let (store, err) = SettingsStore::open(&path);
    assert!(err.is_some());
    assert_eq!(store.get(), Settings::default());
}
