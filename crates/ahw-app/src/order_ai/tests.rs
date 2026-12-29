//! G19 batch 3, part 1: the AI tab of the order window (G19-100 to G19-106). Claude Code and
//! the Teams plugin are fakes; nothing leaves the machine.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ahw_core::assistant::confirm::{Card, Decision};
use ahw_core::assistant::session::{SessionEvent as E, Sessions};
use ahw_core::claude::{Cli, Pipe};
use ahw_core::context::Context;
use ahw_core::donai::SendKind;
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::outbox::{Outbox, Status as Sent};
use ahw_core::donai::teams::{PluginRun, Ran, RunError};
use ahw_core::donai::tools::outbox_dir;
use dioxus::prelude::*;
use serde_json::{Value, json};

use super::hub::{OrderAi, Session};
use super::{AiPane, PaneAct, PaneView, SendCard, Status};
use crate::assistant::ClaudeStatus;

#[derive(Default)]
struct Plugin {
    calls: Mutex<Vec<String>>,
}

impl Plugin {
    fn count(&self, command: &str) -> usize {
        let calls = self.calls.lock().unwrap();
        calls.iter().filter(|c| *c == command).count()
    }
}

impl PluginRun for Plugin {
    fn run(&self, args: &[&str], _: &Value, _: Duration) -> Result<Ran, RunError> {
        let command = if args.last() == Some(&"chat-thanh-vien") {
            "chat-thanh-vien"
        } else if args.first() == Some(&"tab") {
            "account"
        } else {
            args.last().copied().unwrap_or_default()
        };
        self.calls.lock().unwrap().push(command.to_owned());
        let out = match command {
            "account" => json!({"tai_khoan": "AI", "mot_lan": true}),
            "doc-don" => {
                json!({"result": {"ma": "AB-7", "do_kho": "5", "nguoi_check": "Người Kiểm",
                    "trang_thai": "", "cot": {"担当者 (Phụ Trách)": "Trách"}}})
            }
            "chat-thanh-vien" => json!({"thanh_vien": [{"ten": "Người Phụ Trách"}]}),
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

/// Command line, folder and environment of one process.
type Run = (Vec<String>, PathBuf, Vec<(String, String)>);

#[derive(Default)]
struct Seen {
    runs: Vec<Run>,
}

struct FakeCli {
    seen: Arc<Mutex<Seen>>,
    /// Requests sent on the user's message.
    requests: Vec<Value>,
    /// The turn ends only when this is set.
    finish: Arc<AtomicBool>,
}

struct FakePipe {
    requests: Vec<Value>,
    finish: Arc<AtomicBool>,
    out: VecDeque<String>,
    open: bool,
}

impl Cli for FakeCli {
    fn open(&self, args: &[String], cwd: &Path) -> Result<Box<dyn Pipe>, String> {
        self.open_with_env(args, cwd, &[])
    }

    fn open_with_env(
        &self,
        args: &[String],
        cwd: &Path,
        env: &[(String, String)],
    ) -> Result<Box<dyn Pipe>, String> {
        self.seen
            .lock()
            .unwrap()
            .runs
            .push((args.to_vec(), cwd.to_owned(), env.to_vec()));
        Ok(Box::new(FakePipe {
            requests: self.requests.clone(),
            finish: Arc::clone(&self.finish),
            out: VecDeque::new(),
            open: false,
        }))
    }
}

impl Pipe for FakePipe {
    fn send(&mut self, line: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        if v["request"]["subtype"] == "initialize" {
            self.out.push_back(
                json!({"type": "control_response", "response":
                    {"subtype": "success", "request_id": v["request_id"], "response": {}}})
                .to_string(),
            );
        }
        if v["type"] == "user" {
            self.open = true;
            self.out.extend(self.requests.iter().map(Value::to_string));
        }
        Ok(())
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        if let Some(l) = self.out.pop_front() {
            return Ok(Some(l));
        }
        if self.open && self.finish.load(Ordering::SeqCst) {
            self.open = false;
            return Ok(Some(
                json!({"type": "result", "is_error": false, "session_id": "s", "result": "xong"})
                    .to_string(),
            ));
        }
        std::thread::sleep(wait.min(Duration::from_millis(10)));
        Ok(None)
    }
}

struct Rig {
    dir: tempfile::TempDir,
    hub: Arc<OrderAi>,
    plugin: Arc<Plugin>,
    seen: Arc<Mutex<Seen>>,
    finish: Arc<AtomicBool>,
}

impl Rig {
    fn new(requests: Vec<Value>) -> Self {
        Self::with(requests, true, true)
    }

    fn with(requests: Vec<Value>, claude: bool, skill: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let hub = OrderAi::new(dir.path(), Context::default()).unwrap();
        let seen: Arc<Mutex<Seen>> = Arc::default();
        let finish = Arc::new(AtomicBool::new(true));
        let (s, f) = (Arc::clone(&seen), Arc::clone(&finish));
        hub.fake(
            Arc::new(move || {
                if claude {
                    ClaudeStatus::Ready {
                        program: "claude".into(),
                        version: "2.1.337".into(),
                    }
                } else {
                    ClaudeStatus::Missing
                }
            }),
            Arc::new(move |_| {
                Arc::new(FakeCli {
                    seen: Arc::clone(&s),
                    requests: requests.clone(),
                    finish: Arc::clone(&f),
                }) as Arc<dyn Cli>
            }),
            skill,
        );
        Self {
            dir,
            hub,
            plugin: Arc::default(),
            seen,
            finish,
        }
    }

    fn session(&self, id: &str) -> Arc<Session> {
        let order = OrderRef {
            plugin: "teams".into(),
            source: "Đơn".into(),
            id: id.into(),
        };
        let plugin = Arc::clone(&self.plugin) as Arc<dyn PluginRun>;
        self.hub.session(order, "AB-7", plugin)
    }

    /// Pumps until `done` says so.
    fn until(&self, what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < end, "timed out: {what}");
            self.hub.pump();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn records(&self) -> Vec<ahw_core::donai::outbox::Record> {
        Outbox::open(&outbox_dir(self.dir.path()))
            .unwrap()
            .records()
    }
}

fn html(view: PaneView) -> String {
    #[component]
    fn Root(view: PaneView) -> Element {
        rsx! { AiPane { view, input: String::new(), on: move |_: PaneAct| {} } }
    }
    let mut dom = VirtualDom::new_with_props(Root, RootProps { view });
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn send_card(status: Sent, warn: bool) -> SendCard {
    SendCard {
        id: "1".into(),
        kind: SendKind::Check,
        status,
        to: vec!["Người Kiểm".into()],
        text: "Nhờ check đơn".into(),
        files: vec!["a.zip".into()],
        columns: vec![("trang_thai".into(), "Đang check".into())],
        pictures: Vec::new(),
        warn,
    }
}

#[test]
fn g19_100_an_order_without_a_session_offers_to_start_and_to_type() {
    let rig = Rig::new(vec![]);
    let s = rig.session("7");
    let view = rig.hub.view(&s);
    assert_eq!(view.status, Status::None);
    let h = html(view);
    for part in [
        "Đơn này chưa có phiên AI",
        "Làm đơn",
        "data-role=\"ai-start\"",
        "Tin nhắn cho phiên làm đơn",
        "Nhắn cho phiên của đơn này",
        "chế độ Auto",
    ] {
        assert!(h.contains(part), "{part}: {h}");
    }
    assert!(!h.contains("<select") && !h.contains("ai-steps"), "{h}");
}

#[test]
fn g19_101_the_approval_card_previews_the_send_and_every_control_acts() {
    let view = PaneView {
        started: true,
        status: Status::ForYou,
        sends: vec![
            send_card(Sent::Waiting, false),
            send_card(Sent::Unknown, true),
        ],
        cards: vec![Card {
            id: "k".into(),
            tool: "ask_user".into(),
            summary: "q".into(),
            args: json!({"questions": [{"title": "t", "question": "Cắt hay uốn?",
                "options": [{"label": "Cắt"}, {"label": "Uốn"}]}]}),
            wants_secret: false,
        }],
        queued: vec!["tin chờ".into()],
        running: true,
        ..PaneView::default()
    };
    let h = html(view);
    for part in [
        "Gửi check?",
        "Gửi tới",
        "Người Kiểm",
        "Nhờ check đơn",
        "a.zip",
        "Đổi cột",
        "Trạng thái: Đang check",
        "data-role=\"send-ok\"",
        "data-role=\"send-drop\"",
        "kiểm trên Teams",
        "Cắt hay uốn?",
        "Gửi người phụ trách trên Teams",
        "tin chờ",
        "data-role=\"ai-stop\"",
    ] {
        assert!(h.contains(part), "{part}: {h}");
    }
    assert!(
        crate::a11y::unnamed_controls(&h).is_empty(),
        "{:?}",
        crate::a11y::unnamed_controls(&h)
    );
    let code = include_str!("mod.rs");
    for (i, part) in code.split("button {").enumerate().skip(1) {
        let end = part.find("\n            }").unwrap_or(part.len());
        assert!(part[..end].contains("onclick"), "button {i} does nothing");
    }
    for (n, line) in code.lines().enumerate() {
        let line = line.trim_start();
        if line.starts_with("//") {
            continue;
        }
        for lit in line.split('"').skip(1).step_by(2) {
            assert!(
                !lit.chars().any(|c| !c.is_ascii() && c.is_alphabetic()),
                "line {}: \"{lit}\" belongs in strings.rs",
                n + 1
            );
        }
    }
}

#[test]
fn g19_102_without_claude_code_or_the_skill_the_tab_says_so() {
    let rig = Rig::with(vec![], false, true);
    let s = rig.session("7");
    let why = rig.hub.start(&s).unwrap_err();
    assert!(why.contains("Claude Code"), "{why}");
    assert!(rig.hub.post(&s, "chào").is_err());
    assert!(html(rig.hub.view(&s)).contains("Claude Code"));

    let rig = Rig::with(vec![], true, false);
    let s = rig.session("7");
    let why = rig.hub.start(&s).unwrap_err();
    assert!(why.contains("ohta-lamdon"), "{why}");
    // The PO can still type.
    rig.hub.post(&s, "chào").unwrap();
}

#[test]
fn g19_103_an_order_turn_is_always_an_order_session_in_the_order_folder() {
    let rig = Rig::new(vec![]);
    let s = rig.session("7");
    rig.hub.start(&s).unwrap();
    rig.until("the turn", || {
        rig.seen.lock().unwrap().runs.len() == 1 && !rig.hub.view(&s).running
    });
    let (args, cwd, env) = rig.seen.lock().unwrap().runs[0].clone();
    assert_eq!(cwd, s.order().folder(rig.dir.path()));
    let mode = args.iter().position(|a| a == "--permission-mode").unwrap();
    assert_eq!(args[mode + 1], "auto");
    assert!(args.iter().any(|a| a == "--strict-mcp-config"), "{args:?}");
    assert!(env.iter().any(|(k, _)| k == "AHW_TEAMS_DATA"), "{env:?}");
    assert_eq!(rig.plugin.count("tai-tep"), 1);
    let view = rig.hub.view(&s);
    assert!(view.started);
    assert!(
        view.lines
            .iter()
            .any(|l| matches!(&l.event, E::User { text } if text == "/ohta-lamdon AB-7"))
    );
    // Not a chat of the assistant: nothing there can carry it on.
    assert!(Sessions::new(rig.dir.path()).list().unwrap().is_empty());

    // The same order opened again carries the same chat on, still as an order session.
    let again = rig.session("7");
    rig.hub.post(&again, "tiếp").unwrap();
    rig.until("the second turn", || {
        rig.seen.lock().unwrap().runs.len() == 2 && !rig.hub.view(&again).running
    });
    let runs = &rig.seen.lock().unwrap().runs;
    assert!(runs[1].0.iter().any(|a| a == "--strict-mcp-config"));
}

#[test]
fn g19_104_five_orders_run_at_once_and_the_sixth_waits() {
    let rig = Rig::new(vec![]);
    rig.finish.store(false, Ordering::SeqCst);
    let all: Vec<_> = (1..=6).map(|n| rig.session(&n.to_string())).collect();
    for s in &all {
        rig.hub.start(s).unwrap();
    }
    rig.until("five turns", || rig.seen.lock().unwrap().runs.len() == 5);
    rig.hub.pump();
    assert_eq!(rig.seen.lock().unwrap().runs.len(), 5);
    assert_eq!(rig.hub.view(&all[5]).status, Status::Queued);
    assert_eq!(rig.hub.view(&all[0]).status, Status::Running);
    rig.finish.store(true, Ordering::SeqCst);
    rig.until("the sixth", || rig.seen.lock().unwrap().runs.len() == 6);
}

fn ask_request() -> Value {
    json!({"type": "control_request", "request_id": "r1", "request":
        {"subtype": "mcp_message", "message": {"jsonrpc": "2.0", "id": 1,
            "method": "tools/call", "params": {"name": "ask_user", "arguments":
                {"questions": [{"title": "Tấm 3", "question": "Cắt hay uốn?",
                    "options": [{"label": "Cắt"}, {"label": "Uốn"}]}]}}}}})
}

#[test]
fn g19_105_a_question_can_go_to_the_person_in_charge_through_the_gate() {
    let rig = Rig::new(vec![ask_request()]);
    let s = rig.session("7");
    rig.hub.post(&s, "làm đi").unwrap();
    rig.until("the card", || !rig.hub.view(&s).cards.is_empty());
    assert_eq!(rig.hub.view(&s).status, Status::ForYou);
    let card = rig.hub.view(&s).cards[0].id.clone();
    rig.hub.act(&s, PaneAct::AskOwner(card)).unwrap();
    rig.until("the answer", || rig.hub.view(&s).cards.is_empty());
    let records = rig.records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].kind, SendKind::Question);
    assert_eq!(records[0].tags, ["Người Phụ Trách"]);
    // The switch is off: it waits for the PO.
    assert_eq!(records[0].status, Sent::Waiting);
    assert_eq!(rig.plugin.count("gui-tin"), 0);
    rig.until("the turn ends", || !rig.hub.view(&s).running);

    let view = rig.hub.view(&s);
    assert_eq!(view.sends.len(), 1);
    rig.hub
        .act(&s, PaneAct::Approve(view.sends[0].id.clone()))
        .unwrap();
    assert_eq!(rig.plugin.count("gui-tin"), 1);
    assert!(rig.hub.view(&s).sends.is_empty());
}

#[test]
fn g19_238_an_order_shows_pictures_of_its_own_folder_among_the_granted_ones() {
    let granted = tempfile::tempdir().unwrap();
    let png = [0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    for code in ["AB-7", "AB-8"] {
        std::fs::create_dir_all(granted.path().join(code).join("ai")).unwrap();
        std::fs::write(granted.path().join(code).join("ai/hoi.png"), png).unwrap();
    }
    let option = |code: &str| {
        json!({"label": code, "image":
            {"path": granted.path().join(code).join("ai/hoi.png"), "alt": "a"}})
    };
    let mut ask = ask_request();
    ask["request"]["message"]["params"]["arguments"]["questions"][0]["options"] =
        json!([option("AB-7"), option("AB-8")]);
    let rig = Rig::new(vec![ask]);
    ahw_core::donai::settings::Settings::update(rig.dir.path(), |s| {
        s.folders.push(ahw_core::claude::guard::Folder {
            path: granted.path().to_owned(),
            write: false,
        });
    })
    .unwrap();
    let s = rig.session("7");
    rig.hub.post(&s, "làm đi").unwrap();
    rig.until("the card", || !rig.hub.view(&s).cards.is_empty());
    let order = OrderRef {
        plugin: "teams".into(),
        source: "Đơn".into(),
        id: "7".into(),
    };
    let chat = ahw_core::donai::order::chat_of(rig.dir.path(), &order).unwrap();
    let log = Sessions::new(&order.chat_root(rig.dir.path()));
    let shown = (log.open(&chat).unwrap().events().unwrap().into_iter())
        .find_map(|l| match l.event {
            E::AskPictures { questions, .. } => Some(questions),
            _ => None,
        })
        .unwrap();
    let image = |i: usize| shown[0]["options"][i]["image"].clone();
    assert!(image(0)["file"].is_string(), "{shown}");
    // It may be sent to Teams: nothing of another order.
    assert!(image(1)["error"].is_string(), "{shown}");
}

#[test]
fn g19_232_the_card_of_a_question_shows_its_pictures_and_says_the_status_is_added() {
    let rig = Rig::new(vec![]);
    let s = rig.session("7");
    let folder = s.order().folder(rig.dir.path());
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("hoi.png"), b"PNG").unwrap();
    std::fs::write(folder.join("a.zip"), b"zip").unwrap();
    let teams = ahw_core::donai::teams::Teams::new(
        Arc::clone(&rig.plugin) as Arc<dyn PluginRun>,
        s.order().clone(),
    );
    let draft = ahw_core::donai::outbox::Draft {
        order: s.order().key(),
        kind: SendKind::Question,
        text: "Lỗ nào?".into(),
        tags: vec!["Người Phụ Trách".into()],
        files: vec![folder.join("hoi.png"), folder.join("a.zip")],
        columns: [("trang_thai".to_owned(), "Câu hỏi - xác nhận".to_owned())].into(),
    };
    Outbox::open(&outbox_dir(rig.dir.path()))
        .unwrap()
        .submit(&draft, &teams, false, &Default::default(), 1)
        .unwrap();
    let h = html(rig.hub.view(&s));
    for part in [
        "hoi.png",
        "a.zip",
        "data:image/png;base64,",
        "Thêm trạng thái: Câu hỏi - xác nhận",
    ] {
        assert!(h.contains(part), "{part}: {h}");
    }
    assert_eq!(h.matches("picture-open").count(), 1);
    assert!(crate::a11y::unnamed_controls(&h).is_empty());
}

#[test]
fn g19_106_an_answer_reaches_the_session_and_a_dropped_card_sends_nothing() {
    let rig = Rig::new(vec![ask_request()]);
    let s = rig.session("7");
    rig.hub.post(&s, "làm đi").unwrap();
    rig.until("the card", || !rig.hub.view(&s).cards.is_empty());
    let card = rig.hub.view(&s).cards[0].id.clone();
    rig.hub
        .act(
            &s,
            PaneAct::Decide(card, Decision::Answer(vec![vec!["Cắt".into()]])),
        )
        .unwrap();
    rig.until("the turn ends", || !rig.hub.view(&s).running);
    assert!(
        rig.hub
            .view(&s)
            .lines
            .iter()
            .any(|l| matches!(&l.event, E::ToolResult { summary, .. } if summary.contains("Cắt")))
    );
    assert!(rig.records().is_empty());
}

/// MN-15 (`docs/specs/mo-don-nhanh.md` A6): nothing is given to the AI from an order that is being read.
#[test]
fn mn_15_the_ai_waits_for_the_order() {
    #[component]
    fn Root(view: PaneView, wait: bool) -> Element {
        rsx! { AiPane { view, input: "làm đi", wait, on: move |_: PaneAct| {} } }
    }
    let off = |wait: bool, role: &str| {
        let view = PaneView::default();
        let mut dom = VirtualDom::new_with_props(Root, RootProps { view, wait });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        let at = h.find(&format!("data-role=\"{role}\"")).unwrap();
        let from = h[..at].rfind('<').unwrap();
        h[from..at + h[at..].find('>').unwrap()].contains("disabled=")
    };
    for role in ["ai-start", "ai-send"] {
        assert!(off(true, role) && !off(false, role), "{role}");
    }
}

/// Companies A and B in the data folder of `rig`; A is the one of the `ohta-` skills.
fn companies(rig: &Rig) -> [String; 2] {
    use ahw_core::cong_ty::{Companies, Company, Place};
    [("Công ty A", Some("ohta")), ("Công ty B", None)].map(|(ten, own)| {
        let mut c = Company::new(
            ten,
            Place::Chu {
                plugin: "ohta-kho".into(),
                dia_chi: "https://a:1".into(),
                chung_chi: String::new(),
            },
        );
        c.tien_to = own.map(str::to_owned);
        let ma = c.ma.clone();
        (Companies::new(rig.dir.path()).update(|b| b.add(c))).unwrap();
        ma
    })
}

#[test]
fn g30_30_an_order_of_nobody_waits_until_it_is_given_a_company() {
    let rig = Rig::new(vec![]);
    rig.finish.store(true, Ordering::SeqCst);
    let [a, _] = companies(&rig);
    let s = rig.session("1");
    rig.hub.act(&s, PaneAct::Start).unwrap();
    rig.until("the refusal", || rig.hub.view(&s).notice.is_some());
    let view = rig.hub.view(&s);
    assert!(view.notice.unwrap().contains("chưa thuộc công ty nào"));
    assert_eq!(view.company.as_ref().unwrap().now, None);
    assert_eq!(view.queued.len(), 1, "the work is kept");
    assert!(
        rig.seen.lock().unwrap().runs.is_empty(),
        "nothing was started"
    );
    let html = html(rig.hub.view(&s));
    assert!(
        html.contains("Công ty A") && html.contains(crate::strings::t("order.ai.company_none"))
    );
    // Given to a company it goes on by itself.
    rig.hub.act(&s, PaneAct::Company(a)).unwrap();
    rig.until("the turn", || !rig.seen.lock().unwrap().runs.is_empty());
}

#[test]
fn g30_31_the_skills_of_one_company_do_not_run_for_another() {
    let rig = Rig::new(vec![]);
    rig.finish.store(true, Ordering::SeqCst);
    let [_, b] = companies(&rig);
    let s = rig.session("1");
    rig.hub.act(&s, PaneAct::Company(b)).unwrap();
    rig.hub.act(&s, PaneAct::Start).unwrap();
    rig.until("the refusal", || rig.hub.view(&s).notice.is_some());
    let why = rig.hub.view(&s).notice.unwrap();
    assert!(
        why.contains("ohta-lamdon") && why.contains("Công ty B"),
        "{why}"
    );
    assert!(rig.seen.lock().unwrap().runs.is_empty());
}

#[test]
fn g30_32_another_company_means_a_new_chat() {
    let rig = Rig::new(vec![]);
    rig.finish.store(true, Ordering::SeqCst);
    let [a, b] = companies(&rig);
    let s = rig.session("1");
    rig.hub.act(&s, PaneAct::Company(a)).unwrap();
    rig.hub.act(&s, PaneAct::Send("câu một".into())).unwrap();
    rig.until("the first turn", || {
        let v = rig.hub.view(&s);
        v.started && !v.running && v.queued.is_empty()
    });
    rig.hub.act(&s, PaneAct::Company(b)).unwrap();
    assert!(rig.hub.view(&s).company.unwrap().moved);
    rig.hub.act(&s, PaneAct::Send("câu hai".into())).unwrap();
    rig.until("the refusal", || rig.hub.view(&s).notice.is_some());
    assert_eq!(rig.seen.lock().unwrap().runs.len(), 1);
    rig.hub.act(&s, PaneAct::NewChat).unwrap();
    rig.until("the second turn", || {
        rig.seen.lock().unwrap().runs.len() == 2
    });
    let lines = format!("{:?}", rig.hub.view(&s).lines);
    assert!(
        lines.contains("câu hai") && !lines.contains("câu một"),
        "{lines}"
    );
}
