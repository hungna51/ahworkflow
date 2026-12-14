//! G5d2 M3: drafts and the flow hub (AD-13 to AD-17).
//! See `docs/specs/G5-khung-plugin-tro-ly/g5d2-tests.md`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use ahw_core::assistant::draft::{Draft, DraftError};
use ahw_core::assistant::hub::{ChatFlow, FlowAccess, FlowHub};
use ahw_core::assistant::merge::{BlockedBy, Writer};
use ahw_core::command::{Command as C, Editor};
use ahw_core::context::{Context, Registration};
use ahw_core::events::EventKind;
use ahw_core::model::{Position, Workflow};
use ahw_core::registry::register_builtins;
use ahw_core::store::{EngineLock, Queue};
use ahw_core::types::PortTypes;
use serde_json::json;

struct Fx {
    root: tempfile::TempDir,
    ctx: Context,
    hub: Arc<FlowHub>,
    heard: Arc<Mutex<Vec<u64>>>,
    _keep: (Vec<Registration>, Registration),
}

fn blk(id: &str) -> serde_json::Value {
    json!({"id": id, "kind": "process",
        "inputs": [{"name": "in", "type": "text"}],
        "outputs": [{"name": "out", "type": "text"}], "config": {}})
}

impl Fx {
    fn new() -> Self {
        let ctx = Context::new();
        let regs = register_builtins(&ctx).unwrap();
        let heard = Arc::new(Mutex::new(Vec::new()));
        let sink = heard.clone();
        let listener = ctx.listen(move |e| {
            if let EventKind::WorkflowChanged { revision } = e.kind {
                sink.lock().unwrap().push(revision);
            }
        });
        let hub = FlowHub::new(ctx.clone(), PortTypes::default());
        Self {
            root: tempfile::tempdir().unwrap(),
            ctx,
            hub,
            heard,
            _keep: (regs, listener),
        }
    }

    /// A workflow folder `name` with blocks x and y.
    fn wf(&self, name: &str) -> PathBuf {
        let dir = self.root.path().join(name);
        fs::create_dir_all(&dir).unwrap();
        let wf = json!({"schema_version": 1, "name": name, "blocks": [blk("x"), blk("y")]});
        fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
        dir
    }

    fn chat(&self, id: &str) -> ChatFlow {
        let dir = self.root.path().join("sessions").join(id);
        fs::create_dir_all(&dir).unwrap();
        ChatFlow::open(self.hub.clone(), &dir, id, &format!("Cuộc {id}")).unwrap()
    }

    fn session(&self, id: &str) -> PathBuf {
        self.root.path().join("sessions").join(id)
    }

    /// Every file of a workflow folder with its bytes.
    fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(root, &p, out);
                } else {
                    let key = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                    out.insert(key, fs::read(&p).unwrap_or_default());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(dir, dir, &mut out);
        out
    }
}

fn cfg(id: &str, v: serde_json::Value) -> C {
    C::SetBlockConfig {
        id: id.into(),
        config: v,
    }
}

fn live(fx: &Fx, dir: &Path) -> Workflow {
    fx.hub.live(dir).unwrap()
}

#[test]
fn ad13_the_first_edit_makes_a_draft_and_the_live_workflow_stays_put() {
    let fx = Fx::new();
    let (a, b) = (fx.wf("a"), fx.wf("b"));
    let (c1, c2) = (fx.chat("c1"), fx.chat("c2"));
    let before = Fx::tree(&a);
    c1.apply(&a, cfg("x", json!({"k": 1}))).unwrap();
    c1.apply(&a, cfg("y", json!({"k": 2}))).unwrap();
    assert_eq!(Fx::tree(&a), before, "no file of the workflow changed");
    assert!(fx.heard.lock().unwrap().is_empty(), "no WorkflowChanged");
    assert_eq!(
        c1.workflow(&a).unwrap().blocks[0].config,
        json!({"k": 1}),
        "it sees its own work"
    );
    assert_eq!(
        c2.workflow(&a).unwrap().blocks[0].config,
        json!({}),
        "another chat sees the live one"
    );
    assert_eq!(live(&fx, &a).blocks[0].config, json!({}));
    // One draft per workflow; another workflow has its own.
    c1.apply(&b, cfg("x", json!({"k": 9}))).unwrap();
    let pending = c1.pending();
    assert_eq!(pending.len(), 2);
    assert_eq!(c1.workflow(&b).unwrap().blocks[0].config, json!({"k": 9}));
    assert_eq!(c1.workflow(&a).unwrap().blocks[1].config, json!({"k": 2}));
    // The draft has its own undo and redo.
    assert!(c1.undo(&a).unwrap());
    assert_eq!(c1.workflow(&a).unwrap().blocks[1].config, json!({}));
    assert!(c1.redo(&a).unwrap());
    assert_eq!(c1.workflow(&a).unwrap().blocks[1].config, json!({"k": 2}));
    // A chat with no draft cannot undo, and never touches the live history (J14).
    assert!(c2.undo(&a).unwrap_err().contains("chưa sửa luồng"));
}

#[test]
fn ad14_draft_json_is_whole_after_every_edit_and_comes_back_without_history() {
    let fx = Fx::new();
    let dir = fx.wf("a");
    let chat = fx.chat("c1");
    chat.apply(&dir, cfg("x", json!({"k": 1}))).unwrap();
    let file = fx.session("c1").join("draft.json");
    let read =
        || -> serde_json::Value { serde_json::from_slice(&fs::read(&file).unwrap()).unwrap() };
    let v = read();
    for key in ["workflow_dir", "base", "draft", "chat_name", "changes"] {
        assert!(v.get(key).is_some(), "draft.json lacks `{key}`");
    }
    assert_eq!(v["changes"], 1);
    assert_eq!(v["chat_name"], "Cuộc c1");
    assert_eq!(v["base"]["blocks"][0]["config"], json!({}));
    chat.apply(&dir, cfg("y", json!({"k": 2}))).unwrap();
    assert_eq!(read()["changes"], 2, "saved after each edit");
    assert!(
        !file.with_extension("json.tmp").exists(),
        "no half-written file stays"
    );

    // The app is closed and opened again.
    let again = ChatFlow::open(fx.hub.clone(), &fx.session("c1"), "c1", "Cuộc c1").unwrap();
    assert_eq!(again.workflow(&dir).unwrap(), chat.workflow(&dir).unwrap());
    assert!(
        !again.undo(&dir).unwrap(),
        "the history was not kept; undo does nothing, no error"
    );
    assert!(again.merge_now(&dir).unwrap().is_some(), "and it merges");
    assert!(!file.exists());
    assert_eq!(live(&fx, &dir).blocks[1].config, json!({"k": 2}));

    // A damaged file is a clear error naming the path; the live workflow is fine.
    let bad = fx.session("bad");
    fs::create_dir_all(&bad).unwrap();
    fs::write(bad.join("draft.json"), "{ not json").unwrap();
    let err = Draft::open(
        &bad.join("draft.json"),
        fx.ctx.clone(),
        PortTypes::default(),
    )
    .err()
    .unwrap();
    assert!(matches!(err, DraftError::Damaged { .. }));
    assert!(err.to_string().contains("draft.json"), "{err}");
    assert!(ChatFlow::open(fx.hub.clone(), &bad, "bad", "x").is_err());
    assert_eq!(live(&fx, &dir).blocks.len(), 2);
}

fn label_of(editor: &Arc<Mutex<Editor>>) -> Option<String> {
    editor
        .lock()
        .unwrap()
        .history()
        .undo_label()
        .map(str::to_owned)
}

#[test]
fn ad15_two_chats_merge_into_an_open_editor_and_a_closed_tab() {
    let fx = Fx::new();
    let dir = fx.wf("a");
    let (c1, c2) = (fx.chat("c1"), fx.chat("c2"));
    c1.apply(&dir, cfg("x", json!({"k": 1}))).unwrap();
    c2.apply(&dir, cfg("y", json!({"k": 2}))).unwrap();

    // The tab is open: the merge goes into its editor.
    let open = Arc::new(Mutex::new(
        Editor::open(&dir, fx.ctx.clone(), PortTypes::default()).unwrap(),
    ));
    fx.hub.attach(&dir, open.clone());
    let start = live(&fx, &dir).revision;
    assert!(c1.merge_now(&dir).unwrap().is_some());
    assert_eq!(open.lock().unwrap().workflow().revision, start + 1);
    assert_eq!(
        label_of(&open).as_deref(),
        Some("Trợ lý (Cuộc c1): gộp 1 thay đổi")
    );

    // The tab is closed: a hidden editor merges, and the screen is told.
    fx.hub.detach(&dir);
    let heard = fx.heard.lock().unwrap().len();
    assert!(c2.merge_now(&dir).unwrap().is_some());
    assert!(
        fx.heard.lock().unwrap().len() > heard,
        "WorkflowChanged still fires"
    );
    let now = Workflow::load(&dir).unwrap();
    assert_eq!(now.revision, start + 2, "up by exactly two");
    assert_eq!(
        (now.blocks[0].config.clone(), now.blocks[1].config.clone()),
        (json!({"k": 1}), json!({"k": 2}))
    );

    // One undo of the real editor steps back the whole second merge, and redo brings it back.
    let ed = Arc::new(Mutex::new(
        Editor::open(&dir, fx.ctx.clone(), PortTypes::default()).unwrap(),
    ));
    fx.hub.attach(&dir, ed.clone());
    let c3 = fx.chat("c3");
    c3.apply(&dir, cfg("x", json!({"k": 3}))).unwrap();
    c3.apply(&dir, cfg("y", json!({"k": 4}))).unwrap();
    c3.merge_now(&dir).unwrap().unwrap();
    assert_eq!(
        label_of(&ed).as_deref(),
        Some("Trợ lý (Cuộc c3): gộp 2 thay đổi")
    );
    assert!(ed.lock().unwrap().undo().unwrap());
    let wf = ed.lock().unwrap().workflow().clone();
    assert_eq!(
        (wf.blocks[0].config.clone(), wf.blocks[1].config.clone()),
        (json!({"k": 1}), json!({"k": 2}))
    );
    assert!(ed.lock().unwrap().redo().unwrap());
    assert_eq!(
        ed.lock().unwrap().workflow().blocks[0].config,
        json!({"k": 3})
    );
}

#[test]
fn ad15_a_draft_opened_after_the_live_workflow_moved_follows_the_conflict_rules() {
    let fx = Fx::new();
    let dir = fx.wf("a");
    let c1 = fx.chat("c1");
    c1.apply(&dir, cfg("x", json!({"k": "chat"}))).unwrap();
    fx.hub
        .edit(&dir, Writer::User, cfg("x", json!({"k": "user"})))
        .unwrap();
    let again = ChatFlow::open(fx.hub.clone(), &fx.session("c1"), "c1", "Cuộc c1").unwrap();
    let merged = again.merge_now(&dir).unwrap().unwrap();
    assert_eq!(merged.conflicts.len(), 1);
    assert_eq!(
        live(&fx, &dir).blocks[0].config,
        json!({"k": "user"}),
        "the user's value stays"
    );
}

#[test]
fn ad15_a_workflow_that_cannot_be_opened_blocks_the_merge_and_keeps_the_draft() {
    let fx = Fx::new();
    let dir = fx.wf("a");
    let c1 = fx.chat("c1");
    c1.apply(&dir, cfg("x", json!({"k": 1}))).unwrap();
    fs::write(dir.join("workflow.json"), "{ broken").unwrap();
    let e = c1.merge_now(&dir).unwrap_err();
    assert_eq!(e.by, BlockedBy::Invalid);
    assert!(fx.session("c1").join("draft.json").exists());
}

#[test]
fn ad16_a_blocked_merge_keeps_the_draft_and_says_why_in_vietnamese() {
    let fx = Fx::new();
    let dir = fx.wf("a");
    let file = fx.session("c1").join("draft.json");
    let unchanged = |dir: &Path| Fx::tree(dir);

    // (a) a job still needs the block the draft removes.
    let c1 = fx.chat("c1");
    c1.apply(&dir, C::RemoveBlock { id: "y".into() }).unwrap();
    Queue::open(&dir, "y").unwrap().push("j1", b"{}").unwrap();
    let before = unchanged(&dir);
    let e = c1.merge_now(&dir).unwrap_err();
    assert_eq!(e.by, BlockedBy::Jobs);
    assert!(e.reason.contains("`y`"), "{}", e.reason);
    assert_eq!(unchanged(&dir), before);
    assert!(file.exists());
    Queue::open(&dir, "y").unwrap().remove("j1").unwrap();

    // (d) another process holds the lock.
    let lock = EngineLock::acquire(&dir).unwrap();
    let e = c1.merge_now(&dir).unwrap_err();
    assert_eq!(e.by, BlockedBy::Locked);
    assert!(file.exists());
    drop(lock);
    assert_eq!(
        live(&fx, &dir).blocks.len(),
        2,
        "revision and blocks unchanged"
    );
    assert!(c1.discard(&dir));
    assert!(!file.exists(), "discard removes draft.json");
    assert_eq!(
        live(&fx, &dir).blocks.len(),
        2,
        "and leaves the live workflow alone"
    );
    assert!(!c1.discard(&dir));

    // (b) the live workflow removed a block the draft edited.
    let c2 = fx.chat("c2");
    c2.apply(&dir, cfg("x", json!({"k": 1}))).unwrap();
    fx.hub
        .edit(&dir, Writer::User, C::RemoveBlock { id: "x".into() })
        .unwrap();
    let e = c2.merge_now(&dir).unwrap_err();
    assert_eq!(e.by, BlockedBy::Removed);
    assert!(e.reason.contains("`x`"));
    assert!(fx.session("c2").join("draft.json").exists());

    // (c) a cycle that only the two together make.
    let dir = fx.wf("b");
    let (c3, c4) = (fx.chat("c3"), fx.chat("c4"));
    c3.apply(
        &dir,
        C::Connect {
            from: "x.out".into(),
            to: "y.in".into(),
        },
    )
    .unwrap();
    c4.apply(
        &dir,
        C::Connect {
            from: "y.out".into(),
            to: "x.in".into(),
        },
    )
    .unwrap();
    c3.merge_now(&dir).unwrap().unwrap();
    let e = c4.merge_now(&dir).unwrap_err();
    assert_eq!(e.by, BlockedBy::Invalid);
    assert!(e.reason.contains("vòng lặp"), "{}", e.reason);

    // A merge with no draft does nothing and is no error; a finished merge removes the file.
    assert!(fx.chat("none").merge_now(&dir).unwrap().is_none());
    assert!(!fx.session("c3").join("draft.json").exists());
}

#[test]
fn ad17_the_newest_writer_after_the_base_decides_and_unknown_means_the_user() {
    let fx = Fx::new();
    let dir = fx.wf("a");
    let c1 = fx.chat("c1");
    c1.apply(&dir, cfg("x", json!({"k": "draft"}))).unwrap();
    // Another chat then the user edit the same key: the user was last, so the user's value stays.
    fx.hub
        .edit(
            &dir,
            Writer::Chat("c2".into()),
            cfg("x", json!({"k": "chat2"})),
        )
        .unwrap();
    fx.hub
        .edit(&dir, Writer::User, cfg("x", json!({"k": "user"})))
        .unwrap();
    c1.merge_now(&dir).unwrap().unwrap();
    assert_eq!(live(&fx, &dir).blocks[0].config, json!({"k": "user"}));

    // The other way round: the chat was last, so the draft wins.
    let dir = fx.wf("b");
    let c3 = fx.chat("c3");
    c3.apply(&dir, cfg("x", json!({"k": "draft"}))).unwrap();
    fx.hub
        .edit(&dir, Writer::User, cfg("x", json!({"k": "user"})))
        .unwrap();
    fx.hub
        .edit(
            &dir,
            Writer::Chat("c2".into()),
            cfg("x", json!({"k": "chat2"})),
        )
        .unwrap();
    c3.merge_now(&dir).unwrap().unwrap();
    assert_eq!(live(&fx, &dir).blocks[0].config, json!({"k": "draft"}));

    // A hub that never saw the edits (the app was restarted) treats the live side as the user's.
    let dir = fx.wf("c");
    let c5 = fx.chat("c5");
    c5.apply(&dir, cfg("x", json!({"k": "draft"}))).unwrap();
    let mut ed = Editor::open(&dir, fx.ctx.clone(), PortTypes::default()).unwrap();
    ed.apply(cfg("x", json!({"k": "other-process"}))).unwrap();
    drop(ed);
    c5.merge_now(&dir).unwrap().unwrap();
    assert_eq!(
        live(&fx, &dir).blocks[0].config,
        json!({"k": "other-process"})
    );
}

#[test]
fn ad17_merges_into_one_workflow_queue_up_and_two_workflows_do_not_wait() {
    let fx = Fx::new();
    let (a, b) = (fx.wf("a"), fx.wf("b"));
    // Both chats add a block with the same id: only a lock that makes the second one see the
    // first one's result gives them two different ids.
    let add = |chat: &ChatFlow, dir: &Path, title: &str| {
        chat.apply(
            dir,
            C::AddBlock {
                kind: "process".into(),
                position: Position::default(),
            },
        )
        .unwrap();
        let id = chat
            .workflow(dir)
            .unwrap()
            .blocks
            .last()
            .unwrap()
            .id
            .clone();
        chat.apply(
            dir,
            C::RenameBlock {
                id,
                title: title.into(),
            },
        )
        .unwrap();
    };
    let (c1, c2, c3) = (fx.chat("c1"), fx.chat("c2"), fx.chat("c3"));
    add(&c1, &a, "uno");
    add(&c2, &a, "dos");
    add(&c3, &b, "tres");
    assert_eq!(
        c1.workflow(&a).unwrap().blocks.last().unwrap().id,
        c2.workflow(&a).unwrap().blocks.last().unwrap().id
    );

    // The first merge into `a` stops inside the lock until the test lets it go.
    let (entered_tx, entered_rx) = channel::<PathBuf>();
    let (go_tx, go_rx) = channel::<()>();
    let go_rx = Arc::new(Mutex::new(go_rx));
    let first = Arc::new(Mutex::new(true));
    let tx: Mutex<Sender<PathBuf>> = Mutex::new(entered_tx);
    let a2 = a.clone();
    fx.hub.set_merge_hook(move |dir| {
        tx.lock().unwrap().send(dir.to_owned()).unwrap();
        let mut first = first.lock().unwrap();
        if dir == a2 && *first {
            *first = false;
            drop(first);
            go_rx.lock().unwrap().recv().unwrap();
        }
    });
    let (c1, c2, c3) = (Arc::new(c1), Arc::new(c2), Arc::new(c3));
    let (t1, t2) = (
        {
            let c = c1.clone();
            let a = a.clone();
            thread::spawn(move || c.merge_now(&a))
        },
        {
            let c = c2.clone();
            let a = a.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(50));
                c.merge_now(&a)
            })
        },
    );
    assert_eq!(
        entered_rx.recv().unwrap(),
        a,
        "one merge holds the lock of `a`"
    );
    // `b` is not held up by it.
    c3.merge_now(&b).unwrap().unwrap();
    assert_eq!(live(&fx, &b).blocks.len(), 3);
    assert_eq!(
        entered_rx.recv().unwrap(),
        b,
        "the merge into `b` went through the hook"
    );
    // The second merge into `a` is still waiting at the lock: it never reached the hook.
    thread::sleep(Duration::from_millis(200));
    assert!(
        entered_rx.try_recv().is_err(),
        "a second merge got into `a` while one held it"
    );
    assert_eq!(
        live(&fx, &a).blocks.len(),
        2,
        "the merge into `a` has not happened yet"
    );
    go_tx.send(()).unwrap();
    t1.join().unwrap().unwrap().unwrap();
    t2.join().unwrap().unwrap().unwrap();
    let now = live(&fx, &a);
    assert_eq!(
        now.blocks.len(),
        4,
        "both blocks, none lost and none doubled"
    );
    let mut ids: Vec<&str> = now.blocks.iter().map(|b| b.id.as_str()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 4, "the second one's id was changed: {ids:?}");
    assert_eq!(now.revision, 2, "up by exactly two");
}
