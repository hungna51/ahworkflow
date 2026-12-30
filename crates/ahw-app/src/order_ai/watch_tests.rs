//! G32 part 2 in the app: the watchdog over a session that runs, what the PO sees of it and the
//! two buttons. Claude Code, the question of the watchdog and Teams are fakes.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ahw_core::claude::{Cli, Pipe};
use ahw_core::context::Context;
use ahw_core::donai::board::State;
use ahw_core::donai::inbox::Inbox;
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::settings::Settings;
use ahw_core::donai::teams::{PluginRun, Ran, RunError};
use ahw_core::donai::watchdog::{Found, Kind};
use ahw_core::quy_trinh::tro_ly::Ask;
use dioxus::prelude::*;
use serde_json::{Value, json};

use super::hub::{Alarm, OrderAi, Session};
use super::service::with_watch;
use super::table::{StatusTable, TableRow};
use super::watch::Watch;
use super::{AiAct, AiPane, PaneAct, PaneView, do_asked};
use crate::assistant::ClaudeStatus;
use crate::bell::{Bell, BellMenu, Row};
use crate::donai_settings::{DonaiChange, DonaiForm, DonaiView, apply};

const MIN: u64 = 60_000;
const SAID: &str = "Thử lại bước 2, vẫn chưa đạt.";

#[derive(Default)]
struct Plugin(Mutex<Vec<String>>);

impl PluginRun for Plugin {
    fn run(&self, args: &[&str], _: &Value, _: Duration) -> Result<Ran, RunError> {
        let command = args.last().copied().unwrap_or_default();
        self.0.lock().unwrap().push(command.to_owned());
        let out = match command {
            "doc-don" => json!({"result": {"ma": "AB-7", "do_kho": "2"}}),
            "tai-tep" => json!({"result": {"tep": []}}),
            _ => json!({"result": {"tin": []}}),
        };
        Ok(Ran {
            code: Some(0),
            stdout: out.to_string(),
            stderr: String::new(),
        })
    }
}

/// The user messages Claude Code got, and whether its turns end.
#[derive(Default)]
struct Script(Mutex<Vec<String>>, AtomicBool);

struct FakeCli(Arc<Script>);

struct FakePipe(Arc<Script>, VecDeque<String>, bool);

impl Cli for FakeCli {
    fn open(&self, _: &[String], _: &Path) -> Result<Box<dyn Pipe>, String> {
        Ok(Box::new(FakePipe(
            Arc::clone(&self.0),
            VecDeque::new(),
            false,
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
            self.1.push_back(
                json!({"type": "control_response", "response":
                    {"subtype": "success", "request_id": v["request_id"], "response": {}}})
                .to_string(),
            );
        }
        if v["type"] == "user" {
            self.0.0.lock().unwrap().push(line.to_owned());
            self.2 = true;
            self.1.push_back(
                json!({"type": "assistant", "parent_tool_use_id": null,
                    "message": {"content": [{"type": "text", "text": SAID},
                        // The chat gets a block when the next one comes.
                        {"type": "text", "text": "Đang thử tiếp."}]}})
                .to_string(),
            );
        }
        Ok(())
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        if let Some(l) = self.1.pop_front() {
            return Ok(Some(l));
        }
        if self.2 && self.0.1.load(Ordering::SeqCst) {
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

/// The question of the watchdog: its answer, how often it was asked, and whether it is held.
struct Judge {
    says: Mutex<Result<String, String>>,
    asked: Mutex<u32>,
    held: AtomicBool,
}

impl Ask for Judge {
    fn ask(&self, _: &str, _: &AtomicBool) -> Result<String, String> {
        *self.asked.lock().unwrap() += 1;
        while self.held.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.says.lock().unwrap().clone()
    }
}

struct Rig {
    dir: tempfile::TempDir,
    hub: Arc<OrderAi>,
    plugin: Arc<Plugin>,
    script: Arc<Script>,
    judge: Arc<Judge>,
    watch: Arc<Watch>,
    now: Mutex<u64>,
}

impl Rig {
    fn new(on: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        Settings::update(dir.path(), |s| (s.watch, s.watch_min) = (on, 10)).unwrap();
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
        let answer = json!({"van_de": [{"loai": "lap_lai", "cau": "AI thử lại bước 2 mãi.",
            "trich": SAID}]});
        let judge = Arc::new(Judge {
            says: Mutex::new(Ok(answer.to_string())),
            asked: Mutex::default(),
            held: AtomicBool::new(false),
        });
        let ask = Arc::clone(&judge) as Arc<dyn Ask>;
        let watch = Watch::new(dir.path(), Context::default(), Arc::clone(&hub), ask);
        Self {
            dir,
            hub,
            plugin: Arc::default(),
            script,
            judge,
            watch: Arc::new(watch),
            now: Mutex::new(MIN),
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

    /// The PO opens the session of the order and the AI works.
    fn runs(&self) -> Arc<Session> {
        let plugin = Arc::clone(&self.plugin) as Arc<dyn PluginRun>;
        let s = self.hub.session(order(), "AB-7", plugin);
        self.hub.start(&s).unwrap();
        self.until("the turn", || {
            let said = |l: &ahw_core::assistant::session::Line| {
                matches!(&l.event, ahw_core::assistant::session::SessionEvent::Assistant { text, .. } if text == SAID)
            };
            self.hub.view(&s).lines.iter().any(said) && !self.hub.turns().is_empty()
        });
        s
    }

    /// Lets the AI work for `minutes`, and waits for each look to end.
    fn work(&self, minutes: u64) {
        for _ in 0..minutes * 2 {
            let mut now = self.now.lock().unwrap();
            *now += MIN / 2;
            let plugin = Arc::clone(&self.plugin) as Arc<dyn PluginRun>;
            self.watch.tick(*now, Some(("teams".into(), plugin)));
            drop(now);
            if !self.judge.held.load(Ordering::SeqCst) {
                self.until("the look", || !self.watch.busy());
            }
        }
    }

    fn asked(&self) -> u32 {
        *self.judge.asked.lock().unwrap()
    }
}

fn order() -> OrderRef {
    OrderRef {
        plugin: "teams".into(),
        source: "Đơn".into(),
        id: "7".into(),
    }
}

fn alarm() -> Alarm {
    Alarm {
        key: order().key(),
        turn: 3,
        code: "AB-7".into(),
        found: Found {
            kind: Kind::Loop,
            words: "AI thử lại bước 2 mãi.".into(),
            quote: SAID.into(),
        },
    }
}

#[test]
fn g32_40_a_long_turn_is_told_once_and_nothing_is_done_to_it() {
    let rig = Rig::new(true);
    let s = rig.runs();
    rig.work(9);
    assert_eq!(rig.asked(), 0);
    rig.work(2);
    assert_eq!(rig.asked(), 1);
    let told = rig.hub.take_alarms();
    assert_eq!(told.len(), 1);
    assert_eq!(
        (told[0].code.as_str(), told[0].found.kind),
        ("AB-7", Kind::Loop)
    );
    // The same trouble at the later looks: nothing new, and three looks at most.
    rig.work(150);
    assert_eq!(rig.asked(), 3);
    assert!(rig.hub.take_alarms().is_empty());
    // The session goes on, got no message, and nothing went to Teams.
    assert!(rig.hub.view(&s).running);
    assert_eq!(rig.script.0.lock().unwrap().len(), 1);
    assert!(
        !rig.plugin
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|c| c == "gui-tin" || c == "sua-don")
    );
}

#[test]
fn g32_41_the_bell_has_the_line_and_two_buttons_also_after_a_restart() {
    #[component]
    fn Root(bell: Bell) -> Element {
        rsx! { BellMenu { bell, expanded: true } }
    }
    let html = |bell: &Bell| {
        let mut dom = VirtualDom::new_with_props(Root, RootProps { bell: bell.clone() });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("n.json");
    let mut bell = Bell::default();
    bell.push(Row::watch(&alarm(), 5));
    bell.save_file(&path, 5);
    let mut bell = Bell::load_file(&path, 5);
    let h = html(&bell);
    for part in [
        "Đơn AB-7: AI thử lại bước 2 mãi.",
        "Canh đơn",
        ">Mở đơn<",
        ">Dừng phiên<",
    ] {
        assert!(h.contains(part), "{part}: {h}");
    }
    assert!(crate::a11y::unnamed_controls(&h).is_empty(), "{h}");
    assert_eq!(bell.open_watch(0), Some(order().key()));
    assert_eq!(bell.unread(), 0);
    assert_eq!(bell.stop_of(0), Some((order().key(), 3)));
    // Pressed once: the order can still be opened.
    bell.stopped(0, "Đã dừng phiên.");
    let h = html(&bell);
    assert!(
        h.contains("Đã dừng phiên.") && !h.contains(">Dừng phiên<"),
        "{h}"
    );
    assert_eq!(bell.stop_of(0), None);
    assert_eq!(bell.open_watch(0), Some(order().key()));
}

#[test]
fn g32_42_the_button_stops_that_turn_and_never_another() {
    let rig = Rig::new(true);
    let s = rig.runs();
    let turn = rig.hub.turns()[0].from;
    assert!(rig.hub.stop_turn(&order().key(), turn + 5).is_err());
    assert!(rig.hub.view(&s).running, "another turn is left alone");
    rig.hub.stop_turn(&order().key(), turn).unwrap();
    rig.until("the stop", || !rig.hub.view(&s).running);
    assert_eq!(rig.hub.board_state(&order().key()), Some(State::Stopped));
    assert!(
        rig.hub.stop_turn(&order().key(), turn).is_err(),
        "it is over"
    );
}

#[test]
fn g32_43_off_it_never_looks_and_a_look_that_fails_tells_nobody() {
    let rig = Rig::new(false);
    rig.runs();
    rig.work(60);
    assert_eq!(rig.asked(), 0);

    let rig = Rig::new(true);
    rig.runs();
    *rig.judge.says.lock().unwrap() = Err("Claude AI usage limit reached".into());
    rig.work(11);
    assert_eq!(rig.asked(), 1);
    assert!(rig.hub.take_alarms().is_empty());
    assert!(Inbox::new(rig.dir.path()).notices().is_empty());
}

#[test]
fn g32_44_the_switch_and_the_minutes_are_on_the_page() {
    fn page() -> Element {
        let view = DonaiView {
            settings: Settings::default(),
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
        "Canh đơn chạy lâu",
        "Xem khi chạy quá (phút)",
        "data-role=\"donai-watch\"",
        "value=\"60\"",
    ] {
        assert!(h.contains(part), "{part}: {h}");
    }
    assert!(crate::a11y::unnamed_controls(&h).is_empty());
    let dir = tempfile::tempdir().unwrap();
    let now = |change: DonaiChange| {
        apply(dir.path(), &change).unwrap();
        let s = Settings::load(dir.path());
        (s.watch, s.watch_min)
    };
    assert_eq!(now(DonaiChange::Watch(true)), (true, 60));
    assert_eq!(now(DonaiChange::WatchMin(45)), (true, 45));
    assert_eq!(now(DonaiChange::WatchMin(1)), (true, 10));
    assert_eq!(now(DonaiChange::WatchMin(9000)), (true, 600));
}

#[test]
fn g32_45_the_order_and_the_table_show_it_while_the_turn_runs() {
    let rig = Rig::new(true);
    let s = rig.runs();
    rig.work(11);
    let view = rig.hub.view(&s);
    assert_eq!(view.watch, [alarm().found]);
    #[component]
    fn Pane(view: PaneView) -> Element {
        rsx! { AiPane { view, input: String::new(), on: move |_: PaneAct| {} } }
    }
    let mut dom = VirtualDom::new_with_props(Pane, PaneProps { view });
    dom.rebuild_in_place();
    let h = dioxus_ssr::render(&dom);
    let at = h
        .find("data-role=\"ai-watch\"")
        .expect("the line of the watchdog");
    assert!(h[at..].contains("AI thử lại bước 2 mãi.") && h[at..].contains(SAID));

    let row = TableRow {
        key: order().key(),
        code: "AB-7".into(),
        level: "2".into(),
        state: "Đang làm".into(),
        wait: false,
        sends: String::new(),
        heat: None,
    };
    let shown = with_watch(row.clone(), &rig.hub.watched(&row.key));
    assert!(shown.wait && shown.state.contains("AI thử lại bước 2 mãi."));
    #[component]
    fn Table(rows: Vec<TableRow>) -> Element {
        rsx! { StatusTable { rows, on_open: move |_| {} } }
    }
    let mut dom = VirtualDom::new_with_props(Table, TableProps { rows: vec![shown] });
    dom.rebuild_in_place();
    assert!(dioxus_ssr::render(&dom).contains("AI thử lại bước 2 mãi."));

    let said = do_asked(&rig.hub, &s, AiAct::Look).unwrap();
    assert_eq!(said["watch"][0]["quote"], SAID, "{said}");

    // The turn is over: there is nothing left to stop.
    rig.script.1.store(true, Ordering::SeqCst);
    rig.until("the end", || {
        !rig.hub.view(&s).running && rig.hub.turns().is_empty()
    });
    assert!(rig.hub.view(&s).watch.is_empty() && rig.hub.watched(&row.key).is_empty());
    assert_eq!(with_watch(row.clone(), &[]), row);
}

#[test]
fn g32_46_what_is_found_after_the_turn_ended_is_dropped() {
    let rig = Rig::new(true);
    let s = rig.runs();
    rig.judge.held.store(true, Ordering::SeqCst);
    rig.work(12);
    rig.until("asked", || rig.asked() == 1);
    // One look at a time.
    rig.work(60);
    assert_eq!(rig.asked(), 1);
    rig.script.1.store(true, Ordering::SeqCst);
    rig.until("the end", || {
        !rig.hub.view(&s).running && rig.hub.turns().is_empty()
    });
    rig.judge.held.store(false, Ordering::SeqCst);
    rig.until("the look", || !rig.watch.busy());
    assert!(rig.hub.take_alarms().is_empty() && rig.hub.view(&s).watch.is_empty());
}

/// The bell, the AI tab, the table and the settings with the watchdog, in the two themes, for a
/// look in a browser.
#[test]
#[ignore = "writes pages for the visual comparison"]
fn g32_write_watch_pages() {
    #[component]
    fn Page(bell: Bell, view: PaneView, rows: Vec<TableRow>) -> Element {
        let settings = DonaiView {
            settings: Settings {
                watch: true,
                ..Settings::default()
            },
            asking: false,
            found: vec![],
            error: None,
        };
        rsx! {
            div { style: "display:flex;justify-content:flex-end;align-items:flex-start;height:330px;padding:10px",
                BellMenu { bell, expanded: true }
            }
            div { style: "display:flex;flex-direction:column;height:380px;padding:10px",
                AiPane { view, input: String::new(), on: move |_: PaneAct| {} }
            }
            StatusTable { rows, on_open: move |_| {} }
            div { style: "padding:10px;height:420px;overflow:hidden",
                DonaiForm { view: settings, on: move |_| {} }
            }
        }
    }
    let dir = std::env::var("AHW_PAGES").expect("AHW_PAGES");
    let mut found = alarm();
    found.found.words = "AI chạy lại bước 2 lần thứ 6, lần nào cũng báo chưa đạt.".into();
    let mut bell = Bell::default();
    let mut old = Row::watch(&found, 1_800_000_000_000);
    old.reason = "Đơn AB-8: AI làm 2 bản trong khi đơn cần 4.".into();
    bell.push(old);
    bell.stopped(0, "Đã dừng phiên.");
    bell.push(Row::watch(&found, 1_800_000_000_000));
    let row = TableRow {
        key: order().key(),
        code: "AB-7".into(),
        level: "2".into(),
        state: "Đang làm".into(),
        wait: false,
        sends: "Check (tự động)".into(),
        heat: None,
    };
    let props = PageProps {
        bell,
        view: PaneView {
            started: true,
            running: true,
            status: super::Status::Running,
            watch: vec![found.found.clone()],
            ..PaneView::default()
        },
        rows: vec![with_watch(row, &[found.found])],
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
        std::fs::write(Path::new(&dir).join(format!("canh-{name}.html")), page).unwrap();
    }
}
