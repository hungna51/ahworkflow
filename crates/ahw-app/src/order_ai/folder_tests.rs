//! The folders of Settings in the order session, its instructions, and "Dừng" on a permission
//! card (G19-162 to G19-165).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ahw_core::assistant::session::{Line, SessionEvent as E};
use ahw_core::claude::guard::Folder;
use ahw_core::claude::{Cli, Pipe};
use ahw_core::context::Context;
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::settings::Settings;
use ahw_core::donai::teams::{PluginRun, Ran, RunError};
use dioxus::prelude::*;
use serde_json::{Value, json};

use super::hub::{OrderAi, Session};
use super::{AiPane, PaneAct, PaneView, Status};
use crate::assistant::ClaudeStatus;
use crate::donai_settings::{DonaiChange, DonaiForm, DonaiView, apply};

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

/// The command lines of the processes and what was written to them.
#[derive(Default)]
struct Seen {
    args: Vec<Vec<String>>,
    sent: Vec<Value>,
}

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
        _: &[(String, String)],
    ) -> Result<Box<dyn Pipe>, String> {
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
}

impl Rig {
    fn new(requests: Vec<Value>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let hub = OrderAi::new(&data, Context::default()).unwrap();
        let seen: Arc<Mutex<Seen>> = Arc::default();
        let s = Arc::clone(&seen);
        hub.fake(
            Arc::new(|| ClaudeStatus::Ready {
                program: "claude".into(),
                version: "2.1.337".into(),
            }),
            Arc::new(move |_| Arc::new(FakeCli(Arc::clone(&s), requests.clone())) as Arc<dyn Cli>),
            true,
        );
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
        }
    }

    fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    fn until(&self, what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < end, "timed out: {what}");
            self.hub.pump();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The hook's answer to request `id`.
    fn answer(&self, id: &str) -> Option<Value> {
        (self.seen.lock().unwrap().sent.iter())
            .find(|v| v["response"]["request_id"] == id)
            .map(|v| v["response"]["response"].clone())
    }
}

fn hook(id: &str, tool: &str, input: Value) -> Value {
    json!({"type": "control_request", "request_id": id, "request": {
        "subtype": "hook_callback", "tool_use_id": id,
        "input": {"tool_name": tool, "tool_input": input}}})
}

fn folder(path: &Path, write: bool) -> Folder {
    Folder {
        path: path.to_owned(),
        write,
    }
}

fn done() -> Value {
    json!({"type": "result", "is_error": false, "session_id": "s", "result": "xong"})
}

#[test]
fn g19_162_the_session_gets_the_folders_of_settings() {
    let skills = tempfile::tempdir().unwrap();
    let tool = tempfile::tempdir().unwrap();
    let file = skills
        .path()
        .join("SKILL.md")
        .to_string_lossy()
        .into_owned();
    let rig = Rig::new(vec![
        hook("h1", "Read", json!({"file_path": file})),
        hook("h2", "Write", json!({"file_path": file})),
        done(),
    ]);
    Settings::add_folder(&rig.data(), folder(skills.path(), false)).unwrap();
    Settings::add_folder(&rig.data(), folder(tool.path(), true)).unwrap();
    rig.hub.post(&rig.session, "làm").unwrap();
    rig.until("answered", || rig.answer("h2").is_some());
    assert_eq!(rig.answer("h1"), Some(json!({})));
    assert_eq!(
        rig.answer("h2").unwrap()["hookSpecificOutput"]["permissionDecision"],
        "ask"
    );
    let args = rig.seen.lock().unwrap().args[0].clone();
    for dir in [skills.path(), tool.path()] {
        let dir = dir.display().to_string();
        assert!(
            args.windows(2).any(|w| w[0] == "--add-dir" && w[1] == dir),
            "{dir}: {args:?}"
        );
    }
}

#[test]
fn g19_163_the_session_is_told_the_order_is_accepted_and_its_files_are_here() {
    let skills = tempfile::tempdir().unwrap();
    let rig = Rig::new(vec![done()]);
    Settings::add_folder(&rig.data(), folder(skills.path(), false)).unwrap();
    rig.hub.post(&rig.session, "làm").unwrap();
    rig.until("started", || !rig.seen.lock().unwrap().args.is_empty());
    let args = rig.seen.lock().unwrap().args[0].clone();
    let at = args
        .iter()
        .position(|a| a == "--append-system-prompt")
        .unwrap();
    let system = &args[at + 1];
    for part in [
        "đã được nhận",
        "đã được tải sẵn vào thư mục đang làm",
        "không chạy --nhan-don",
        "chép gói check vào thư mục đang làm trước khi gọi mcp__ahw__gui_check",
        "đường dẫn đầy đủ",
        &skills.path().display().to_string(),
        "chỉ đọc",
    ] {
        assert!(system.contains(part), "{part}: {system}");
    }
    assert!(!system.contains('\n'), "{system}");
}

#[test]
fn g19_164_the_settings_page_lists_the_folders_and_changes_them() {
    fn page() -> Element {
        let settings = Settings {
            folders: vec![Folder {
                path: "D:/skills".into(),
                write: false,
            }],
            ..Settings::default()
        };
        let view = DonaiView {
            settings,
            asking: false,
            found: vec![],
            error: None,
        };
        rsx! { DonaiForm { view, on: move |_| {} } }
    }
    let mut dom = VirtualDom::new(page);
    dom.rebuild_in_place();
    let h = dioxus_ssr::render(&dom);
    for part in [
        "Thư mục phiên đơn được dùng",
        "D:/skills",
        "chỉ đọc",
        "đọc và ghi",
        "data-role=\"donai-add-folder\"",
        "Bỏ D:/skills",
    ] {
        assert!(h.contains(part), "{part}: {h}");
    }

    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let picked = tempfile::tempdir().unwrap();
    let path = picked.path().to_owned();
    apply(&data, &DonaiChange::AddFolder(path.clone())).unwrap();
    // A new entry only reads.
    assert_eq!(Settings::load(&data).folders, [folder(&path, false)]);
    apply(&data, &DonaiChange::FolderMode(path.clone(), true)).unwrap();
    assert_eq!(Settings::load(&data).folders, [folder(&path, true)]);
    apply(&data, &DonaiChange::DropFolder(path)).unwrap();
    assert!(Settings::load(&data).folders.is_empty());
    let why = apply(&data, &DonaiChange::AddFolder(data.clone()));
    assert!(why.is_err());
}

#[test]
fn g19_165_stop_on_a_permission_card_leaves_no_waiting_line() {
    let rig = Rig::new(vec![
        json!({"type": "control_request", "request_id": "p1", "request": {
            "subtype": "can_use_tool", "tool_name": "Bash", "tool_use_id": "t1",
            "input": {"command": "rm a"}}}),
    ]);
    rig.hub.post(&rig.session, "làm").unwrap();
    rig.until("card", || !rig.hub.view(&rig.session).cards.is_empty());
    rig.hub.act(&rig.session, PaneAct::Stop).unwrap();
    rig.until("stopped", || {
        let view = rig.hub.view(&rig.session);
        !view.running && view.status != Status::ForYou
    });
    let view = rig.hub.view(&rig.session);
    let asked = |l: &Line| matches!(&l.event, E::Confirm { state, .. } if state == "asked");
    assert!(view.lines.iter().any(asked), "{:?}", view.lines);
    let h = pane(view);
    assert!(h.contains("Đã dừng"), "{h}");
    assert!(!h.contains("Đang chờ bạn"), "{h}");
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
