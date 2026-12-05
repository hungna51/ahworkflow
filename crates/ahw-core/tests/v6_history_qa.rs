//! V6 QA gaps: events per undo step, drag ids split by other edits, failed
//! commands leave history alone, removing a wired block undoes whole.

use std::fs;
use std::sync::{Arc, Mutex};

use ahw_core::command::{Command as C, Editor};
use ahw_core::context::{Context, Registration};
use ahw_core::events::EventKind;
use ahw_core::model::{Position, Workflow};
use ahw_core::registry::register_builtins;
use ahw_core::store::EngineLock;
use ahw_core::types::PortTypes;

struct Fx {
    tmp: tempfile::TempDir,
    ed: Editor,
    heard: Arc<Mutex<Vec<u64>>>,
    _keep: (Vec<Registration>, Registration),
}

impl Fx {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(
            tmp.path().join("workflow.json"),
            r#"{"schema_version":1,"blocks":[]}"#,
        )
        .unwrap();
        let ctx = Context::new();
        let regs = register_builtins(&ctx).unwrap();
        let heard = Arc::new(Mutex::new(Vec::new()));
        let sink = heard.clone();
        let listener = ctx.listen(move |e| {
            if let EventKind::WorkflowChanged { revision } = e.kind {
                sink.lock().unwrap().push(revision);
            }
        });
        let ed = Editor::open(tmp.path(), ctx, PortTypes::default()).unwrap();
        Self {
            tmp,
            ed,
            heard,
            _keep: (regs, listener),
        }
    }

    fn add(&mut self) -> String {
        let (kind, position) = ("process".to_owned(), Position::default());
        self.ed.apply(C::AddBlock { kind, position }).unwrap();
        self.ed.workflow().blocks.last().unwrap().id.clone()
    }

    fn mv(id: &str, x: f64) -> C {
        C::MoveBlock {
            id: id.into(),
            position: Position { x, y: 0.0 },
        }
    }

    fn x(&self, id: &str) -> f64 {
        let b = self.ed.workflow().blocks.iter().find(|b| b.id == id);
        b.unwrap().position.x
    }

    fn state(&self) -> Workflow {
        Workflow {
            revision: 0,
            ..self.ed.workflow().clone()
        }
    }

    fn heard(&self) -> Vec<u64> {
        self.heard.lock().unwrap().clone()
    }
}

#[test]
fn qa_undo_of_a_drag_sends_one_event_and_a_blocked_undo_sends_none() {
    let mut fx = Fx::new();
    let a = fx.add();
    for x in [10.0, 20.0, 30.0] {
        fx.ed.apply_drag(Fx::mv(&a, x), 1).unwrap();
    }
    let before = fx.heard().len();
    assert!(fx.ed.undo().unwrap());
    let rev = fx.ed.workflow().revision;
    assert_eq!(fx.heard()[before..], [rev], "one event, the new revision");

    let lock = EngineLock::acquire(fx.tmp.path()).unwrap();
    assert!(fx.ed.redo().is_err());
    drop(lock);
    assert_eq!(fx.heard().len(), before + 1, "blocked redo sent no event");
}

#[test]
fn qa_same_drag_id_split_by_another_edit_is_two_steps() {
    let mut fx = Fx::new();
    let a = fx.add();
    fx.ed.apply_drag(Fx::mv(&a, 10.0), 3).unwrap();
    fx.ed.apply(Fx::mv(&a, 20.0)).unwrap();
    fx.ed.apply_drag(Fx::mv(&a, 30.0), 3).unwrap();
    assert!(fx.ed.undo().unwrap());
    assert_eq!(fx.x(&a), 20.0);
    assert!(fx.ed.undo().unwrap());
    assert_eq!(fx.x(&a), 10.0);
    assert!(fx.ed.undo().unwrap());
    assert_eq!(fx.x(&a), 0.0);
}

#[test]
fn qa_a_drag_after_redo_does_not_join_the_redone_step() {
    let mut fx = Fx::new();
    let a = fx.add();
    fx.ed.apply_drag(Fx::mv(&a, 10.0), 5).unwrap();
    assert!(fx.ed.undo().unwrap());
    assert!(fx.ed.redo().unwrap());
    fx.ed.apply_drag(Fx::mv(&a, 20.0), 5).unwrap();
    assert!(fx.ed.undo().unwrap());
    assert_eq!(fx.x(&a), 10.0, "the redone drag is its own step");
}

#[test]
fn qa_a_failed_command_neither_records_nor_clears_redo() {
    let mut fx = Fx::new();
    let a = fx.add();
    fx.ed.apply(Fx::mv(&a, 10.0)).unwrap();
    assert!(fx.ed.undo().unwrap());
    assert!(fx.ed.apply(Fx::mv("missing", 1.0)).is_err());
    assert!(fx.ed.history().can_redo(), "redo kept after a failed edit");
    assert!(fx.ed.redo().unwrap());
    assert_eq!(fx.x(&a), 10.0);
}

#[test]
fn qa_undo_of_removing_a_wired_block_brings_back_block_and_wire() {
    let mut fx = Fx::new();
    let (a, b) = (fx.add(), fx.add());
    let (from, to) = (format!("{a}.out"), format!("{b}.in"));
    fx.ed.apply(C::Connect { from, to }).unwrap();
    let wired = fx.state();
    fx.ed.apply(C::RemoveBlock { id: b.clone() }).unwrap();
    assert_ne!(fx.state(), wired);
    assert!(fx.ed.undo().unwrap());
    assert_eq!(fx.state(), wired);
    assert!(fx.ed.redo().unwrap());
    assert!(fx.ed.workflow().blocks.iter().all(|x| x.id != b));
}
