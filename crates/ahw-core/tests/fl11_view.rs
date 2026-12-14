//! FL-11 (G5c): `View` gains `dock` and `files_split`; an old `view.json` still reads.

use std::fs;

use ahw_core::settings::{Dock, View, load_view, save_view};

#[test]
fn fl11_old_view_json_reads_as_inspector_and_no_split() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("state")).unwrap();
    fs::write(
        dir.path().join("state").join("view.json"),
        br#"{"pan_x":-12.5,"pan_y":30.0,"zoom":1.5}"#,
    )
    .unwrap();

    let v = load_view(dir.path()).unwrap();
    assert_eq!(v.dock, Dock::Inspector);
    assert!(!v.files_split);
    assert_eq!((v.pan_x, v.pan_y, v.zoom), (-12.5, 30.0, 1.5));
}

#[test]
fn fl11_dock_and_split_round_trip_and_keep_pan_zoom() {
    let dir = tempfile::tempdir().unwrap();
    let v = View {
        pan_x: 7.0,
        pan_y: -3.25,
        zoom: 0.5,
        dock: Dock::Files,
        files_split: true,
    };
    save_view(dir.path(), &v).unwrap();
    assert_eq!(load_view(dir.path()).unwrap(), v);

    let back = View {
        dock: Dock::Inspector,
        files_split: false,
        ..v
    };
    save_view(dir.path(), &back).unwrap();
    let read = load_view(dir.path()).unwrap();
    assert_eq!(read, back);
    assert_eq!((read.pan_x, read.pan_y, read.zoom), (7.0, -3.25, 0.5));
}
