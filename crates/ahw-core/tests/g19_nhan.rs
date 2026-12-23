//! G19 batch 3, part 2: taking orders from Teams, the status table, the tools of the
//! coordinator and the usage limit (G19-113 to G19-129). The plugin and Claude Code are
//! fakes; nothing leaves the machine.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::confirm::Confirmer;
use ahw_core::assistant::session::SessionEvent as E;
use ahw_core::claude::{Cli, Engine, Mode, Pipe};
use ahw_core::donai::board::{Board, State};
use ahw_core::donai::coordinator;
use ahw_core::donai::inbox::{Delivery, Inbox, Job, NoticeKind, OVERLAP_MS, Origin};
use ahw_core::donai::intake::QuickCommand;
use ahw_core::donai::order::{OrderRef, ensure_chat};
use ahw_core::donai::outbox::{Draft, Outbox, SendError, Sender};
use ahw_core::donai::settings::{Person, Settings};
use ahw_core::donai::status::{self, Waiting};
use ahw_core::donai::teams::{PluginRun, Ran, RunError};
use ahw_core::donai::tools::outbox_dir;
use ahw_core::donai::{Permit, Rules, SendKind};
use serde_json::{Value, json};

#[path = "support/agent_rig.rs"]
mod agent_rig;
#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/tool_rig.rs"]
mod tool_rig;
use agent_rig::{Chat, chat};
use fake_model::FakeModel;
use tool_rig::rig;

static NO: AtomicBool = AtomicBool::new(false);

/// The time the switch is turned on in these tests.
const ON: u64 = 1_800_000_000_000;
const MIN: u64 = 60_000;

struct Fake {
    /// What `tab nhan-viec` answers; an error text makes the run fail.
    feed: Mutex<Result<Value, String>>,
    /// (arguments, stdin) of every run.
    calls: Mutex<Vec<(Vec<String>, Value)>>,
}

impl Fake {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            feed: Mutex::new(Ok(feed(vec![], vec![]))),
            calls: Mutex::default(),
        })
    }

    fn set(&self, v: Value) {
        *self.feed.lock().unwrap() = Ok(v);
    }

    fn fail(&self, why: &str) {
        *self.feed.lock().unwrap() = Err(why.into());
    }

    fn polls(&self) -> Vec<Value> {
        (self.calls.lock().unwrap().iter())
            .filter(|(a, _)| a.iter().any(|x| x == "nhan-viec"))
            .map(|(_, v)| v.clone())
            .collect()
    }
}

impl PluginRun for Fake {
    fn run(&self, args: &[&str], stdin: &Value, _: Duration) -> Result<Ran, RunError> {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        self.calls
            .lock()
            .unwrap()
            .push((args.clone(), stdin.clone()));
        let out = if args.iter().any(|x| x == "nhan-viec") {
            self.feed.lock().unwrap().clone()
        } else if stdin["don"] == "404" {
            return Ok(Ran {
                code: Some(1),
                stdout: json!({"error": "Không có đơn"}).to_string(),
                stderr: String::new(),
            });
        } else {
            Ok(json!({"result": {"ma": "AB-7", "do_kho": "2", "nguoi_check": "Người Kiểm"}}))
        };
        Ok(match out {
            Ok(v) => Ran {
                code: Some(0),
                stdout: v.to_string(),
                stderr: String::new(),
            },
            Err(e) => Ran {
                code: Some(1),
                stdout: String::new(),
                stderr: e,
            },
        })
    }
}

fn feed(tin: Vec<Value>, giao: Vec<Value>) -> Value {
    json!({
        "ai": {"id": "ai", "ten": "Máy AI"},
        "chu": {"id": "po", "ten": "Chủ Đơn"},
        "tin": tin, "giao": giao, "moc": {"n": 1}, "loi": [],
    })
}

fn msg(id: &str, from: &str, text: &str, at_ms: u64) -> Value {
    let name = match from {
        "po" => "Chủ Đơn",
        "ai" => "Máy AI",
        _ => "Người Lạ",
    };
    json!({"id": id, "nguon": "Đơn hàng", "don": "7", "ma": "AB-7", "nguoi_id": from,
        "nguoi": name, "noi_dung": text, "luc_ms": at_ms, "tep": []})
}

fn assigned(by: &str, at_ms: u64) -> Value {
    let name = match by {
        "po" => "Chủ Đơn",
        "" => "",
        _ => "Người Lạ",
    };
    json!({"nguon": "Đơn hàng", "don": "7", "ma": "AB-7", "boi_id": by, "boi": name,
        "luc_ms": at_ms})
}

fn order() -> OrderRef {
    OrderRef {
        plugin: "teams".into(),
        source: "Đơn hàng".into(),
        id: "7".into(),
    }
}

struct Box7 {
    dir: tempfile::TempDir,
    fake: Arc<Fake>,
}

impl Box7 {
    fn off() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
            fake: Fake::new(),
        }
    }

    fn on() -> Self {
        let b = Self::off();
        Settings::turn_on(b.path(), ON).unwrap();
        b
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn inbox(&self) -> Inbox {
        Inbox::new(self.path())
    }

    fn poll(&self, now: u64) {
        self.inbox().poll(&*self.fake, "teams", now).unwrap();
    }

    fn jobs(&self) -> Vec<Job> {
        self.inbox().pending().iter().map(|d| d.job).collect()
    }

    fn one(&self) -> Delivery {
        let all = self.inbox().pending();
        assert_eq!(all.len(), 1, "{all:?}");
        all[0].clone()
    }

    fn finish_all(&self) {
        for d in self.inbox().pending() {
            self.inbox().done(&d.id).unwrap();
        }
    }
}

#[test]
fn g19_113_with_the_switch_off_the_plugin_is_not_asked_and_nothing_wakes() {
    let b = Box7::off();
    b.fake
        .set(feed(vec![msg("m1", "po", "/lamdon", ON + 1)], vec![]));
    b.poll(ON + MIN);
    assert!(b.fake.calls.lock().unwrap().is_empty());
    assert!(b.inbox().pending().is_empty() && b.inbox().notices().is_empty());
}

#[test]
fn g19_114_switching_on_records_the_time_and_the_list_starts_with_the_workflow_account() {
    let b = Box7::off();
    assert_eq!(Settings::load(b.path()).allowed, None);
    let s = Settings::turn_on(b.path(), ON).unwrap();
    assert!(s.auto);
    assert_eq!(s.on_since_ms, Some(ON));
    b.poll(ON + MIN);
    let s = Settings::load(b.path());
    assert_eq!(
        s.allowed,
        Some(vec![Person {
            id: "po".into(),
            name: "Chủ Đơn".into()
        }])
    );
    assert_eq!(b.fake.polls()[0]["tu_ms"], ON);
    let s = Settings::turn_off(b.path()).unwrap();
    assert!(!s.auto);
    assert_eq!(s.on_since_ms, None);
}

#[test]
fn g19_115_a_quick_command_of_an_allowed_person_starts_a_session_once() {
    let b = Box7::on();
    b.fake
        .set(feed(vec![msg("m1", "po", "/lamdon", ON + 1)], vec![]));
    b.poll(ON + MIN);
    let d = b.one();
    assert_eq!(d.job, Job::Start);
    assert_eq!(d.origin, Origin::Teams);
    assert_eq!(d.order, Some(order()));
    assert_eq!(d.code, "AB-7");
    assert!(d.text.starts_with("/ohta-lamdon AB-7\n"), "{}", d.text);
    assert!(
        d.text.contains("<tin-teams>") && d.text.contains("Chủ Đơn"),
        "{}",
        d.text
    );
    b.poll(ON + 2 * MIN);
    assert_eq!(b.jobs(), [Job::Start]);
    b.finish_all();
    b.poll(ON + 3 * MIN);
    assert!(b.inbox().pending().is_empty());
}

#[test]
fn g19_116_after_a_restart_what_was_missed_is_taken_once_and_old_messages_never() {
    let b = Box7::on();
    b.fake.set(feed(
        vec![msg("old", "po", "/lamdon", ON - 1)],
        vec![assigned("po", ON - 1)],
    ));
    b.poll(ON + MIN);
    assert!(b.inbox().pending().is_empty());
    // The app was closed for a day.
    let later = ON + 24 * 60 * MIN;
    b.fake
        .set(feed(vec![msg("m2", "po", "/lamdon", ON + 5 * MIN)], vec![]));
    b.poll(later);
    let polls = b.fake.polls();
    assert_eq!(polls[1]["tu_ms"], ON);
    assert_eq!(polls[1]["moc"], json!({"n": 1}));
    assert_eq!(b.jobs(), [Job::Start]);
    b.finish_all();
    b.poll(later + MIN);
    assert_eq!(b.fake.polls()[2]["tu_ms"], later - OVERLAP_MS);
    assert!(b.inbox().pending().is_empty());
}

#[test]
fn g19_117_a_stranger_only_gets_a_line_at_the_bell_once() {
    let b = Box7::on();
    b.fake
        .set(feed(vec![msg("m1", "x", "/lamdon", ON + 1)], vec![]));
    b.poll(ON + MIN);
    b.poll(ON + 2 * MIN);
    assert!(b.inbox().pending().is_empty());
    let notices = b.inbox().notices();
    assert_eq!(notices.len(), 1, "{notices:?}");
    let n = &notices[0];
    assert_eq!(n.kind, NoticeKind::Stranger);
    assert_eq!((n.who.as_str(), n.code.as_str()), ("Người Lạ", "AB-7"));
    assert_eq!(
        n.add,
        Some(Person {
            id: "x".into(),
            name: "Người Lạ".into()
        })
    );
    b.inbox()
        .clear_notices(std::slice::from_ref(&n.id))
        .unwrap();
    assert!(b.inbox().notices().is_empty());
    // Added afterwards: the old message is not taken again.
    Settings::allow(b.path(), n.add.clone().unwrap()).unwrap();
    b.poll(ON + 3 * MIN);
    assert!(b.inbox().pending().is_empty() && b.inbox().notices().is_empty());
}

#[test]
fn g19_118_what_the_ai_posted_never_wakes_it() {
    let b = Box7::on();
    Settings::allow(
        b.path(),
        Person {
            id: "ai".into(),
            name: "Máy AI".into(),
        },
    )
    .unwrap();
    b.fake.set(feed(
        vec![msg("m1", "ai", "/lamdon", ON + 1)],
        vec![
            json!({"nguon": "Đơn hàng", "don": "8", "ma": "AB-8", "boi_id": "ai",
            "boi": "Máy AI", "luc_ms": ON + 1}),
        ],
    ));
    b.poll(ON + MIN);
    assert!(b.inbox().pending().is_empty() && b.inbox().notices().is_empty());
}

#[test]
fn g19_119_an_assignment_counts_only_from_a_known_allowed_person() {
    let b = Box7::on();
    b.fake.set(feed(vec![], vec![assigned("", ON + 1)]));
    b.poll(ON + MIN);
    b.poll(ON + 2 * MIN);
    assert!(b.inbox().pending().is_empty());
    let notices = b.inbox().notices();
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert_eq!(notices[0].kind, NoticeKind::UnknownAssigner);
    assert_eq!(notices[0].add, None);

    let b = Box7::on();
    b.fake.set(feed(vec![], vec![assigned("x", ON + 1)]));
    b.poll(ON + MIN);
    assert!(b.inbox().pending().is_empty());
    assert_eq!(b.inbox().notices()[0].kind, NoticeKind::Stranger);

    let b = Box7::on();
    b.fake.set(feed(vec![], vec![assigned("po", ON + 1)]));
    b.poll(ON + MIN);
    b.poll(ON + 2 * MIN);
    let d = b.one();
    assert_eq!((d.job, d.order.clone()), (Job::Start, Some(order())));
    assert!(d.text.starts_with("/ohta-lamdon AB-7\n"), "{}", d.text);

    // The order already has a session.
    let b = Box7::on();
    ensure_chat(b.path(), &order()).unwrap();
    b.fake.set(feed(vec![], vec![assigned("po", ON + 1)]));
    b.poll(ON + MIN);
    assert!(b.inbox().pending().is_empty());

    // The command and the assignment of one order come together: one start.
    let b = Box7::on();
    b.fake.set(feed(
        vec![msg("m1", "po", "/lamdon", ON + 1)],
        vec![assigned("po", ON + 2)],
    ));
    b.poll(ON + MIN);
    assert_eq!(b.jobs(), [Job::Start]);
}

#[test]
fn g19_120_stop_drops_what_still_waits_for_the_order() {
    let b = Box7::on();
    b.fake
        .set(feed(vec![msg("m1", "po", "/lamdon", ON + 1)], vec![]));
    b.poll(ON + MIN);
    b.fake
        .set(feed(vec![msg("m2", "po", "/dung", ON + 2)], vec![]));
    b.poll(ON + 2 * MIN);
    assert_eq!(b.jobs(), [Job::Stop]);
    assert_eq!(b.one().order, Some(order()));
}

#[test]
fn g19_121_without_a_command_the_session_gets_it_or_else_the_coordinator() {
    let b = Box7::on();
    b.fake.set(feed(
        vec![msg("m1", "po", "xem giúp đơn này", ON + 1)],
        vec![],
    ));
    b.poll(ON + MIN);
    let d = b.one();
    assert_eq!(d.job, Job::Coordinator);
    assert!(
        d.text.contains("nguồn `Đơn hàng`") && d.text.contains("id `7`"),
        "{}",
        d.text
    );

    let b = Box7::on();
    ensure_chat(b.path(), &order()).unwrap();
    b.fake
        .set(feed(vec![msg("m1", "po", "sửa lại lỗ", ON + 1)], vec![]));
    b.poll(ON + MIN);
    assert_eq!(b.one().job, Job::Message);
}

#[test]
fn g19_122_switch_off_and_a_removed_person_hold_what_waits_back() {
    let b = Box7::on();
    b.fake
        .set(feed(vec![msg("m1", "po", "/lamdon", ON + 1)], vec![]));
    b.poll(ON + MIN);
    let local = Delivery {
        id: "local".into(),
        job: Job::Message,
        origin: Origin::Local,
        order: Some(order()),
        code: "AB-7".into(),
        text: "làm tiếp".into(),
        files: vec![],
        sender_id: String::new(),
        at_ms: ON,
        not_before_ms: ON + 10 * MIN,
        started: false,
    };
    b.inbox().push(local.clone()).unwrap();
    b.inbox().push(local).unwrap();
    assert_eq!(b.inbox().pending().len(), 2, "pushed once");
    // Not before its time.
    assert_eq!(b.inbox().due(ON + MIN).unwrap().len(), 1);
    assert_eq!(b.inbox().due(ON + 11 * MIN).unwrap().len(), 2);
    Settings::update(b.path(), |s| s.allowed = Some(Vec::new())).unwrap();
    let due = b.inbox().due(ON + 11 * MIN).unwrap();
    assert_eq!(due.len(), 1, "{due:?}");
    assert_eq!(due[0].id, "local");

    let b = Box7::on();
    b.fake
        .set(feed(vec![msg("m1", "po", "/lamdon", ON + 1)], vec![]));
    b.poll(ON + MIN);
    Settings::turn_off(b.path()).unwrap();
    assert!(b.inbox().due(ON + 2 * MIN).unwrap().is_empty());
    assert!(b.inbox().pending().is_empty());
}

#[test]
fn g19_123_the_work_is_on_disk_before_the_message_counts_as_handled() {
    let b = Box7::on();
    b.fake
        .set(feed(vec![msg("m1", "po", "/lamdon", ON + 1)], vec![]));
    b.poll(ON + MIN);
    let dir = outbox_dir(b.path());
    let seen: Vec<String> =
        serde_json::from_slice(&std::fs::read(dir.join("seen.json")).unwrap()).unwrap();
    assert!(seen.contains(&"m1".to_owned()));
    // A crash between the two writes: only the mark is missing.
    std::fs::remove_file(dir.join("seen.json")).unwrap();
    b.poll(ON + 2 * MIN);
    assert_eq!(b.jobs(), [Job::Start]);
    // A start that the app did not finish is still there after a restart.
    let id = b.one().id;
    b.inbox().start(&id).unwrap();
    assert!(b.one().started);
}

#[test]
fn g19_124_an_incomplete_read_does_not_move_the_mark() {
    let b = Box7::on();
    b.poll(ON + 20 * MIN);
    let mut half = feed(vec![], vec![]);
    half["loi"] = json!(["Đơn hàng: Graph 503"]);
    half["moc"] = json!({"n": 2});
    b.fake.set(half);
    b.poll(ON + 40 * MIN);
    b.fake.fail("mất mạng");
    assert!(b.inbox().poll(&*b.fake, "teams", ON + 60 * MIN).is_err());
    b.fake.set(feed(vec![], vec![]));
    b.poll(ON + 80 * MIN);
    let polls = b.fake.polls();
    let from = ON + 20 * MIN - OVERLAP_MS;
    assert_eq!(polls[2]["tu_ms"], from);
    assert_eq!(polls[3]["tu_ms"], from);
    assert_eq!(polls[3]["moc"], json!({"n": 2}));
}

struct Teams;

impl Sender for Teams {
    fn difficulty(&self, _: &str) -> Result<String, String> {
        Ok("1".into())
    }
    fn send(&self, _: &Permit, _: &Draft) -> Result<(), SendError> {
        Ok(())
    }
    fn was_sent(&self, _: &Draft, _: u64) -> Result<bool, String> {
        Ok(false)
    }
}

fn send(data: &Path, kind: SendKind, text: &str, auto: bool, at: u64) {
    let draft = Draft {
        order: order().key(),
        kind,
        text: text.into(),
        tags: vec![],
        files: vec![],
        columns: BTreeMap::new(),
    };
    Outbox::open(&outbox_dir(data))
        .unwrap()
        .submit(&draft, &Teams, auto, &Rules::default(), at)
        .unwrap();
}

#[test]
fn g19_125_the_status_table_says_what_each_order_waits_for_and_what_was_sent() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    std::fs::create_dir_all(outbox_dir(data)).unwrap();
    assert!(status::rows(data, ON).unwrap().is_empty());
    let board = Board::open(&outbox_dir(data).join("board.json")).unwrap();
    board.set(&order().key(), State::Done).unwrap();
    Inbox::new(data)
        .set_code(&order(), "AB-7", Some("2"))
        .unwrap();
    send(data, SendKind::Check, "Nhờ check", true, ON);
    let row = status::rows(data, ON + MIN).unwrap().remove(0);
    assert_eq!((row.code.as_str(), row.level.as_str()), ("AB-7", "2"));
    assert_eq!(row.waiting, Waiting::Reply);
    assert_eq!(row.sends.len(), 1);
    assert!(row.sends[0].auto && row.sends[0].kind == SendKind::Check);
    assert!(
        status::waiting_reply(data)
            .unwrap()
            .contains(&order().key())
    );
    // The reply comes.
    Inbox::new(data).replied(&order(), ON + 2 * MIN).unwrap();
    assert!(status::waiting_reply(data).unwrap().is_empty());
    send(data, SendKind::Check, "Gửi lại", true, ON + 3 * MIN);
    assert!(!status::waiting_reply(data).unwrap().is_empty());
    send(data, SendKind::Submit, "Xong", false, ON + 4 * MIN);
    let row = status::rows(data, ON + 5 * MIN).unwrap().remove(0);
    assert_eq!(row.waiting, Waiting::Approval);
}

fn coordinator_tools(data: &Path, fake: &Arc<Fake>) -> ahw_core::claude::OrderSession {
    let fake = Arc::clone(fake);
    coordinator::session(
        data,
        Arc::new(move || Some(("teams".to_owned(), Arc::clone(&fake) as Arc<dyn PluginRun>))),
    )
}

#[test]
fn g19_126_the_coordinator_lists_and_hands_over_and_has_no_way_to_send() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::new();
    let s = coordinator_tools(dir.path(), &fake);
    let names: Vec<&str> = s.tools.iter().map(|t| t.spec.name.as_str()).collect();
    assert_eq!(names, ["tinh_trang", "mo_phien"]);
    assert!((s.call)("gui_check", &json!({"noi_dung": "x"})).is_err());
    assert!((s.call)("nop_bai", &json!({"noi_dung": "x"})).is_err());
    let none = json!({"nguon": "Đơn hàng", "don": "404", "tin": "làm"});
    assert!((s.call)("mo_phien", &none).is_err());
    assert!(Inbox::new(dir.path()).pending().is_empty());
    let args = json!({"nguon": "Đơn hàng", "don": "7", "tin": "làm đơn này"});
    (s.call)("mo_phien", &args).unwrap();
    let d = Inbox::new(dir.path()).pending().remove(0);
    assert_eq!((d.job, d.origin), (Job::Start, Origin::Local));
    assert_eq!(d.order, Some(order()));
    assert!(
        d.text.starts_with("/ohta-lamdon AB-7\n") && d.text.contains("làm đơn này"),
        "{}",
        d.text
    );
    (s.call)("tinh_trang", &json!({})).unwrap();
    assert!(
        fake.calls
            .lock()
            .unwrap()
            .iter()
            .all(|(a, _)| !a.contains(&"gui-tin".to_owned()))
    );
}

struct FakeCli {
    requests: Vec<Value>,
    lines: Arc<Mutex<Vec<Value>>>,
    args: Arc<Mutex<Vec<String>>>,
    result: Value,
}

struct FakePipe {
    requests: Vec<Value>,
    lines: Arc<Mutex<Vec<Value>>>,
    result: Value,
    out: VecDeque<String>,
}

impl Cli for FakeCli {
    fn open(&self, args: &[String], _: &Path) -> Result<Box<dyn Pipe>, String> {
        *self.args.lock().unwrap() = args.to_vec();
        Ok(Box::new(FakePipe {
            requests: self.requests.clone(),
            lines: Arc::clone(&self.lines),
            result: self.result.clone(),
            out: VecDeque::new(),
        }))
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
        self.lines.lock().unwrap().push(v.clone());
        if v["request"]["subtype"] == "initialize" {
            self.out.push_back(
                json!({"type": "control_response", "response":
                    {"subtype": "success", "request_id": "init", "response": {}}})
                .to_string(),
            );
        }
        if v["type"] == "user" {
            self.out.extend(self.requests.iter().map(Value::to_string));
            self.out.push_back(self.result.to_string());
        }
        Ok(())
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        let line = self.out.pop_front();
        if line.is_none() {
            std::thread::sleep(wait.min(Duration::from_millis(10)));
        }
        Ok(line)
    }
}

fn ok_result() -> Value {
    json!({"type": "result", "is_error": false, "session_id": "s", "result": "ok"})
}

fn engine(cli: FakeCli, dirs: Vec<PathBuf>) -> Engine {
    Engine {
        cli: Arc::new(cli),
        model: None,
        effort: None,
        mode: Mode::Auto,
        dirs,
    }
}

#[test]
fn g19_127_every_tool_of_claude_code_is_denied_to_the_coordinator() {
    let r = rig();
    let folder = tempfile::tempdir().unwrap();
    let hook = |id: &str, tool: &str, input: Value| {
        json!({"type": "control_request", "request_id": id, "request": {
            "subtype": "hook_callback", "callback_id": "h0", "tool_use_id": id,
            "input": {"tool_name": tool, "tool_input": input}}})
    };
    let requests = vec![
        hook("a", "Bash", json!({"command": "echo 1"})),
        hook("b", "Read", json!({"file_path": folder.path().join("x")})),
        hook("c", "mcp__teams__list_messages", json!({})),
        json!({"type": "control_request", "request_id": "d", "request": {
            "subtype": "can_use_tool", "tool_name": "Write",
            "input": {"file_path": "x"}, "tool_use_id": "d"}}),
    ];
    let lines: Arc<Mutex<Vec<Value>>> = Arc::default();
    let args: Arc<Mutex<Vec<String>>> = Arc::default();
    let cli = FakeCli {
        requests,
        lines: Arc::clone(&lines),
        args: Arc::clone(&args),
        result: ok_result(),
    };
    let model = FakeModel::from_value(json!({"steps": [{"text": "unused"}]}));
    let Chat { agent, .. } = chat(&r, &model, 100_000, AssistantSettings::default());
    let agent = agent
        .with_confirmer(Arc::new(Confirmer::with_timeout(Duration::from_secs(1))))
        .with_claude(engine(cli, vec![folder.path().to_owned()]))
        .with_coordinator(coordinator_tools(r.dir.path(), &Fake::new()));
    agent.run_turn("tình trạng?", None, &NO).unwrap();
    let lines = lines.lock().unwrap().clone();
    let answer = |id: &str| {
        (lines.iter())
            .find(|l| l["response"]["request_id"] == id)
            .map(|l| l["response"]["response"].to_string())
            .unwrap_or_default()
    };
    for id in ["a", "b", "c", "d"] {
        assert!(answer(id).contains("deny"), "{id}: {}", answer(id));
    }
    assert!(
        args.lock()
            .unwrap()
            .iter()
            .any(|a| a == "--strict-mcp-config")
    );
}

#[test]
fn g19_128_a_refusal_for_the_usage_limit_records_when_it_opens_again() {
    let r = rig();
    let folder = tempfile::tempdir().unwrap();
    let resets = 1_900_000_000u64;
    let cli = FakeCli {
        requests: vec![json!({"type": "rate_limit_event",
            "rate_limit_info": {"status": "rejected", "resetsAt": resets}})],
        lines: Arc::default(),
        args: Arc::default(),
        result: json!({"type": "result", "is_error": true, "session_id": "s",
            "result": "usage limit reached"}),
    };
    let model = FakeModel::from_value(json!({"steps": [{"text": "unused"}]}));
    let Chat { agent, log } = chat(&r, &model, 100_000, AssistantSettings::default());
    let agent = agent.with_claude(engine(cli, vec![folder.path().to_owned()]));
    assert!(agent.run_turn("làm đơn", None, &NO).is_err());
    let events: Vec<E> = log.events().unwrap().into_iter().map(|l| l.event).collect();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, E::Limit { resets_ms } if *resets_ms == resets * 1000)),
        "{events:?}"
    );
}

#[test]
fn g19_129_the_settings_of_intake_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let s = Settings::load(dir.path());
    assert!(s.keep_warm);
    assert_eq!(s.commands, QuickCommand::defaults());
    Settings::update(dir.path(), |s| {
        s.keep_warm = false;
        s.owner = "Người Phụ Trách".into();
        s.commands.push(QuickCommand {
            name: "/ve".into(),
            skill: "ve".into(),
            on: true,
        });
    })
    .unwrap();
    let p = Person {
        id: "a".into(),
        name: "An".into(),
    };
    Settings::allow(dir.path(), p.clone()).unwrap();
    Settings::allow(dir.path(), p.clone()).unwrap();
    let s = Settings::load(dir.path());
    assert!(!s.keep_warm && !s.auto);
    assert_eq!(s.commands.len(), 5);
    assert_eq!(s.allowed, Some(vec![p]));
}
