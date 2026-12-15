//! G5c F1: the path check (FL-03) and unreadable or oddly named entries (FL-04).

use std::fs;
use std::path::Path;
use std::process::Command;

use ahw_core::files::{FilesError, Kind, list_dir, safe_path};

/// A link `at` pointing to the folder `to`: a junction on Windows (needs no rights), a symlink elsewhere.
fn link(at: &Path, to: &Path) -> bool {
    #[cfg(windows)]
    {
        Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(at)
            .arg(to)
            .output()
            .is_ok_and(|o| o.status.success())
    }
    #[cfg(unix)]
    {
        let _ = Command::new("true");
        std::os::unix::fs::symlink(to, at).is_ok()
    }
}

#[test]
fn fl03_dotdot_absolute_and_drive_paths_are_refused() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir_all(d.path().join("sub")).unwrap();
    let outside = |rel: &str| {
        matches!(
            safe_path(d.path(), rel.as_ref()),
            Err(FilesError::Outside(_))
        )
    };
    assert!(outside(".."));
    assert!(outside("sub/../.."));
    assert!(outside("sub/../../x"));
    assert!(outside("/etc"));
    #[cfg(windows)]
    {
        assert!(outside(r"C:\Windows"));
        assert!(outside("D:"));
        assert!(outside(r"\\server\share"));
    }
}

#[test]
fn fl03_a_path_inside_the_root_resolves() {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir_all(d.path().join("sub")).unwrap();
    fs::write(d.path().join("sub/a.txt"), "x").unwrap();
    let want = d.path().canonicalize().unwrap().join("sub").join("a.txt");
    assert_eq!(safe_path(d.path(), "sub/a.txt".as_ref()).unwrap(), want);
    assert_eq!(
        safe_path(d.path(), "".as_ref()).unwrap(),
        d.path().canonicalize().unwrap()
    );
    assert!(matches!(
        safe_path(d.path(), "missing".as_ref()),
        Err(FilesError::Io { .. })
    ));
}

#[test]
fn fl03_a_link_out_of_the_root_is_shown_but_cannot_be_opened() {
    let d = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.txt"), "s").unwrap();
    if !link(&d.path().join("lnk"), outside.path()) {
        eprintln!("cannot make a link here; skipped");
        return;
    }
    fs::write(d.path().join("ok.txt"), "").unwrap();
    assert!(matches!(
        safe_path(d.path(), "lnk".as_ref()),
        Err(FilesError::Outside(_))
    ));
    assert!(matches!(
        safe_path(d.path(), "lnk/secret.txt".as_ref()),
        Err(FilesError::Outside(_))
    ));
    assert!(list_dir(d.path(), "lnk".as_ref()).is_err());
    let l = list_dir(d.path(), "".as_ref()).unwrap();
    let lnk = l.entries.iter().find(|e| e.name == "lnk").unwrap();
    assert_eq!(lnk.kind, Kind::OutsideLink);
    assert!(l.entries.iter().any(|e| e.name == "ok.txt"));
}

#[test]
fn fl04_awkward_names_are_kept() {
    let d = tempfile::tempdir().unwrap();
    let names = [
        "đơn hàng 01.txt",
        "a & b.txt",
        "x^y.txt",
        "  spaced  name .txt",
    ];
    for n in names {
        fs::write(d.path().join(n), "").unwrap();
    }
    let l = list_dir(d.path(), "".as_ref()).unwrap();
    for n in names {
        assert!(l.entries.iter().any(|e| e.name == n), "{n}");
    }
}

/// An entry that cannot be read (here a link whose target is gone) is its own error; the
/// other entries still list. Permission bits cannot stand in: an administrator ignores them.
#[test]
fn fl04_an_unreadable_entry_is_its_own_error_and_the_rest_still_list() {
    let d = tempfile::tempdir().unwrap();
    let gone = tempfile::tempdir().unwrap();
    fs::write(d.path().join("ok.txt"), "x").unwrap();
    let target = gone.path().to_owned();
    if !link(&d.path().join("broken"), &target) {
        eprintln!("cannot make a link here; skipped");
        return;
    }
    drop(gone);
    let l = list_dir(d.path(), "".as_ref()).unwrap();
    let broken = l.entries.iter().find(|e| e.name == "broken").unwrap();
    assert!(broken.error.is_some());
    let ok = l.entries.iter().find(|e| e.name == "ok.txt").unwrap();
    assert!(ok.error.is_none() && ok.size == 1);
}
