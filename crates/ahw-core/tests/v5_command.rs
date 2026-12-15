//! V5: workflow edit commands (G2 tests.md, V5-01 to V5-09).

use std::fs;
use std::sync::{Arc, Mutex};

use ahw_core::change::{ChangeError, Edit};
use ahw_core::command::{Command as C, CommandError as E, Editor};
use ahw_core::context::{Context, Registration};
use ahw_core::events::EventKind;
use ahw_core::model::{Position, Workflow};
use ahw_core::registry::register_builtins;
use ahw_core::store::EngineLock;
use ahw_core::types::PortTypes;
use serde_json::{Value, json};

struct Fx {
    tmp: tempfile::TempDir,
    ed: Editor,
    /// `revision` of every `WorkflowChanged` heard.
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
        let _keep = (regs, listener);
        Self {
            tmp,
            ed,
            heard,
            _keep,
        }
    }

    fn add(&mut self, kind: &str) -> String {
        let (kind, position) = (kind.to_owned(), Position::default());
        self.ed.apply(C::AddBlock { kind, position }).unwrap();
        self.ed.workflow().blocks.last().unwrap().id.clone()
    }

    fn connect(&mut self, from: &str, to: &str) -> Result<(), E> {
        let (from, to) = (from.to_owned(), to.to_owned());
        self.ed.apply(C::Connect { from, to }).map(drop)
    }

    fn set(&mut self, id: &str, config: Value) -> Result<(), E> {
        self.ed
            .apply(C::SetBlockConfig {
                id: id.into(),
                config,
            })
            .map(drop)
    }

    fn remove(&mut self, id: &str) -> Result<(), E> {
        self.ed.apply(C::RemoveBlock { id: id.into() }).map(drop)
    }

    fn file(&self) -> Vec<u8> {
        fs::read(self.tmp.path().join("workflow.json")).unwrap()
    }

    fn heard(&self) -> Vec<u64> {
        self.heard.lock().unwrap().clone()
    }
}

#[test]
fn v5_01_valid_command_writes_atomically_bumps_revision_returns_change() {
    let mut fx = Fx::new();
    let position = Position { x: 1.0, y: 2.0 };
    let change = fx
        .ed
        .apply(C::AddBlock {
            kind: "write_files".into(),
            position,
        })
        .unwrap();
    assert_eq!(change.revision, 1);
    assert!(matches!(change.forward, Edit::AddBlock { .. }));
    assert!(matches!(change.inverse, Edit::RemoveBlock { .. }));
    let saved = Workflow::load(fx.tmp.path()).unwrap();
    assert_eq!((saved.revision, saved.blocks[0].position), (1, position));
    assert_eq!(&saved, fx.ed.workflow());

    // The write fails midway (the temp file cannot be created): the old file stays.
    let (before, tmp) = (fx.file(), fx.tmp.path().join("workflow.json.tmp"));
    fs::create_dir(&tmp).unwrap();
    assert!(matches!(fx.remove("write_files-1"), Err(E::Io(_))));
    assert_eq!(fx.file(), before);
    assert_eq!((fx.ed.workflow().revision, fx.heard()), (1, vec![1]));
    fs::remove_dir(tmp).unwrap();
    fx.remove("write_files-1").unwrap();
    assert_eq!(Workflow::load(fx.tmp.path()).unwrap().revision, 2);
}

#[test]
fn v5_02_wrong_type_wire_is_rejected_naming_wire_and_types() {
    let mut fx = Fx::new();
    let (src, sink) = (fx.add("manual_input"), fx.add("write_files"));
    let before = fx.file();
    let err = fx
        .connect(&format!("{src}.text"), &format!("{sink}.in"))
        .unwrap_err();
    let wire = format!("{src}.text -> {sink}.in");
    for part in [wire.as_str(), "text", "file"] {
        assert!(err.to_string().contains(part), "{err}");
    }
    assert_eq!((fx.file(), fx.ed.workflow().revision), (before, 2));
    fx.connect(&format!("{src}.file"), &format!("{sink}.in"))
        .unwrap();
}

#[test]
fn v5_03_wire_making_a_cycle_is_rejected_naming_the_blocks() {
    let mut fx = Fx::new();
    let (a, b) = (fx.add("process"), fx.add("process"));
    fx.connect(&format!("{a}.out"), &format!("{b}.in")).unwrap();
    let before = fx.file();
    let err = fx
        .connect(&format!("{b}.out"), &format!("{a}.in"))
        .unwrap_err();
    assert!(
        err.to_string().contains(&a) && err.to_string().contains(&b),
        "{err}"
    );
    assert_eq!((fx.file(), fx.ed.workflow().revision), (before, 3));
}

#[test]
fn v5_04_new_ids_are_unique_and_skip_workspaces_left_on_disk() {
    let mut fx = Fx::new();
    assert_eq!(fx.add("write_files"), "write_files-1");
    assert_eq!(fx.add("write_files"), "write_files-2");
    assert_eq!(fx.add("process"), "process-1");
    // `write_files-2` was removed but its workspace is still on disk.
    fs::create_dir_all(fx.tmp.path().join("workspaces/write_files-2")).unwrap();
    fx.remove("write_files-2").unwrap();
    assert_eq!(fx.add("write_files"), "write_files-3");
    // `write_files-1` left nothing behind, so its id is free again.
    fx.remove("write_files-1").unwrap();
    assert_eq!(fx.add("write_files"), "write_files-1");
}

#[test]
fn v5_05_add_block_takes_ports_and_config_from_the_registry() {
    let mut fx = Fx::new();
    fx.add("if");
    fx.add("process");
    let (b, p) = (&fx.ed.workflow().blocks[0], &fx.ed.workflow().blocks[1]);
    assert_eq!(
        serde_json::to_value(&b.inputs).unwrap(),
        json!([{ "name": "in", "type": "json" }])
    );
    assert_eq!(
        b.outputs
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        ["true", "false"]
    );
    assert_eq!(
        (&b.config, &p.config["timeout_s"]),
        (&json!({ "expr": null }), &json!(600))
    );

    let before = fx.file();
    let position = Position::default();
    let err = fx
        .ed
        .apply(C::AddBlock {
            kind: "nope".into(),
            position,
        })
        .unwrap_err();
    assert!(matches!(err, E::UnknownKind(k) if k == "nope"));
    assert_eq!(fx.file(), before);
}

#[test]
fn v5_06_set_block_config_rejects_wrong_kind_naming_the_key() {
    let mut fx = Fx::new();
    let (p, i) = (fx.add("process"), fx.add("if"));
    let before = fx.file();
    for (id, config, key) in [
        (&p, json!({ "timeout_s": "soon" }), "timeout_s"),
        (&i, json!({ "expr": "1 +" }), "expr"),
        (&i, json!({ "expr": 5 }), "expr"),
    ] {
        let err = fx.set(id, config).unwrap_err();
        assert!(
            matches!(err, E::Config(_)) && err.to_string().contains(key),
            "{err}"
        );
    }
    assert!(matches!(fx.set(&p, json!([1])), Err(E::ConfigNotObject(_))));
    assert!(matches!(
        fx.set("ghost", json!({})),
        Err(E::Change(ChangeError::UnknownBlock(_)))
    ));
    assert_eq!(fx.file(), before);

    let good = json!({ "command": ["python", "x.py"], "timeout_s": 5 });
    fx.set(&p, good.clone()).unwrap();
    fx.set(&i, json!({ "expr": "data == 1" })).unwrap();
    assert_eq!(fx.ed.workflow().blocks[0].config, good);
}

#[test]
fn v5_07_engine_lock_held_elsewhere_refuses_every_edit_but_reading_works() {
    let mut fx = Fx::new();
    let (a, b) = (fx.add("process"), fx.add("process"));
    let lock = EngineLock::acquire(fx.tmp.path()).unwrap();
    let before = fx.file();
    let (id, position) = (a.clone(), Position::default());
    let (from, to) = (format!("{a}.out"), format!("{b}.in"));
    let (name, description, color) = ("n".to_owned(), "d".to_owned(), "red".to_owned());
    let cmds = [
        C::AddBlock {
            kind: "process".into(),
            position,
        },
        C::RemoveBlock { id: id.clone() },
        C::MoveBlock {
            id: id.clone(),
            position,
        },
        C::RenameBlock {
            id: id.clone(),
            title: name.clone(),
        },
        C::SetBlockConfig {
            id,
            config: json!({}),
        },
        C::Connect {
            from: from.clone(),
            to: to.clone(),
        },
        C::Disconnect {
            from: from.clone(),
            to: to.clone(),
        },
        C::SetWireColor { from, to, color },
        C::SetWorkflowInfo { name, description },
    ];
    for cmd in cmds {
        let err = fx.ed.apply(cmd.clone()).unwrap_err();
        assert!(matches!(err, E::LockedElsewhere), "{cmd:?}: {err:?}");
    }
    assert_eq!(
        (fx.file(), fx.ed.workflow().blocks.len(), fx.heard()),
        (before, 2, vec![1, 2])
    );

    drop(lock);
    fx.ed.apply(C::MoveBlock { id: b, position }).unwrap();
}

#[test]
fn v5_08_success_announces_once_and_rejection_announces_nothing() {
    let mut fx = Fx::new();
    let a = fx.add("process");
    assert_eq!(fx.heard(), [1]);
    fx.ed
        .apply(C::RenameBlock {
            id: a,
            title: "x".into(),
        })
        .unwrap();
    assert!(fx.connect("ghost.out", "ghost.in").is_err() && fx.remove("ghost").is_err());
    assert_eq!(fx.heard(), [1, 2]);
}

#[test]
fn v5_09_rename_changes_only_the_title() {
    let mut fx = Fx::new();
    let (a, b) = (fx.add("process"), fx.add("process"));
    fx.connect(&format!("{a}.out"), &format!("{b}.in")).unwrap();
    let before = fx.ed.workflow().clone();
    fx.ed
        .apply(C::RenameBlock {
            id: a,
            title: "Xử lý ảnh".into(),
        })
        .unwrap();
    let mut after = fx.ed.workflow().clone();
    assert_eq!(after.blocks[0].title, "Xử lý ảnh");
    // Undo the title and the revision: nothing else differs.
    (after.blocks[0].title, after.revision) = (String::new(), before.revision);
    assert_eq!(after, before);
}
