//! G5d2 M1: the detached editor and the merged step (AD-01, AD-02, AD-03).
//! See `docs/specs/G5-khung-plugin-tro-ly/g5d2-tests.md`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ahw_core::change::Edit;
use ahw_core::command::{Command as C, CommandError as E, Editor};
use ahw_core::context::{Context, Registration};
use ahw_core::events::EventKind;
use ahw_core::model::{Position, Workflow};
use ahw_core::registry::register_builtins;
use ahw_core::store::{EngineLock, Queue};
use ahw_core::types::PortTypes;

struct Fx {
    tmp: tempfile::TempDir,
    ctx: Context,
    ed: Editor,
    /// `revision` of every `WorkflowChanged` heard.
    heard: Arc<Mutex<Vec<u64>>>,
    _keep: (Vec<Registration>, Registration),
}

impl Fx {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let wf = r#"{"schema_version":1,"blocks":[
            {"id":"a","kind":"process"},{"id":"b","kind":"process"}]}"#;
        fs::write(tmp.path().join("workflow.json"), wf).unwrap();
        let ctx = Context::new();
        let regs = register_builtins(&ctx).unwrap();
        let heard = Arc::new(Mutex::new(Vec::new()));
        let sink = heard.clone();
        let listener = ctx.listen(move |e| {
            if let EventKind::WorkflowChanged { revision } = e.kind {
                sink.lock().unwrap().push(revision);
            }
        });
        let ed = Editor::open(tmp.path(), ctx.clone(), PortTypes::default()).unwrap();
        Self {
            tmp,
            ctx,
            ed,
            heard,
            _keep: (regs, listener),
        }
    }

    fn detached(&self) -> Editor {
        Editor::detached(
            self.ed.workflow().clone(),
            self.ctx.clone(),
            PortTypes::default(),
        )
    }

    /// Every file under the folder with its bytes: any write shows.
    fn tree(&self) -> BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(root, &p, out);
                } else {
                    let key = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                    // The engine lock file cannot be read while it is held.
                    out.insert(key, fs::read(&p).unwrap_or_default());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(self.tmp.path(), self.tmp.path(), &mut out);
        out
    }

    fn five_edits() -> Vec<Edit> {
        let at = |x| Position { x, y: 1.0 };
        vec![
            Edit::MoveBlock {
                id: "a".into(),
                position: at(10.0),
            },
            Edit::RenameBlock {
                id: "a".into(),
                title: "Một".into(),
            },
            Edit::MoveBlock {
                id: "b".into(),
                position: at(20.0),
            },
            Edit::RenameBlock {
                id: "b".into(),
                title: "Hai".into(),
            },
            Edit::SetWorkflowInfo {
                name: "Luồng".into(),
                description: "mô tả".into(),
            },
        ]
    }
}

fn state(wf: &Workflow) -> Workflow {
    Workflow {
        revision: 0,
        ..wf.clone()
    }
}

#[test]
fn ad01_a_detached_editor_edits_like_a_real_one_and_touches_nothing() {
    let fx = Fx::new();
    let before = fx.tree();
    let mut d = fx.detached();
    let (a, b) = ("a".to_owned(), "b".to_owned());

    // The same commands, undo and redo.
    let pos = Position { x: 5.0, y: 5.0 };
    d.apply(C::MoveBlock {
        id: a.clone(),
        position: pos,
    })
    .unwrap();
    for _ in 0..2 {
        d.apply(C::AddBlock {
            kind: "process".into(),
            position: pos,
        })
        .unwrap();
    }
    let ids: Vec<String> = d.workflow().blocks.iter().map(|b| b.id.clone()).collect();
    let (from, to) = (format!("{}.out", ids[2]), format!("{}.in", ids[3]));
    d.apply(C::Connect { from, to }).unwrap();
    assert_eq!(
        (d.workflow().blocks.len(), d.workflow().wires.len()),
        (4, 1)
    );
    assert_eq!(d.workflow().revision, 4);
    assert!(d.undo().unwrap() && d.workflow().wires.is_empty());
    assert!(d.redo().unwrap() && d.workflow().wires.len() == 1);
    assert!(d.history().can_undo());

    // Nothing on disk, nothing heard, no lock taken.
    assert_eq!(fx.tree(), before, "not one byte written");
    assert!(!fx.tmp.path().join("state/revisions").exists());
    assert!(fx.heard.lock().unwrap().is_empty());
    let lock = EngineLock::acquire(fx.tmp.path()).expect("the draft holds no lock");
    // Even with another process holding the lock the draft edits.
    d.apply(C::RenameBlock {
        id: b,
        title: "x".into(),
    })
    .unwrap();
    drop(lock);
    assert_eq!(
        state(fx.ed.workflow()).blocks.len(),
        2,
        "the real editor is untouched"
    );
}

#[test]
fn ad01_a_block_with_a_waiting_job_can_be_removed_in_a_draft_only() {
    let mut fx = Fx::new();
    Queue::open(fx.tmp.path(), "a")
        .unwrap()
        .push("j1", b"{}")
        .unwrap();
    let mut d = fx.detached();
    d.apply(C::RemoveBlock { id: "a".into() }).unwrap();
    assert_eq!(d.workflow().blocks.len(), 1);
    // The real editor refuses; the check waits for the merge.
    let err = fx.ed.apply(C::RemoveBlock { id: "a".into() }).unwrap_err();
    assert!(matches!(err, E::JobsPending { .. }), "{err}");
}

#[test]
fn ad02_commit_merged_is_one_revision_one_snapshot_one_event_one_undo_with_a_label() {
    let mut fx = Fx::new();
    let start = state(fx.ed.workflow());
    let label = "Trợ lý (Sửa mẫu dịch): gộp 5 thay đổi";
    fx.ed.commit_merged(Fx::five_edits(), label).unwrap();

    assert_eq!(fx.ed.workflow().revision, 1, "up by exactly one");
    assert_eq!(Workflow::load(fx.tmp.path()).unwrap().revision, 1);
    let snaps: Vec<String> = fx
        .tree()
        .keys()
        .filter(|k| k.starts_with("state\\revisions") || k.starts_with("state/revisions"))
        .cloned()
        .collect();
    assert!(snaps.iter().any(|s| s.ends_with("1.json")), "{snaps:?}");
    assert_eq!(*fx.heard.lock().unwrap(), [1], "one WorkflowChanged");
    let merged = state(fx.ed.workflow());
    assert_eq!(merged.name, "Luồng");

    assert_eq!(fx.ed.history().undo_label(), Some(label));
    assert!(fx.ed.undo().unwrap());
    assert_eq!(state(fx.ed.workflow()), start, "one undo reverts all five");
    assert_eq!(fx.ed.history().redo_label(), Some(label));
    assert!(fx.ed.redo().unwrap());
    assert_eq!(state(fx.ed.workflow()), merged, "redo brings them back");
    assert_eq!(fx.ed.history().undo_label(), Some(label));
}

#[test]
fn ad03_record_keeps_its_old_behaviour_and_commit_merged_checks_the_lock_and_empty() {
    let mut fx = Fx::new();
    fx.ed
        .apply(C::MoveBlock {
            id: "a".into(),
            position: Position { x: 1.0, y: 1.0 },
        })
        .unwrap();
    assert_eq!(
        fx.ed.history().undo_label(),
        None,
        "a plain step has no label"
    );
    assert!(fx.ed.undo().unwrap());
    assert_eq!(fx.ed.history().redo_label(), None);

    // Another process holds the engine: refused, nothing changes.
    let lock = EngineLock::acquire(fx.tmp.path()).unwrap();
    let (rev, file) = (fx.ed.workflow().revision, fx.tree());
    // `running_here` is false for a bare lock, so this is another process's.
    let err = fx.ed.commit_merged(Fx::five_edits(), "x").unwrap_err();
    assert!(matches!(err, E::LockedElsewhere), "{err}");
    assert_eq!((fx.ed.workflow().revision, fx.tree()), (rev, file));
    drop(lock);

    // Nothing to merge: no revision.
    let rev = fx.ed.workflow().revision;
    fx.ed.commit_merged(vec![], "x").unwrap();
    assert_eq!(fx.ed.workflow().revision, rev);
    assert!(fx.heard.lock().unwrap().iter().all(|r| *r <= rev));
}
