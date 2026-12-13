//! G5c F1: the folder listing (FL-01, FL-02).

use std::fs;

use ahw_core::files::{Kind, MAX_ENTRIES, list_dir};

#[test]
fn fl01_folders_first_then_files_by_name_ignoring_case() {
    let d = tempfile::tempdir().unwrap();
    for dir in ["beta", "Alpha"] {
        fs::create_dir(d.path().join(dir)).unwrap();
    }
    fs::write(d.path().join("b.txt"), "12345").unwrap();
    fs::write(d.path().join("A.txt"), "").unwrap();
    fs::write(d.path().join("c.md"), "x").unwrap();
    let l = list_dir(d.path(), "".as_ref()).unwrap();
    let names: Vec<_> = l.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Alpha", "beta", "A.txt", "b.txt", "c.md"]);
    assert_eq!(l.more, 0);
    let b = &l.entries[3];
    assert_eq!((b.kind, b.size), (Kind::File, 5));
    assert!(b.modified_ms.is_some_and(|t| t > 1_600_000_000_000));
    assert_eq!(l.entries[0].kind, Kind::Dir);
}

#[test]
fn fl01_empty_folder_lists_nothing() {
    let d = tempfile::tempdir().unwrap();
    let l = list_dir(d.path(), "".as_ref()).unwrap();
    assert!(l.entries.is_empty() && l.more == 0);
}

#[test]
fn fl02_600_entries_give_500_and_100_more_without_reading_subfolders() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..600 {
        fs::write(d.path().join(format!("f{i:03}.txt")), "").unwrap();
    }
    let l = list_dir(d.path(), "".as_ref()).unwrap();
    assert_eq!((l.entries.len(), l.more), (MAX_ENTRIES, 100));
    // A folder in the listing is not opened: an unreadable child does not matter.
    let sub = tempfile::tempdir().unwrap();
    fs::create_dir_all(sub.path().join("a/b/c")).unwrap();
    let l = list_dir(sub.path(), "".as_ref()).unwrap();
    assert_eq!(l.entries.len(), 1);
    assert_eq!(
        list_dir(sub.path(), "a".as_ref()).unwrap().entries[0].name,
        "b"
    );
}
