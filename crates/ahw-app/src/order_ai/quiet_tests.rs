//! G32 part 1 in the app: the heart on a message the AI took, and what the PO sees of the
//! message that says the AI cannot do an order. Claude Code and the Teams plugin are fakes;
//! nothing leaves the machine.

use std::collections::{BTreeSet, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ahw_core::claude::{Cli, Pipe};
use ahw_core::context::Context;
use ahw_core::donai::SendKind;
use ahw_core::donai::board::State;
use ahw_core::donai::inbox::{Inbox, NoticeKind};
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::outbox::{Outbox, Status as Sent};
use ahw_core::donai::settings::Settings;
use ahw_core::donai::teams::{PluginRun, Ran, RunError};
use ahw_core::donai::tools::outbox_dir;
use dioxus::prelude::*;
use serde_json::{Value, json};

use super::hub::OrderAi;
use super::intake::{POLL_MS, Service};
use super::table::{StatusTable, TableRow, table_rows};
use super::{AiPane, PaneAct, PaneView, SendCard, Status};
use crate::assistant::ClaudeStatus;

const ON: u64 = 1_800_000_000_000;

#[derive(Default)]
struct Plugin {
    tin: Mutex<Vec<Value>>,
    giao: Mutex<Vec<Value>>,
    /// Every run but the reads of the feed: the command and what it was given.
    calls: Mutex<Vec<(String, Value)>>,
    /// The reaction is refused.
    no_heart: AtomicBool,
}

impl Plugin {
    fn say(&self, id: &str, who: &str, text: &str) {
        self.tin.lock().unwrap().push(
            json!({"id": id, "nguon": "Đơn", "don": "7", "ma": "AB-7", "nguoi_id": who,
            "nguoi": "Người Giao", "noi_dung": text, "luc_ms": ON + 1, "tep": []}),
        );
    }

    fn ran(&self, command: &str) -> Vec<Value> {
        (self.calls.lock().unwrap().iter())
            .filter(|(c, _)| c == command)
            .map(|(_, v)| v.clone())
            .collect()
    }

    /// The messages with a heart, in the order they got it.
    fn hearts(&self) -> Vec<String> {
        (self.ran("chat-cam-xuc").iter())
            .map(|v| v["tin"].as_str().unwrap().to_owned())
            .collect()
    }
}

impl PluginRun for Plugin {
    fn run(&self, args: &[&str], stdin: &Value, _: Duration) -> Result<Ran, RunError> {
        let command = match args {
            ["tab", "cua-so-don", command, ..] | ["tool", command] => *command,
            ["tab", command, ..] => *command,
            _ => "",
        };
        if command != "nhan-viec" {
            let mut calls = self.calls.lock().unwrap();
            calls.push((command.to_owned(), stdin.clone()));
        }
        let out = match command {
            "nhan-viec" => json!({"ai": {"id": "ai", "ten": "Máy AI"},
                "chu": {"id": "po", "ten": "Người Giao"}, "tin": *self.tin.lock().unwrap(),
                "giao": *self.giao.lock().unwrap(), "moc": null, "loi": []}),
            "tai-khoan" => json!({"tai_khoan": "AI", "mot_lan": true}),
            "chat-thanh-vien" => json!({"thanh_vien": [{"ten": "Người Giao"}]}),
            "chat-doc" => json!({"chuoi": [{"id": "c1", "tin": *self.tin.lock().unwrap()}]}),
            "doc-don" => json!({"result": {"ma": "AB-7", "do_kho": "2"}}),
            "tai-tep" => json!({"result": {"tep": []}}),
            _ => json!({"result": {"tin": []}}),
        };
        let refused = command == "chat-cam-xuc" && self.no_heart.load(Ordering::SeqCst);
        Ok(Ran {
            code: Some(i32::from(refused)),
            stdout: out.to_string(),
            stderr: String::new(),
        })
    }
}

/// What the fake Claude Code does with the messages.
#[derive(Default)]
struct Script {
    asked: Mutex<Vec<String>>,
    /// The first turn calls the tool.
    gives_up: AtomicBool,
    /// Every turn ends in an error, as with no network.
    broken: AtomicBool,
}

struct FakeCli(Arc<Script>);

struct FakePipe(Arc<Script>, VecDeque<String>);

impl Cli for FakeCli {
    fn open(&self, _: &[String], _: &Path) -> Result<Box<dyn Pipe>, String> {
        Ok(Box::new(FakePipe(Arc::clone(&self.0), VecDeque::new())))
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
        let mut say = |v: Value| self.1.push_back(v.to_string());
        if v["request"]["subtype"] == "initialize" {
            say(json!({"type": "control_response", "response":
                {"subtype": "success", "request_id": v["request_id"], "response": {}}}));
        }
        if v["type"] == "user" {
            let content = v["message"]["content"].as_array();
            let text = content.and_then(|a| a.last()).map(|c| c["text"].clone());
            let text = text.unwrap_or_default();
            let mut asked = self.0.asked.lock().unwrap();
            asked.push(text.as_str().unwrap_or_default().to_owned());
            if self.0.gives_up.swap(false, Ordering::SeqCst) {
                say(
                    json!({"type": "control_request", "request_id": "r1", "request":
                    {"subtype": "mcp_message", "message": {"jsonrpc": "2.0", "id": 1,
                        "method": "tools/call", "params": {"name": "bao_khong_lam_duoc",
                            "arguments": {"vi_sao": "Thiếu bản vẽ.", "can_gi": "Gửi bản vẽ."}}}}}),
                );
            }
            let broken = self.0.broken.load(Ordering::SeqCst);
            say(
                json!({"type": "result", "is_error": broken, "session_id": "s",
                "result": if broken { "fetch failed" } else { "xong" }}),
            );
        }
        Ok(())
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        let line = self.1.pop_front();
        if line.is_none() {
            std::thread::sleep(wait.min(Duration::from_millis(10)));
        }
        Ok(line)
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
}

impl Rig {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        Settings::turn_on(dir.path(), ON).unwrap();
        Self::at(dir, Arc::default())
    }

    /// The app as it opens on this folder.
    fn at(dir: tempfile::TempDir, plugin: Arc<Plugin>) -> Self {
        let hub = OrderAi::new(dir.path(), Context::default()).unwrap();
        let script: Arc<Script> = Arc::default();
        let s = Arc::clone(&script);
        hub.fake(
            Arc::new(|| ClaudeStatus::Ready {
                program: "claude".into(),
                version: "2.1.337".into(),
            }),
            Arc::new(move |_| Arc::new(FakeCli(Arc::clone(&s))) as Arc<dyn Cli>),
            true,
        );
        let service = Service::new(dir.path(), Arc::clone(&hub));
        Self {
            dir,
            hub,
            plugin,
            script,
            service,
        }
    }

    fn tick(&self, now: u64) {
        let plugin = Arc::clone(&self.plugin) as Arc<dyn PluginRun>;
        let mut post = |_: &str| Ok(());
        self.service
            .tick(now, Some(("teams".into(), plugin)), &mut post);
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

    /// Ticks at `now` until every work is done and `turns` turns ran.
    fn works(&self, turns: usize, now: u64) {
        self.until("the turns", now, || {
            self.script.asked.lock().unwrap().len() == turns
                && Inbox::new(self.dir.path()).pending().is_empty()
        });
    }
}

#[test]
fn g32_10_a_message_the_ai_took_gets_one_heart_also_after_a_restart() {
    let rig = Rig::new();
    rig.plugin.say("m1", "po", "/lamdon");
    rig.works(1, ON + 1000);
    assert_eq!(rig.plugin.hearts(), ["m1"]);
    assert!(rig.plugin.ran("gui-tin").is_empty(), "no message goes out");
    // The next one goes into the session: a fix is work too.
    rig.plugin.say("m2", "po", "Sửa lỗ T3");
    rig.works(2, ON + 1000 + POLL_MS);
    assert_eq!(rig.plugin.hearts(), ["m1", "m2"]);

    // Closed before the work was done, and opened again.
    rig.plugin.say("m3", "po", "Sửa tiếp");
    let later = ON + 1000 + 2 * POLL_MS;
    let inbox = Inbox::new(rig.dir.path());
    inbox.poll(&*rig.plugin, "teams", later).unwrap();
    let Rig { dir, plugin, .. } = rig;
    let rig = Rig::at(dir, plugin);
    rig.works(1, later);
    assert_eq!(rig.plugin.hearts(), ["m1", "m2", "m3"]);
    let Rig { dir, plugin, .. } = rig;
    let rig = Rig::at(dir, plugin);
    rig.tick(later + POLL_MS);
    rig.tick(later + 2 * POLL_MS);
    assert_eq!(rig.plugin.hearts(), ["m1", "m2", "m3"]);
}

#[test]
fn g32_11_what_is_not_taken_gets_no_heart() {
    let rig = Rig::new();
    rig.plugin.say("lạ", "x", "/lamdon");
    rig.plugin.say("dừng", "po", "/dung");
    rig.tick(ON + 1000);
    // Given by the column: there is no message to put it on.
    rig.plugin.giao.lock().unwrap().push(
        json!({"nguon": "Đơn", "don": "7", "ma": "AB-7", "boi_id": "po", "boi": "Người Giao",
            "luc_ms": ON + 2}),
    );
    rig.works(1, ON + 1000 + POLL_MS);
    assert!(rig.plugin.hearts().is_empty());

    // Taken, and the switch goes off before the next look.
    rig.plugin.say("m1", "po", "Sửa lỗ");
    let later = ON + 1000 + 2 * POLL_MS;
    let inbox = Inbox::new(rig.dir.path());
    inbox.poll(&*rig.plugin, "teams", later).unwrap();
    assert_eq!(inbox.pending().len(), 1);
    Settings::turn_off(rig.dir.path()).unwrap();
    rig.tick(later);
    assert!(rig.plugin.hearts().is_empty());
}

#[test]
fn g32_12_a_heart_that_fails_is_let_go_and_the_order_runs() {
    let rig = Rig::new();
    rig.plugin.no_heart.store(true, Ordering::SeqCst);
    rig.plugin.say("m1", "po", "/lamdon");
    rig.works(1, ON + 1000);
    rig.tick(ON + 1000 + POLL_MS);
    assert_eq!(rig.plugin.hearts(), ["m1"], "tried once");
    assert!(rig.service.problem().is_none());
    assert!(Inbox::new(rig.dir.path()).notices().is_empty());
}

#[test]
fn g32_13_the_card_and_the_table_say_what_it_is() {
    #[component]
    fn Card(view: PaneView) -> Element {
        rsx! { AiPane { view, input: String::new(), on: move |_: PaneAct| {} } }
    }
    #[component]
    fn Table(rows: Vec<TableRow>) -> Element {
        rsx! { StatusTable { rows, on_open: move |_| {} } }
    }
    let card = SendCard {
        id: "1".into(),
        kind: SendKind::Unable,
        status: Sent::Waiting,
        to: vec!["Người Giao".into()],
        text: "Đơn AB-7".into(),
        files: vec![],
        pictures: vec![],
        columns: vec![],
        warn: false,
    };
    let view = PaneView {
        started: true,
        status: Status::ForYou,
        sends: vec![card],
        ..PaneView::default()
    };
    let mut dom = VirtualDom::new_with_props(Card, CardProps { view });
    dom.rebuild_in_place();
    let h = dioxus_ssr::render(&dom);
    for part in ["Báo không làm được?", "Người Giao", "Không đổi", "send-ok"] {
        assert!(h.contains(part), "{part}: {h}");
    }

    let rig = Rig::new();
    rig.script.gives_up.store(true, Ordering::SeqCst);
    rig.plugin.say("m1", "po", "/lamdon");
    rig.works(1, ON + 1000);
    let rows = table_rows(rig.dir.path(), ON + 2000, &BTreeSet::new()).unwrap();
    assert_eq!(rows[0].sends, "Không làm được (tự động)");
    let mut dom = VirtualDom::new_with_props(Table, TableProps { rows });
    dom.rebuild_in_place();
    assert!(dioxus_ssr::render(&dom).contains("Không làm được (tự động)"));
}

#[test]
fn g32_14_a_failure_of_the_machine_is_told_to_the_po_only() {
    let rig = Rig::new();
    rig.script.broken.store(true, Ordering::SeqCst);
    rig.plugin.say("m1", "po", "/lamdon");
    rig.works(1, ON + 1000);
    let notices = Inbox::new(rig.dir.path()).notices();
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert_eq!(notices[0].kind, NoticeKind::Problem);
    assert!(rig.plugin.ran("gui-tin").is_empty());
}

#[test]
fn g32_15_it_tells_once_rests_and_goes_on_when_somebody_answers() {
    let rig = Rig::new();
    rig.script.gives_up.store(true, Ordering::SeqCst);
    rig.plugin.say("m1", "po", "/lamdon");
    rig.works(1, ON + 1000);
    let sent = rig.plugin.ran("gui-tin");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["tag"], json!(["Người Giao"]));
    assert!(rig.plugin.ran("sua-don").is_empty());
    assert_eq!(rig.hub.board_state(&order().key()), Some(State::Done));

    rig.plugin.say("m2", "po", "Đã gửi bản vẽ, làm tiếp nhé");
    rig.works(2, ON + 1000 + POLL_MS);
    let asked = rig.script.asked.lock().unwrap().clone();
    assert!(asked[1].contains("làm tiếp nhé"), "{asked:?}");
    assert_eq!(rig.plugin.ran("gui-tin").len(), 1);
    let records = Outbox::open(&outbox_dir(rig.dir.path())).unwrap().records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].status, Sent::Sent);
}

/// The approval card, the status table and the rights of the settings, in the two themes, for
/// a look in a browser.
#[test]
#[ignore = "writes pages for the visual comparison"]
fn g32_write_pages() {
    #[component]
    fn Page(view: PaneView, rows: Vec<TableRow>) -> Element {
        let settings = crate::donai_settings::DonaiView {
            settings: Settings::default(),
            asking: false,
            found: vec![],
            error: None,
        };
        rsx! {
            div { style: "display:flex;flex-direction:column;height:560px;padding:10px",
                AiPane { view, input: String::new(), on: move |_: PaneAct| {} }
            }
            StatusTable { rows, on_open: move |_| {} }
            div { style: "padding:10px",
                crate::donai_settings::DonaiForm { view: settings, on: move |_| {} }
            }
        }
    }
    let dir = std::env::var("AHW_PAGES").expect("AHW_PAGES");
    let row = |code: &str, level: &str, state: &str, wait: bool, sends: &str| TableRow {
        key: code.into(),
        code: code.into(),
        level: level.into(),
        state: state.into(),
        wait,
        sends: sends.into(),
        heat: None,
    };
    let props = PageProps {
        view: PaneView {
            started: true,
            status: Status::ForYou,
            sends: vec![SendCard {
                id: "1".into(),
                kind: SendKind::Unable,
                status: Sent::Waiting,
                to: vec!["Người Giao".into()],
                text: "Đơn AB-7: AI không làm được.\nVì sao: Đơn không có bản vẽ tấm T3, tệp PDF \
                       đính kèm mở ra bị lỗi.\nCần: Người giao đính lại bản vẽ tấm T3 vào đơn."
                    .into(),
                files: vec![],
                pictures: vec![],
                columns: vec![],
                warn: false,
            }],
            ..PaneView::default()
        },
        rows: vec![
            row(
                "AB-7",
                "4",
                "Chờ bạn duyệt gửi",
                true,
                "Không làm được (chờ duyệt)",
            ),
            row(
                "AB-8",
                "2",
                "Phiên đang nghỉ",
                false,
                "Check (tự động), Không làm được (tự động)",
            ),
        ],
    };
    let mut dom = VirtualDom::new_with_props(Page, props);
    dom.rebuild_in_place();
    let body = dioxus_ssr::render(&dom);
    for (theme, name) in [
        (ahw_core::settings::Theme::Dark, "dark"),
        (ahw_core::settings::Theme::Light, "light"),
    ] {
        let page = format!(
            "<!doctype html><meta charset=\"utf-8\"><style>{}</style><div class=\"{}\" \
             data-theme=\"{name}\" style=\"{};background:var(--bg);color:var(--text)\">{body}</div>",
            crate::APP_CSS,
            ["theme-", name].concat(),
            crate::settings::accent_style(theme, "blue"),
        );
        std::fs::write(Path::new(&dir).join(format!("g32-{name}.html")), page).unwrap();
    }
}
