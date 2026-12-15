//! V12: app settings and per-workflow view state
//! (`docs/specs/G2-canvas/tests.md`, V12).

use std::fs;
use std::io::{self, Write};

use ahw_core::settings::{
    DEFAULT_ACCENT, Settings, SettingsError, SettingsStore, Theme, View, WindowState,
    load_settings, load_view, save_view,
};

#[test]
fn v12_01_missing_file_reads_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let s = load_settings(&path).unwrap();
    assert_eq!(s.theme, Theme::Dark);
    assert_eq!(s.accent, DEFAULT_ACCENT);
    assert!(s.grid);
    let (store, err) = SettingsStore::open(&path);
    assert!(err.is_none());
    assert_eq!(store.get(), Settings::default());
    assert!(!path.exists(), "reading must not create the file");
}

#[test]
fn v12_02_failed_write_keeps_old_file_and_value() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (store, _) = SettingsStore::open(&path);
    let old = Settings {
        theme: Theme::Light,
        ..Settings::default()
    };
    store.save(old.clone()).unwrap();
    let before = fs::read(&path).unwrap();

    let new = Settings {
        grid: false,
        ..old.clone()
    };
    let err = store
        .save_with(new, |f, bytes| {
            f.write_all(&bytes[..bytes.len() / 2])?;
            Err(io::Error::other("disk gone"))
        })
        .unwrap_err();
    assert_eq!(err.to_string(), "disk gone");
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(load_settings(&path).unwrap(), old);
    assert_eq!(store.get(), old);
    let leftovers: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(leftovers.len(), 1, "temp file removed");
}

#[test]
fn v12_03_broken_file_gives_defaults_and_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, b"{ not json").unwrap();
    assert!(matches!(
        load_settings(&path),
        Err(SettingsError::Parse { .. })
    ));
    let (store, err) = SettingsStore::open(&path);
    let err = err.expect("broken file must be reported");
    assert!(err.to_string().contains("settings.json"), "{err}");
    assert_eq!(store.get(), Settings::default());

    fs::write(&path, br#"{"theme": 7}"#).unwrap();
    let (store, err) = SettingsStore::open(&path);
    assert!(err.is_some());
    assert_eq!(store.get(), Settings::default());
}

#[test]
fn v12_04_watchers_get_every_write() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = SettingsStore::open(dir.path().join("settings.json"));
    let mut main = store.subscribe();
    let mut other = store.subscribe();
    for accent in ["green", "purple"] {
        let s = Settings {
            accent: accent.into(),
            ..store.get()
        };
        store.save(s).unwrap();
        for rx in [&mut main, &mut other] {
            assert!(rx.has_changed().unwrap());
            assert_eq!(rx.borrow_and_update().accent, accent);
        }
    }
    let failed = store.save_with(Settings::default(), |_, _| Err(io::Error::other("x")));
    assert!(failed.is_err());
    assert!(
        !main.has_changed().unwrap(),
        "failed write is not broadcast"
    );
}

#[test]
fn v12_05_view_round_trip_without_revision() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    for wf in [&a, &b] {
        fs::create_dir_all(wf).unwrap();
        fs::write(wf.join("workflow.json"), br#"{"schema_version":1}"#).unwrap();
    }
    assert_eq!(load_view(&a).unwrap(), View::default());

    let va = View {
        pan_x: -120.5,
        pan_y: 40.0,
        zoom: 1.5,
        ..View::default()
    };
    let vb = View {
        pan_x: 3.0,
        pan_y: -7.25,
        zoom: 0.5,
        ..View::default()
    };
    save_view(&a, &va).unwrap();
    save_view(&b, &vb).unwrap();
    assert_eq!(load_view(&a).unwrap(), va);
    assert_eq!(load_view(&b).unwrap(), vb);
    assert!(a.join("state").join("view.json").is_file());
    for wf in [&a, &b] {
        assert_eq!(
            fs::read(wf.join("workflow.json")).unwrap(),
            br#"{"schema_version":1}"#
        );
        assert!(!wf.join("state").join("revisions").exists());
    }
}

#[test]
fn v12_06_window_and_tabs_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (store, _) = SettingsStore::open(&path);
    let s = Settings {
        window: Some(WindowState {
            x: -1600,
            y: 24,
            width: 1280,
            height: 800,
        }),
        open_tabs: vec!["1-chain".into(), "đơn hàng".into()],
        ..Settings::default()
    };
    store.save(s.clone()).unwrap();
    assert_eq!(load_settings(&path).unwrap(), s);
    let (reopened, err) = SettingsStore::open(&path);
    assert!(err.is_none());
    assert_eq!(reopened.get(), s);
}

#[test]
fn v12_07_zoom_out_of_range_is_clamped() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    fs::create_dir_all(&state).unwrap();
    for (raw, want) in [
        ("0.01", 0.25),
        ("9", 3.0),
        ("-2", 0.25),
        ("0.25", 0.25),
        ("3", 3.0),
    ] {
        fs::write(
            state.join("view.json"),
            format!(r#"{{"pan_x":1,"pan_y":2,"zoom":{raw}}}"#),
        )
        .unwrap();
        let v = load_view(dir.path()).unwrap();
        assert_eq!(v.zoom, want, "zoom {raw}");
        assert_eq!((v.pan_x, v.pan_y), (1.0, 2.0));
    }
}
