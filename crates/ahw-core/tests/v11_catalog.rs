//! V11: workflow catalog (docs/specs/G2-canvas/tests.md, V11-01..09).

use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ahw_core::catalog::{self, CatalogError, Trash};
use ahw_core::model::Workflow;
use ahw_core::store::EngineLock;

#[derive(Default)]
struct FakeTrash {
    calls: RefCell<Vec<PathBuf>>,
    fail: bool,
}

impl Trash for FakeTrash {
    fn trash(&self, path: &Path) -> io::Result<()> {
        self.calls.borrow_mut().push(path.to_owned());
        if self.fail {
            return Err(io::Error::other("recycle bin unavailable"));
        }
        fs::remove_dir_all(path)
    }
}

fn write_wf(dir: &Path, json: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("workflow.json"), json).unwrap();
}

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

#[test]
fn v11_01_list_names_and_block_counts_skips_folders_without_workflow() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    write_wf(
        &root.join("a"),
        r#"{"schema_version":1,"name":"Đơn hàng","blocks":[{"id":"x","kind":"manual_input"},{"id":"y","kind":"manual_input"}]}"#,
    );
    write_wf(&root.join("b"), r#"{"schema_version":1,"blocks":[]}"#);
    fs::create_dir_all(root.join("empty")).unwrap();
    fs::write(root.join("stray.txt"), "x").unwrap();

    let list = catalog::list(root).unwrap();
    let got: Vec<_> = list.iter().map(|e| (e.name.as_str(), e.blocks)).collect();
    assert_eq!(got, [("Đơn hàng", 2), ("b", 0)]);
    assert!(list.iter().all(|e| e.error.is_none()));
}

#[test]
fn v11_02_create_makes_valid_empty_workflow_clean_unique_folder() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let a = catalog::create(root, "Báo giá: <mới>?").unwrap();
    assert_eq!(a, root.join("Báo giá mới"));
    let wf = catalog::open(&a).unwrap();
    assert_eq!(wf.name, "Báo giá: <mới>?");
    assert!(wf.blocks.is_empty() && wf.wires.is_empty());
    assert_eq!(wf.schema_version, 1);

    let b = catalog::create(root, "Báo giá mới").unwrap();
    assert_eq!(b, root.join("Báo giá mới 2"));
    let c = catalog::create(root, "Báo giá mới").unwrap();
    assert_eq!(c, root.join("Báo giá mới 3"));
    assert_eq!(catalog::create(root, "???").unwrap(), root.join("workflow"));
    assert_eq!(catalog::list(root).unwrap().len(), 4);
}

#[test]
fn v11_03_rename_changes_name_only() {
    let root = tempfile::tempdir().unwrap();
    let dir = catalog::create(root.path(), "cũ").unwrap();
    catalog::rename(&dir, "Tên mới").unwrap();
    assert!(dir.ends_with("cũ"));
    assert_eq!(Workflow::load(&dir).unwrap().name, "Tên mới");
    assert_eq!(catalog::list(root.path()).unwrap()[0].name, "Tên mới");
}

#[test]
fn v11_04_delete_calls_trash_with_path_and_keeps_folder_on_failure() {
    let root = tempfile::tempdir().unwrap();
    let dir = catalog::create(root.path(), "xóa").unwrap();

    let failing = FakeTrash {
        fail: true,
        ..Default::default()
    };
    assert!(catalog::delete(&dir, &failing).is_err());
    assert_eq!(*failing.calls.borrow(), std::slice::from_ref(&dir));
    assert!(dir.join("workflow.json").is_file());

    let ok = FakeTrash::default();
    catalog::delete(&dir, &ok).unwrap();
    assert_eq!(*ok.calls.borrow(), std::slice::from_ref(&dir));
    assert!(!dir.exists());
}

#[test]
fn v11_05_delete_refused_while_engine_lock_held() {
    let root = tempfile::tempdir().unwrap();
    let dir = catalog::create(root.path(), "đang chạy").unwrap();
    let lock = EngineLock::acquire(&dir).unwrap();
    let trash = FakeTrash::default();
    assert!(matches!(
        catalog::delete(&dir, &trash),
        Err(CatalogError::Locked(_))
    ));
    assert!(trash.calls.borrow().is_empty());
    assert!(dir.join("workflow.json").is_file());
    drop(lock);
}

#[test]
fn v11_06_import_copies_files_skips_run_data_numbers_duplicates() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src").join("Nhập");
    write_wf(&src, r#"{"schema_version":1,"blocks":[]}"#);
    fs::write(src.join("input.json"), "{}").unwrap();
    fs::create_dir_all(src.join("assets/sub")).unwrap();
    fs::write(src.join("assets/sub/a.txt"), "a").unwrap();
    for d in ["state/queues", "workspaces/x", "runs/j"] {
        fs::create_dir_all(src.join(d)).unwrap();
        fs::write(src.join(d).join("f"), "x").unwrap();
    }
    let before = snapshot(&src);
    let root = tmp.path().join("workflows");

    let a = catalog::import(&root, &src).unwrap();
    assert_eq!(a, root.join("Nhập"));
    assert!(a.join("workflow.json").is_file());
    assert_eq!(fs::read_to_string(a.join("input.json")).unwrap(), "{}");
    assert_eq!(fs::read_to_string(a.join("assets/sub/a.txt")).unwrap(), "a");
    for d in ["state", "workspaces", "runs"] {
        assert!(!a.join(d).exists(), "{d} copied");
    }
    assert_eq!(catalog::import(&root, &src).unwrap(), root.join("Nhập 2"));
    assert_eq!(snapshot(&src), before);
}

fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            out.extend(snapshot(&p));
        } else {
            out.push((p.clone(), fs::read(&p).unwrap()));
        }
    }
    out.sort();
    out
}

#[test]
fn v11_07_open_broken_workflow_names_reason_and_path() {
    let root = tempfile::tempdir().unwrap();
    let cases = [
        ("json", "{ not json", "invalid workflow.json"),
        (
            "newer",
            r#"{"schema_version":7,"blocks":[]}"#,
            "schema_version 7 is newer than this engine supports (1)",
        ),
        (
            "invalid",
            r#"{"schema_version":1,"blocks":[{"id":"a","kind":"x"},{"id":"a","kind":"x"}]}"#,
            "duplicate block id `a`",
        ),
    ];
    for (folder, json, reason) in cases {
        let dir = root.path().join(folder);
        write_wf(&dir, json);
        let err = catalog::open(&dir).unwrap_err().to_string();
        assert!(err.contains(reason), "{folder}: {err}");
        assert!(
            err.contains(&dir.join("workflow.json").display().to_string()),
            "{folder}: {err}"
        );
    }
    // The list still shows broken workflows, with the reason.
    let list = catalog::list(root.path()).unwrap();
    assert_eq!(list.len(), 3);
    assert!(list.iter().all(|e| e.error.is_some()));
}

#[test]
fn v11_08_import_without_workflow_json_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("rỗng");
    fs::create_dir_all(&src).unwrap();
    let err = catalog::import(&tmp.path().join("workflows"), &src).unwrap_err();
    assert!(matches!(err, CatalogError::NoWorkflow(_)));
    assert!(err.to_string().contains("has no workflow.json"));
    assert!(!tmp.path().join("workflows").join("rỗng").exists());
}

#[test]
fn v11_09_all_examples_import_and_open() {
    let root = tempfile::tempdir().unwrap();
    let mut n = 0;
    for e in fs::read_dir(examples()).unwrap() {
        let src = e.unwrap().path();
        if !src.is_dir() {
            continue;
        }
        let dir = catalog::import(root.path(), &src).unwrap();
        catalog::open(&dir).unwrap_or_else(|e| panic!("{}: {e}", src.display()));
        n += 1;
    }
    assert_eq!(n, 5);
    assert_eq!(catalog::list(root.path()).unwrap().len(), 5);
}
