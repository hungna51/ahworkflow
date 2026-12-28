//! G19 batch 3, part 2 in the window: the intake service, the usage limit, the settings page,
//! the bell row and the status table (G19-130 to G19-135). Claude Code and the Teams plugin
//! are fakes; nothing leaves the machine.

use std::collections::{BTreeSet, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ahw_core::claude::{Cli, Pipe};
use ahw_core::context::Context;
use ahw_core::donai::board::State;
use ahw_core::donai::inbox::{Inbox, Notice, NoticeKind};
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::settings::{Person, Settings};
use ahw_core::donai::teams::{PluginRun, Ran, RunError};
use dioxus::prelude::*;
use serde_json::{Value, json};

use super::hub::OrderAi;
use super::intake::{POLL_MS, Service};
use super::table::{StatusTable, table_rows};
use crate::assistant::ClaudeStatus;
use crate::bell::{Bell, BellMenu, Row};
use crate::donai_settings::{DonaiChange, DonaiForm, DonaiView, apply};

const ON: u64 = 1_800_000_000_000;

#[derive(Default)]
struct Plugin {
    tin: Mutex<Vec<Value>>,
}

impl Plugin {
    /// The next read gives this message, from the allowed account of the workflow.
    fn say(&self, id: &str, text: &str, at_ms: u64) {
        *self.tin.lock().unwrap() = vec![json!({"id": id, "nguon": "Đơn", "don": "7",
            "ma": "AB-7", "nguoi_id": "po", "nguoi": "Chủ Đơn", "noi_dung": text,
            "luc_ms": at_ms, "tep": []})];
    }
}

impl PluginRun for Plugin {
    fn run(&self, args: &[&str], _: &Value, _: Duration) -> Result<Ran, RunError> {
        let command = args.last().copied().unwrap_or_default();
        let out = if args.contains(&"nhan-viec") {
            json!({"ai": {"id": "ai", "ten": "Máy AI"}, "chu": {"id": "po", "ten": "Chủ Đơn"},
                "tin": *self.tin.lock().unwrap(), "giao": [], "moc": null, "loi": []})
        } else {
            match command {
                "doc-don" => {
                    json!({"result": {"ma": "AB-7", "do_kho": "5", "nguoi_check": "Người Kiểm"}})
                }
                "tai-tep" => json!({"result": {"tep": []}}),
                _ => json!({"result": {"tin": []}}),
            }
        };
        Ok(Ran {
            code: Some(0),
            stdout: out.to_string(),
            stderr: String::new(),
        })
    }
}

/// What the fake Claude Code does with a message.
#[derive(Default)]
struct Script {
    /// The text of every user message.
    asked: Mutex<Vec<String>>,
    finish: AtomicBool,
    /// Refused for the usage limit, which opens again at this second.
    limit: Mutex<Option<u64>>,
}

struct FakeCli(Arc<Script>);

struct FakePipe(Arc<Script>, VecDeque<String>, bool);

impl Cli for FakeCli {
    fn open(&self, _: &[String], _: &Path) -> Result<Box<dyn Pipe>, String> {
        Ok(Box::new(FakePipe(self.0.clone(), VecDeque::new(), false)))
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
            self.1.push_back(
                json!({"type": "control_response", "response":
                    {"subtype": "success", "request_id": v["request_id"], "response": {}}})
                .to_string(),
            );
        }
        if v["type"] == "user" {
            let text = v["message"]["content"]
                .as_array()
                .and_then(|a| a.last())
                .and_then(|c| c["text"].as_str())
                .unwrap_or_default();
            self.0.asked.lock().unwrap().push(text.to_owned());
            self.2 = true;
            if let Some(at) = *self.0.limit.lock().unwrap() {
                self.2 = false;
                self.1.push_back(
                    json!({"type": "rate_limit_event",
                        "rate_limit_info": {"status": "rejected", "resetsAt": at}})
                    .to_string(),
                );
                self.1.push_back(
                    json!({"type": "result", "is_error": true, "session_id": "s",
                        "result": "usage limit reached"})
                    .to_string(),
                );
            }
        }
        Ok(())
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        if let Some(l) = self.1.pop_front() {
            return Ok(Some(l));
        }
        if self.2 && self.0.finish.load(Ordering::SeqCst) {
            self.2 = false;
            return Ok(Some(
                json!({"type": "result", "is_error": false, "session_id": "s", "result": "xong"})
                    .to_string(),
            ));
        }
        std::thread::sleep(wait.min(Duration::from_millis(10)));
        Ok(None)
    }
}

fn order() -> OrderRef {
    OrderRef {
        plugin: "teams".into(),
        source: "Đơn".into(),
        id: "7".into(),
    }
}

struct Rig {
    dir: tempfile::TempDir,
    hub: Arc<OrderAi>,
    plugin: Arc<Plugin>,
    script: Arc<Script>,
    service: Service,
    posted: Mutex<Vec<String>>,
}

impl Rig {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let hub = OrderAi::new(dir.path(), Context::default()).unwrap();
        let script: Arc<Script> = Arc::default();
        script.finish.store(true, Ordering::SeqCst);
        let s = Arc::clone(&script);
        hub.fake(
            Arc::new(|| ClaudeStatus::Ready {
                program: "claude".into(),
                version: "2.1.337".into(),
            }),
            Arc::new(move |_| Arc::new(FakeCli(Arc::clone(&s))) as Arc<dyn Cli>),
            true,
        );
        Settings::turn_on(dir.path(), ON).unwrap();
        let service = Service::new(dir.path(), Arc::clone(&hub));
        Self {
            dir,
            hub,
            plugin: Arc::default(),
            script,
            service,
            posted: Mutex::default(),
        }
    }

    fn tick(&self, now: u64) {
        let plugin = Arc::clone(&self.plugin) as Arc<dyn PluginRun>;
        self.service
            .tick(now, Some(("teams".into(), plugin)), &mut |text| {
                self.posted.lock().unwrap().push(text.to_owned());
                Ok(())
            });
        self.hub.pump();
    }

    fn until(&self, what: &str, now: u64, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < end, "timed out: {what}");
            self.tick(now);
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn asked(&self) -> Vec<String> {
        self.script.asked.lock().unwrap().clone()
    }

    fn pending(&self) -> usize {
        Inbox::new(self.dir.path()).pending().len()
    }
}

#[test]
fn g19_130_a_command_from_teams_runs_the_order_once_and_leaves_nothing_behind() {
    let rig = Rig::new();
    rig.plugin.say("m1", "/lamdon", ON + 1);
    rig.until("run", ON + 1000, || {
        !rig.asked().is_empty() && rig.pending() == 0
    });
    rig.tick(ON + 1000 + 2 * POLL_MS);
    std::thread::sleep(Duration::from_millis(100));
    rig.tick(ON + 1000 + 2 * POLL_MS);
    let asked = rig.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].starts_with("/ohta-lamdon AB-7"), "{asked:?}");
}

#[test]
fn g19_131_stop_from_teams_stops_the_running_session() {
    let rig = Rig::new();
    rig.script.finish.store(false, Ordering::SeqCst);
    rig.plugin.say("m1", "/lamdon", ON + 1);
    rig.until("running", ON + 1000, || !rig.asked().is_empty());
    rig.plugin.say("m2", "/dung", ON + 2);
    let later = ON + 1000 + 2 * POLL_MS;
    rig.until("stopped", later, || {
        rig.hub.board_state(&order().key()) == Some(State::Stopped) && rig.pending() == 0
    });
    assert_eq!(rig.asked().len(), 1);
}

#[test]
fn g19_132_a_session_stopped_by_the_limit_waits_and_goes_on_after_the_reset() {
    let rig = Rig::new();
    let resets_ms = ON + 3_600_000;
    *rig.script.limit.lock().unwrap() = Some(resets_ms / 1000);
    rig.plugin.say("m1", "/lamdon", ON + 1);
    rig.until("refused", ON + 1000, || {
        Inbox::new(rig.dir.path())
            .pending()
            .iter()
            .any(|d| d.not_before_ms == resets_ms)
    });
    *rig.script.limit.lock().unwrap() = None;
    for _ in 0..5 {
        rig.tick(ON + 2000);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(rig.asked().len(), 1, "not before the reset");
    assert_eq!(rig.hub.board_state(&order().key()), Some(State::Waiting));
    rig.until("resumed", resets_ms + 1, || {
        rig.asked().len() == 2 && rig.pending() == 0
    });
    assert!(
        rig.asked()[1].contains("/ohta-lamdon AB-7"),
        "{:?}",
        rig.asked()
    );
}

fn render(root: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(root);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn g19_133_the_switch_page_warns_to_turn_it_on_on_one_machine_only() {
    fn off() -> Element {
        let view = DonaiView {
            settings: Settings::default(),
            asking: true,
            found: vec![],
            error: None,
        };
        rsx! { DonaiForm { view, on: move |_| {} } }
    }
    let h = render(off);
    for part in [
        "Cho phép máy này tự nhận và gửi đơn",
        "aria-checked=\"false\"",
        "Chỉ bật ở một máy",
        "Hai máy cùng bật có thể làm và gửi một đơn hai lần",
        "Bật ở máy này",
        ">Hủy</button>",
        "Quyền theo độ khó",
        "Người được giao việc cho AI",
        "Lệnh nhanh trên Teams",
        "/lamdon",
        "Gửi người phụ trách",
        "Giữ ấm đơn đang chờ phản hồi",
    ] {
        assert!(h.contains(part), "{part}: {h}");
    }
}

#[test]
fn g19_233_the_teams_names_of_the_short_names_are_kept_and_shown() {
    fn page() -> Element {
        let view = DonaiView {
            settings: Settings {
                owner_names: "アン = Lê Thị An".into(),
                ..Settings::default()
            },
            asking: false,
            found: vec![],
            error: None,
        };
        rsx! { DonaiForm { view, on: move |_| {} } }
    }
    let h = render(page);
    for part in ["Tên trên Teams của người ở cột 担当者", "アン = Lê Thị An"] {
        assert!(h.contains(part), "{part}: {h}");
    }
    let dir = tempfile::tempdir().unwrap();
    let change = DonaiChange::OwnerNames(" アン = Lê Thị An ".into());
    apply(dir.path(), &change).unwrap();
    assert_eq!(Settings::load(dir.path()).owner_names, "アン = Lê Thị An");
}

#[test]
fn g19_134_a_stranger_at_the_bell_can_be_added_to_the_list() {
    let notice = Notice {
        id: "m1".into(),
        kind: NoticeKind::Stranger,
        who: "Người Lạ".into(),
        code: "AB-7".into(),
        add: Some(Person {
            id: "x".into(),
            name: "Người Lạ".into(),
        }),
    };
    let row = Row::intake(&notice, ON);
    assert!(row.reason.contains("Chưa có quyền"), "{}", row.reason);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("n.json");
    let mut bell = Bell::default();
    bell.push(row);
    bell.save_file(&path, ON);
    assert_eq!(
        Bell::load_file(&path, ON),
        bell,
        "the button survives a restart"
    );
    #[component]
    fn Root(bell: Bell) -> Element {
        rsx! { BellMenu { bell, expanded: true } }
    }
    let mut dom = VirtualDom::new_with_props(Root, RootProps { bell });
    dom.rebuild_in_place();
    let h = dioxus_ssr::render(&dom);
    assert!(h.contains("Người Lạ tag AI ở đơn AB-7"), "{h}");
    assert!(h.contains("Thêm vào danh sách"), "{h}");
}

#[test]
fn g19_135_the_status_table_opens_the_order_of_a_row() {
    let rig = Rig::new();
    rig.plugin.say("m1", "/lamdon", ON + 1);
    rig.until("run", ON + 1000, || {
        !rig.asked().is_empty() && rig.pending() == 0
    });
    let rows = table_rows(rig.dir.path(), ON + 2000, &BTreeSet::new()).unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].code, "AB-7");
    let waiting = BTreeSet::from([order().key()]);
    let rows = table_rows(rig.dir.path(), ON + 2000, &waiting).unwrap();
    assert!(rows[0].state.contains("Chờ bạn trả lời"), "{rows:?}");
    #[component]
    fn Root(rows: Vec<super::table::TableRow>) -> Element {
        rsx! { StatusTable { rows, on_open: move |_| {} } }
    }
    let mut dom = VirtualDom::new_with_props(Root, RootProps { rows });
    dom.rebuild_in_place();
    let h = dioxus_ssr::render(&dom);
    for part in [
        "Đơn",
        "Độ khó",
        "Đang ở",
        "Đã gửi",
        "AB-7",
        "data-role=\"status-row\"",
    ] {
        assert!(h.contains(part), "{part}: {h}");
    }
}
