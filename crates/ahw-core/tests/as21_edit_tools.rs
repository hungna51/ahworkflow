//! G5d1 D5: the assistant's tools that edit a workflow go through the `Editor` the app holds
//! open, as the assistant (AS-21), so the user's Undo undoes them (AS-22).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ahw_core::actions::{ActionLog, Actor, Filter};
use ahw_core::assistant::tools::{Host, Tools};
use ahw_core::command::{Command, Editor};
use ahw_core::host;
use ahw_core::model::Position;
use ahw_core::types::PortTypes;
use serde_json::{Value, json};

#[path = "support/tool_rig.rs"]
mod tool_rig;
use tool_rig::{FakeHost, ToolRig, rig};

/// The app's side: one `Editor` per open workflow, shared with whoever asks.
struct EditHost {
    inner: Arc<FakeHost>,
    rig: ToolRig,
    editors: Mutex<HashMap<String, Arc<Mutex<Editor>>>>,
}

impl Host for EditHost {
    fn engine(&self, workflow: &str) -> Result<Arc<host::Host>, String> {
        self.inner.engine(workflow)
    }
    fn open_workflow(&self, workflow: &str) -> Result<(), String> {
        self.inner.open_workflow(workflow)
    }
    fn editor(&self, workflow: &str) -> Result<Arc<Mutex<Editor>>, String> {
        let mut editors = self.editors.lock().unwrap();
        if let Some(ed) = editors.get(workflow) {
            return Ok(Arc::clone(ed));
        }
        let dir = self.rig.dir.path().join("workflows").join(workflow);
        let ed = Editor::open(&dir, self.rig.ctx.clone(), PortTypes::default())
            .map_err(|e| e.to_string())?;
        Ok(Arc::clone(
            editors
                .entry(workflow.to_owned())
                .or_insert_with(|| Arc::new(Mutex::new(ed))),
        ))
    }
}

struct Rig {
    host: Arc<EditHost>,
    tools: Tools,
}

fn setup() -> Rig {
    let r = rig();
    let host = Arc::new(EditHost {
        inner: Arc::clone(&r.host),
        rig: r,
        editors: Mutex::default(),
    });
    let tools = Tools::new(
        host.rig.ctx.clone(),
        host.rig.dir.path(),
        Arc::clone(&host) as Arc<dyn Host>,
    )
    .with_env(|_| None);
    Rig { host, tools }
}

impl Rig {
    fn call(&self, name: &str, args: Value) -> Result<Value, String> {
        let mut args = args;
        args["workflow"] = json!("wf");
        self.tools.call(name, &args)
    }
    fn editor(&self) -> Arc<Mutex<Editor>> {
        self.host.editor("wf").unwrap()
    }
    fn blocks(&self) -> Vec<String> {
        let ed = self.editor();
        let ed = ed.lock().unwrap();
        ed.workflow().blocks.iter().map(|b| b.id.clone()).collect()
    }
    /// `(by, command)` of every line of `actions.jsonl`, oldest first.
    fn lines(&self) -> Vec<(Actor, String)> {
        let mut list = ActionLog::open(self.host.rig.dir.path()).read(&Filter::default());
        list.reverse();
        list.into_iter().map(|a| (a.by, a.command)).collect()
    }
}

#[test]
fn as21_each_edit_tool_changes_the_workflow_and_writes_one_assistant_line() {
    let r = setup();
    assert_eq!(
        r.call("add_block", json!({"kind": "ai"})).unwrap()["block"],
        "ai-1"
    );
    assert_eq!(
        r.call("add_block", json!({"kind": "ai"})).unwrap()["block"],
        "ai-2"
    );
    assert_eq!(r.blocks(), ["a", "b", "ai-1", "ai-2"]);

    r.call("rename_block", json!({"block": "ai-1", "title": "Hỏi"}))
        .unwrap();
    r.call("move_block", json!({"block": "ai-1", "x": 10.0, "y": 20.0}))
        .unwrap();
    r.call("connect", json!({"from": "ai-1.out", "to": "ai-2.in"}))
        .unwrap();
    r.call("assign_model", json!({"block": "ai-1", "model": "m1"}))
        .unwrap();
    r.call(
        "set_block_config",
        json!({"block": "ai-1", "config": {"prompt": "hi"}}),
    )
    .unwrap();
    {
        let ed = r.editor();
        let ed = ed.lock().unwrap();
        let wf = ed.workflow();
        let b = wf.blocks.iter().find(|b| b.id == "ai-1").unwrap();
        assert_eq!(b.title, "Hỏi");
        assert_eq!(b.position, Position { x: 10.0, y: 20.0 });
        // A partial config keeps the keys it does not name.
        assert_eq!(b.config["prompt"], "hi");
        assert_eq!(b.config["model"], "m1");
        assert_eq!(wf.wires.len(), 1);
    }
    r.call("disconnect", json!({"from": "ai-1.out", "to": "ai-2.in"}))
        .unwrap();
    r.call("remove_block", json!({"block": "ai-2"})).unwrap();
    assert_eq!(r.blocks(), ["a", "b", "ai-1"]);

    // The file on disk is the editor's workflow.
    let file =
        std::fs::read_to_string(r.host.rig.dir.path().join("workflows/wf/workflow.json")).unwrap();
    assert!(file.contains("Hỏi") && !file.contains("ai-2"));

    let commands = [
        "add_block",
        "add_block",
        "rename_block",
        "move_block",
        "connect",
        "assign_model",
        "set_block_config",
        "disconnect",
        "remove_block",
    ];
    assert_eq!(
        r.lines(),
        commands.map(|c| (Actor::Assistant, c.to_owned()))
    );
}

#[test]
fn as21_bad_requests_name_the_problem_and_change_nothing() {
    let r = setup();
    for (tool, args, word) in [
        ("remove_block", json!({"block": "zz"}), "zz"),
        ("rename_block", json!({"block": "zz", "title": "t"}), "zz"),
        ("add_block", json!({"kind": "nope"}), "nope"),
        ("assign_model", json!({"block": "a", "model": "m1"}), "a"),
        (
            "set_block_config",
            json!({"block": "a", "config": 3}),
            "config",
        ),
        ("add_block", json!({}), "kind"),
    ] {
        let err = r.call(tool, args).unwrap_err();
        assert!(err.contains(word), "{tool}: {err}");
    }
    r.call("add_block", json!({"kind": "ai"})).unwrap();
    let err = r
        .call("assign_model", json!({"block": "ai-1", "model": "ghost"}))
        .unwrap_err();
    assert!(err.contains("ghost"), "{err}");
    let err = r
        .tools
        .call("add_block", &json!({"workflow": "nope", "kind": "ai"}))
        .unwrap_err();
    assert!(err.contains("nope"), "{err}");
    assert_eq!(r.blocks(), ["a", "b", "ai-1"]);
}

#[test]
fn as22_one_undo_of_the_editor_takes_back_one_add_block() {
    let r = setup();
    r.call("add_block", json!({"kind": "ai"})).unwrap();
    // A title makes a second edit, yet it is still one step.
    r.call("add_block", json!({"kind": "ai", "title": "Hai"}))
        .unwrap();
    assert_eq!(r.blocks(), ["a", "b", "ai-1", "ai-2"]);
    let ed = r.editor();
    assert!(ed.lock().unwrap().undo().unwrap());
    assert_eq!(r.blocks(), ["a", "b", "ai-1"]);
    assert!(ed.lock().unwrap().undo().unwrap());
    assert_eq!(r.blocks(), ["a", "b"]);
    assert!(ed.lock().unwrap().redo().unwrap());
    assert_eq!(r.blocks(), ["a", "b", "ai-1"]);
}

#[test]
fn as22_undo_and_redo_tools_give_the_same_result_as_the_editor() {
    let r = setup();
    r.call("add_block", json!({"kind": "ai"})).unwrap();
    // The user's own edit is in the same history.
    r.editor()
        .lock()
        .unwrap()
        .apply(Command::MoveBlock {
            id: "ai-1".into(),
            position: Position { x: 5.0, y: 5.0 },
        })
        .unwrap();

    assert_eq!(r.call("undo", json!({})).unwrap()["undone"], true);
    let pos = |r: &Rig| {
        let ed = r.editor();
        let ed = ed.lock().unwrap();
        ed.workflow().blocks[2].position
    };
    assert_ne!(pos(&r), Position { x: 5.0, y: 5.0 });
    assert_eq!(r.call("undo", json!({})).unwrap()["undone"], true);
    assert_eq!(r.blocks(), ["a", "b"]);
    assert_eq!(r.call("undo", json!({})).unwrap()["undone"], false);

    assert_eq!(r.call("redo", json!({})).unwrap()["redone"], true);
    assert_eq!(r.blocks(), ["a", "b", "ai-1"]);
    assert_eq!(r.call("redo", json!({})).unwrap()["redone"], true);
    assert_eq!(pos(&r), Position { x: 5.0, y: 5.0 });
    assert_eq!(r.call("redo", json!({})).unwrap()["redone"], false);

    // The undo and redo the assistant ran are its own lines; the user's edit stays the user's.
    let by = r.lines();
    assert_eq!(by[1], (Actor::User, "move_block".to_owned()));
    assert!(
        by[2..]
            .iter()
            .all(|(by, c)| *by == Actor::Assistant && (c == "undo" || c == "redo"))
    );
}

#[test]
fn as21_a_host_without_an_editor_says_so() {
    let r = rig();
    let err = r
        .tools
        .call("add_block", &json!({"workflow": "wf", "kind": "ai"}))
        .unwrap_err();
    assert!(err.contains("wf"), "{err}");
}
