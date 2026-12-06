//! V6: in-memory undo and redo (G2 tests.md, V6-01 to V6-06).

use std::fs;

use ahw_core::command::{Command as C, CommandError as E, Editor};
use ahw_core::context::{Context, Registration};
use ahw_core::engine::Engine;
use ahw_core::model::{Position, Workflow};
use ahw_core::registry::register_builtins;
use ahw_core::store::EngineLock;
use ahw_core::types::PortTypes;

struct Fx {
    tmp: tempfile::TempDir,
    ed: Editor,
    _regs: Vec<Registration>,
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
        let _regs = register_builtins(&ctx).unwrap();
        let ed = Editor::open(tmp.path(), ctx, PortTypes::default()).unwrap();
        Self { tmp, ed, _regs }
    }

    fn reopen(&mut self) {
        let ctx = Context::new();
        self._regs = register_builtins(&ctx).unwrap();
        self.ed = Editor::open(self.tmp.path(), ctx, PortTypes::default()).unwrap();
    }

    fn add(&mut self, kind: &str) -> String {
        let (kind, position) = (kind.to_owned(), Position::default());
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

    /// The workflow without its revision, to compare states.
    fn state(&self) -> Workflow {
        Workflow {
            revision: 0,
            ..self.ed.workflow().clone()
        }
    }

    fn on_disk(&self) -> Workflow {
        Workflow::load(self.tmp.path()).unwrap()
    }
}

#[test]
fn v6_01_do_undo_redo_walks_every_state_and_revision_never_goes_back() {
    let mut fx = Fx::new();
    let mut states = vec![fx.state()];
    let a = fx.add("process");
    states.push(fx.state());
    let b = fx.add("process");
    states.push(fx.state());
    let (from, to) = (format!("{a}.out"), format!("{b}.in"));
    fx.ed.apply(C::Connect { from, to }).unwrap();
    states.push(fx.state());
    fx.ed.apply(Fx::mv(&a, 40.0)).unwrap();
    states.push(fx.state());
    fx.ed
        .apply(C::RenameBlock {
            id: b.clone(),
            title: "Hai".into(),
        })
        .unwrap();
    states.push(fx.state());

    let mut last = fx.ed.workflow().revision;
    let mut step = |fx: &mut Fx, undo: bool, want: &Workflow| {
        let done = if undo { fx.ed.undo() } else { fx.ed.redo() };
        assert!(done.unwrap(), "undo={undo}");
        assert_eq!(&fx.state(), want);
        let rev = fx.ed.workflow().revision;
        assert!(rev > last, "revision {rev} after {last}");
        assert_eq!(fx.on_disk(), *fx.ed.workflow());
        last = rev;
    };
    for want in states.iter().rev().skip(1) {
        step(&mut fx, true, want);
    }
    assert!(!fx.ed.undo().unwrap(), "nothing left to undo");
    for want in states.iter().skip(1) {
        step(&mut fx, false, want);
    }
    assert!(!fx.ed.redo().unwrap(), "nothing left to redo");
}

#[test]
fn v6_02_a_new_edit_after_undo_clears_redo() {
    let mut fx = Fx::new();
    let a = fx.add("process");
    fx.ed.apply(Fx::mv(&a, 10.0)).unwrap();
    assert!(fx.ed.undo().unwrap());
    assert!(fx.ed.history().can_redo());
    fx.ed.apply(Fx::mv(&a, 20.0)).unwrap();
    assert!(!fx.ed.history().can_redo());
    assert!(!fx.ed.redo().unwrap());
    assert_eq!(fx.x(&a), 20.0);
}

#[test]
fn v6_03_moves_of_one_drag_are_one_undo_step() {
    let mut fx = Fx::new();
    let (a, b) = (fx.add("process"), fx.add("process"));
    fx.ed.apply(Fx::mv(&a, 5.0)).unwrap();
    for x in [10.0, 20.0, 30.0] {
        fx.ed.apply_drag(Fx::mv(&a, x), 7).unwrap();
    }
    // Another drag, even of the same block, is its own step.
    for x in [40.0, 50.0] {
        fx.ed.apply_drag(Fx::mv(&a, x), 8).unwrap();
    }
    // One drag may move several blocks (arrange), still one step.
    fx.ed.apply_drag(Fx::mv(&a, 60.0), 9).unwrap();
    fx.ed.apply_drag(Fx::mv(&b, 70.0), 9).unwrap();

    let rev = fx.ed.workflow().revision;
    assert!(fx.ed.undo().unwrap());
    assert_eq!((fx.x(&a), fx.x(&b)), (50.0, 0.0));
    assert_eq!(fx.ed.workflow().revision, rev + 1, "one undo, one revision");
    assert!(fx.ed.undo().unwrap());
    assert_eq!(fx.x(&a), 30.0);
    assert!(fx.ed.undo().unwrap());
    assert_eq!(fx.x(&a), 5.0);
    assert!(fx.ed.redo().unwrap());
    assert_eq!(fx.x(&a), 30.0);
    assert!(fx.ed.undo().unwrap());
    assert!(fx.ed.undo().unwrap());
    assert_eq!(fx.x(&a), 0.0);
}

#[test]
fn v6_04_a_blocked_undo_gives_the_reason_and_keeps_history() {
    let mut fx = Fx::new();
    let a = fx.add("process");
    fx.ed.apply(Fx::mv(&a, 10.0)).unwrap();
    assert!(fx.ed.undo().unwrap());

    // shortcut: blocked here by the engine lock; V10-06 covers the job guard.
    let lock = EngineLock::acquire(fx.tmp.path()).unwrap();
    let (before, disk) = (fx.ed.workflow().clone(), fx.on_disk());
    let err = fx.ed.undo().unwrap_err();
    assert!(matches!(err, E::LockedElsewhere), "{err:?}");
    assert!(!err.to_string().is_empty(), "the error says why");
    let err = fx.ed.redo().unwrap_err();
    assert!(matches!(err, E::LockedElsewhere), "{err:?}");
    assert_eq!((fx.ed.workflow(), fx.on_disk()), (&before, disk));
    drop(lock);

    // Nothing was lost: both steps are still there, in order.
    assert!(fx.ed.redo().unwrap());
    assert_eq!(fx.x(&a), 10.0);
    assert!(fx.ed.undo().unwrap());
    assert!(fx.ed.undo().unwrap());
    assert!(fx.ed.workflow().blocks.is_empty());
}

#[test]
fn v6_05_history_is_per_workflow_and_empty_after_reopen() {
    let (mut one, mut two) = (Fx::new(), Fx::new());
    one.add("process");
    two.add("process");
    two.add("process");
    assert!(one.ed.undo().unwrap());
    assert!(!one.ed.undo().unwrap(), "one has one step only");
    assert_eq!(two.ed.workflow().blocks.len(), 2, "two is untouched");

    two.reopen();
    assert!(!two.ed.history().can_undo());
    assert!(!two.ed.undo().unwrap());
    assert_eq!(two.ed.workflow().blocks.len(), 2);
}

#[test]
fn v6_06_run_stop_pause_and_new_jobs_are_not_in_history() {
    let mut fx = Fx::new();
    let a = fx.add("manual_input");

    let engine = Engine::open(fx.tmp.path()).unwrap();
    engine.step().unwrap();
    engine.pause(&a).unwrap();
    engine.resume(&a).unwrap();
    engine.trigger(&a, Some("x"), None).unwrap();
    engine.step().unwrap();
    drop(engine);

    assert!(fx.ed.history().can_undo());
    assert!(fx.ed.undo().unwrap(), "undoes the add, the only step");
    assert!(fx.ed.workflow().blocks.is_empty());
    assert!(!fx.ed.undo().unwrap());
}
