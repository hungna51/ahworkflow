//! G6b S1 to S3 (`docs/specs/G6b-khung-files-toan-app/tests.md`): what the app-wide Files dock
//! remembers, in `files-dock.json`.

use std::fs;
use std::path::PathBuf;

use ahw_core::settings::{
    FileRef, FilesDockState, load_files_dock, load_files_dock_or_default, save_files_dock,
};

#[test]
fn g6b_s1_a_missing_file_gives_a_closed_dock_with_no_tabs_and_no_roots() {
    let dir = tempfile::tempdir().unwrap();
    let s = load_files_dock(&dir.path().join("files-dock.json")).unwrap();
    assert!(!s.open && !s.split);
    assert!(s.tabs.is_empty() && s.roots.is_empty() && s.recent.is_empty());
    assert_eq!((s.active, s.root), (None, None));
}

#[test]
fn g6b_s2_every_field_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub").join("files-dock.json");
    let file = |root: &str, rel: &str| FileRef {
        root: PathBuf::from(root),
        rel: PathBuf::from(rel),
    };
    let s = FilesDockState {
        open: true,
        tabs: vec![file("D:/a", "x.txt"), file("D:/b", "sub/y.csv")],
        active: Some(1),
        split: true,
        roots: vec![PathBuf::from("D:/b")],
        root: Some(PathBuf::from("D:/b")),
        recent: vec![file("D:/a", "old.json")],
        width: 512,
        max: true,
    };
    save_files_dock(&path, &s).unwrap();
    assert_eq!(load_files_dock(&path).unwrap(), s);

    // A file from before a field existed still reads; what it lacks is the default.
    fs::write(&path, br#"{"open":true}"#).unwrap();
    let old = load_files_dock(&path).unwrap();
    assert!(old.open);
    assert_eq!(
        old,
        FilesDockState {
            open: true,
            ..FilesDockState::default()
        }
    );
}

#[test]
fn g6b_s3_a_broken_file_is_an_error_and_never_a_panic() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("files-dock.json");
    fs::write(&path, b"{ not json").unwrap();
    assert!(load_files_dock(&path).is_err());

    let (state, warning) = load_files_dock_or_default(&path);
    assert_eq!(state, FilesDockState::default());
    assert!(warning.is_some(), "the caller has something to log");

    let (_, none) = load_files_dock_or_default(&dir.path().join("missing.json"));
    assert!(none.is_none(), "a missing file is not worth a warning");
}
