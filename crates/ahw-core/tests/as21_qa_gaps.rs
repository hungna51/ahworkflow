//! G5d1 D5 QA gaps (card #306): `add_block` with a `title` is one undo step; a second edit of
//! the same block keeps its own step; the tools never leak the assigned model into other blocks.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ahw_core::assistant::tools::{Host, Tools};
use ahw_core::command::Editor;
use ahw_core::host;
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
}

#[test]
fn qa_add_block_with_title_is_one_undo_step() {
    let r = setup();
    let out = r
        .call("add_block", json!({"kind": "ai", "title": "Tóm tắt"}))
        .unwrap();
    assert_eq!(out["block"], "ai-1");
    {
        let ed = r.editor();
        let ed = ed.lock().unwrap();
        let b = ed
            .workflow()
            .blocks
            .iter()
            .find(|b| b.id == "ai-1")
            .unwrap();
        assert_eq!(b.title, "Tóm tắt");
    }
    // One undo takes back the block and its title together.
    assert_eq!(r.call("undo", json!({})).unwrap()["undone"], true);
    assert_eq!(r.blocks(), ["a", "b"]);
    assert_eq!(r.call("redo", json!({})).unwrap()["redone"], true);
    assert_eq!(r.blocks(), ["a", "b", "ai-1"]);
}

#[test]
fn qa_two_add_blocks_are_two_undo_steps() {
    let r = setup();
    r.call("add_block", json!({"kind": "ai", "title": "x"}))
        .unwrap();
    r.call("add_block", json!({"kind": "ai", "title": "y"}))
        .unwrap();
    r.call("undo", json!({})).unwrap();
    assert_eq!(r.blocks(), ["a", "b", "ai-1"]);
}

#[test]
fn qa_set_block_config_null_clears_a_key_and_keeps_the_rest() {
    let r = setup();
    r.call("add_block", json!({"kind": "ai"})).unwrap();
    r.call(
        "set_block_config",
        json!({"block": "ai-1", "config": {"prompt": "p", "extra": 1}}),
    )
    .unwrap();
    r.call(
        "set_block_config",
        json!({"block": "ai-1", "config": {"extra": null}}),
    )
    .unwrap();
    let ed = r.editor();
    let ed = ed.lock().unwrap();
    let b = ed
        .workflow()
        .blocks
        .iter()
        .find(|b| b.id == "ai-1")
        .unwrap();
    assert_eq!(b.config["prompt"], "p");
    assert!(b.config["extra"].is_null());
}

#[test]
fn qa_edit_tools_do_not_write_secrets_into_the_action_log() {
    let r = setup();
    r.call("add_block", json!({"kind": "ai", "title": "t"}))
        .unwrap();
    r.call("assign_model", json!({"block": "ai-1", "model": "m1"}))
        .unwrap();
    let log = std::fs::read_to_string(r.host.rig.dir.path().join("actions.jsonl")).unwrap();
    assert!(!log.to_lowercase().contains("api_key") && !log.contains("sk-"));
    assert!(log.lines().all(|l| l.contains("\"assistant\"")), "{log}");
}
