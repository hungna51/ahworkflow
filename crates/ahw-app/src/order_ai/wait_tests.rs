//! An order session nobody watches (G19-202 to G19-204): a work card is refused by itself,
//! a question keeps waiting, and the session is given the Python that was found.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ahw_core::claude::guard::Folder;
use ahw_core::claude::{Cli, Pipe};
use ahw_core::context::Context;
use ahw_core::donai::board::State;
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::settings::Settings;
use ahw_core::donai::teams::{PluginRun, Ran, RunError};
use dioxus::prelude::*;
use serde_json::{Value, json};

use super::hub::{OrderAi, Session};
use super::{AiPane, PaneAct, PaneView, Status};
use crate::assistant::ClaudeStatus;

struct Plugin;

impl PluginRun for Plugin {
    fn run(&self, args: &[&str], _: &Value, _: Duration) -> Result<Ran, RunError> {
        let out = match args.last().copied().unwrap_or_default() {
            "doc-don" => json!({"result": {"ma": "AB-7", "do_kho": "5"}}),
            _ => json!({"result": {"tep": []}}),
        };
        Ok(Ran {
            code: Some(0),
            stdout: out.to_string(),
            stderr: String::new(),
        })
    }
}

#[derive(Default)]
struct Seen {
    args: Vec<Vec<String>>,
    env: Vec<Vec<(String, String)>>,
    sent: Vec<Value>,
}

/// Sends `requests`, then ends the turn once the last one is answered.
struct FakeCli(Arc<Mutex<Seen>>, Vec<Value>);

struct FakePipe(Arc<Mutex<Seen>>, Vec<Value>, VecDeque<String>);

impl Cli for FakeCli {
    fn open(&self, args: &[String], _: &Path) -> Result<Box<dyn Pipe>, String> {
        self.0.lock().unwrap().args.push(args.to_vec());
        Ok(Box::new(FakePipe(
            Arc::clone(&self.0),
            self.1.clone(),
            VecDeque::new(),
        )))
    }

    fn open_with_env(
        &self,
        args: &[String],
        cwd: &Path,
        env: &[(String, String)],
    ) -> Result<Box<dyn Pipe>, String> {
        self.0.lock().unwrap().env.push(env.to_vec());
        self.open(args, cwd)
    }
}

impl Pipe for FakePipe {
    fn send(&mut self, line: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        if v["request"]["subtype"] == "initialize" {
            self.2.push_back(
                json!({"type": "control_response", "response":
                    {"subtype": "success", "request_id": v["request_id"], "response": {}}})
                .to_string(),
            );
        }
        if v["type"] == "user" {
            self.2.extend(self.1.iter().map(Value::to_string));
        }
        let last = self.1.last().map(|r| r["request_id"].clone());
        if v["type"] == "control_response" && Some(&v["response"]["request_id"]) == last.as_ref() {
            self.2.push_back(
                json!({"type": "result", "is_error": false, "session_id": "s", "result": "xong"})
                    .to_string(),
            );
        }
        self.0.lock().unwrap().sent.push(v);
        Ok(())
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        let line = self.2.pop_front();
        if line.is_none() {
            std::thread::sleep(wait.min(Duration::from_millis(10)));
        }
        Ok(line)
    }
}

struct Rig {
    dir: tempfile::TempDir,
    hub: Arc<OrderAi>,
    session: Arc<Session>,
    seen: Arc<Mutex<Seen>>,
    /// The folders each search of Python had to keep out.
    searched: Arc<Mutex<Vec<Vec<PathBuf>>>>,
}

impl Rig {
    fn new(requests: Vec<Value>, python: Option<PathBuf>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let hub = OrderAi::new(&data, Context::default()).unwrap();
        let seen: Arc<Mutex<Seen>> = Arc::default();
        let searched: Arc<Mutex<Vec<Vec<PathBuf>>>> = Arc::default();
        let s = Arc::clone(&seen);
        hub.fake(
            Arc::new(|| ClaudeStatus::Ready {
                program: "claude".into(),
                version: "2.1.337".into(),
            }),
            Arc::new(move |_| Arc::new(FakeCli(Arc::clone(&s), requests.clone())) as Arc<dyn Cli>),
            true,
        );
        let kept = Arc::clone(&searched);
        hub.set_python(Arc::new(move |forbidden: &[PathBuf]| {
            kept.lock().unwrap().push(forbidden.to_vec());
            python.clone()
        }));
        hub.set_work_wait(Duration::from_millis(300));
        let order = OrderRef {
            plugin: "teams".into(),
            source: "Đơn".into(),
            id: "7".into(),
        };
        let session = hub.session(order, "AB-7", Arc::new(Plugin));
        Self {
            dir,
            hub,
            session,
            seen,
            searched,
        }
    }

    fn until(&self, what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < end, "timed out: {what}");
            self.hub.pump();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn answered(&self, id: &str) -> Option<Value> {
        (self.seen.lock().unwrap().sent.iter())
            .find(|v| v["response"]["request_id"] == id)
            .map(|v| v["response"]["response"].clone())
    }

    fn key(&self) -> String {
        self.session.order().key()
    }
}

fn pane(view: PaneView) -> String {
    #[component]
    fn Root(view: PaneView) -> Element {
        rsx! { AiPane { view, input: String::new(), on: move |_: PaneAct| {} } }
    }
    let mut dom = VirtualDom::new_with_props(Root, RootProps { view });
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn g19_202_a_refused_card_leaves_nothing_waiting() {
    let rig = Rig::new(
        vec![
            json!({"type": "control_request", "request_id": "p1", "request": {
            "subtype": "can_use_tool", "tool_name": "Bash", "tool_use_id": "t1",
            "input": {"command": "rm a"}}}),
        ],
        None,
    );
    rig.hub.post(&rig.session, "làm").unwrap();
    rig.until("answered", || rig.answered("p1").is_some());
    assert_eq!(rig.answered("p1").unwrap()["behavior"], "deny");
    rig.until("over", || {
        let view = rig.hub.view(&rig.session);
        !view.running && rig.hub.board_state(&rig.key()) == Some(State::Done)
    });
    let view = rig.hub.view(&rig.session);
    assert!(view.cards.is_empty());
    assert_eq!(view.status, Status::Idle);
    assert!(rig.hub.waiting().is_empty());
    let h = pane(view);
    assert!(h.contains("Hết giờ chờ, coi như từ chối"), "{h}");
    assert!(!h.contains("Đang chờ bạn"), "{h}");
}

#[test]
fn g19_203_a_question_keeps_waiting() {
    let rig = Rig::new(
        vec![
            json!({"type": "control_request", "request_id": "q1", "request": {
            "subtype": "mcp_message", "server_name": "ahw", "message": {
                "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
                    "name": "ask_user", "arguments": {"questions": [{
                        "title": "Vật liệu", "question": "Dùng thép nào?",
                        "options": [{"label": "SS400"}, {"label": "SUS304"}]}]}}}}}),
        ],
        None,
    );
    rig.hub.post(&rig.session, "làm").unwrap();
    rig.until("card", || !rig.hub.view(&rig.session).cards.is_empty());
    std::thread::sleep(Duration::from_millis(900));
    rig.hub.pump();
    let view = rig.hub.view(&rig.session);
    assert_eq!(view.cards.len(), 1);
    assert_eq!(view.status, Status::ForYou);
    assert!(rig.answered("q1").is_none());
    rig.hub.act(&rig.session, PaneAct::Stop).unwrap();
    rig.until("stopped", || !rig.hub.view(&rig.session).running);
}

#[test]
fn g19_204_the_session_is_given_the_python_that_was_found() {
    let tools = tempfile::tempdir().unwrap();
    let read = tempfile::tempdir().unwrap();
    let python = tempfile::tempdir().unwrap();
    let exe = python.path().join("python.exe");
    let rig = Rig::new(
        vec![
            json!({"type": "control_request", "request_id": "h1", "request": {
            "subtype": "hook_callback", "tool_use_id": "h1", "input": {
                "tool_name": "Bash", "tool_input": {
                    "command": format!("\"{}\" x.py", exe.to_string_lossy().replace('\\', "/"))}}}}),
        ],
        Some(exe.clone()),
    );
    let data = rig.dir.path().join("data");
    for (path, write) in [(tools.path(), true), (read.path(), false)] {
        let folder = Folder {
            path: path.to_owned(),
            write,
        };
        Settings::add_folder(&data, folder).unwrap();
    }
    rig.hub.post(&rig.session, "làm").unwrap();
    rig.until("answered", || rig.answered("h1").is_some());
    // By its full path it is judged as `python`: no card.
    assert_eq!(rig.answered("h1"), Some(json!({})));
    let searched = rig.searched.lock().unwrap().clone();
    let last = searched.last().unwrap();
    assert!(last.contains(&data), "{last:?}");
    assert!(last.contains(&tools.path().to_owned()), "{last:?}");
    assert!(!last.contains(&read.path().to_owned()), "{last:?}");
    let seen = rig.seen.lock().unwrap();
    let path = &seen.env[0].iter().find(|(k, _)| k == "PATH").unwrap().1;
    assert_eq!(
        std::env::split_paths(path).next().unwrap(),
        python.path(),
        "{path}"
    );
    assert!(
        seen.args[0].iter().any(|a| a.contains("python -I")),
        "{:?}",
        seen.args[0]
    );
}
