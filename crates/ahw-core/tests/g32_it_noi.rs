//! G32 part 1: the heart on a message the AI took, and the one message that says the AI cannot
//! do an order. The Teams plugin is a fake; nothing leaves the machine.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ahw_core::claude::OrderSession;
use ahw_core::donai::board::Board;
use ahw_core::donai::inbox::{Inbox, Job};
use ahw_core::donai::order::{OrderRef, ensure_chat};
use ahw_core::donai::outbox::{Outbox, Outcome, Record, Status};
use ahw_core::donai::settings::Settings;
use ahw_core::donai::teams::{PluginRun, Ran, RunError, Teams};
use ahw_core::donai::tools::{Desk, order_session, outbox_dir};
use ahw_core::donai::{Rules, SendKind, Verdict, gate};
use serde_json::{Value, json};

const ON: u64 = 1_800_000_000_000;
const TOOL: &str = "bao_khong_lam_duoc";

struct Fake {
    level: &'static str,
    /// The column of the person in charge.
    charge: &'static str,
    feed: Mutex<Value>,
    /// What `gui-tin` answers, when it is not the usual.
    refuse: Mutex<Option<&'static str>>,
    /// (arguments, stdin) of every run.
    calls: Mutex<Vec<(Vec<String>, Value)>>,
}

impl Fake {
    fn new(level: &'static str) -> Arc<Self> {
        Self::with(level, "Trách")
    }

    fn with(level: &'static str, charge: &'static str) -> Arc<Self> {
        Arc::new(Self {
            level,
            charge,
            feed: Mutex::default(),
            refuse: Mutex::default(),
            calls: Mutex::default(),
        })
    }

    /// The runs whose command line has `command`.
    fn ran(&self, command: &str) -> Vec<(Vec<String>, Value)> {
        (self.calls.lock().unwrap().iter())
            .filter(|(a, _)| a.iter().any(|x| x == command))
            .cloned()
            .collect()
    }
}

impl PluginRun for Fake {
    fn run(&self, args: &[&str], stdin: &Value, _: Duration) -> Result<Ran, RunError> {
        let owned = args.iter().map(|a| (*a).to_owned()).collect();
        self.calls.lock().unwrap().push((owned, stdin.clone()));
        let out = match args {
            ["tab", "tai-khoan", "ai"] => json!({"tai_khoan": "AI", "mot_lan": true}),
            ["tab", "nhan-viec"] => self.feed.lock().unwrap().clone(),
            ["tab", "cua-so-don", "chat-thanh-vien"] => json!({"thanh_vien": [
                {"ten": "Người Giao"}, {"ten": "Người Kiểm"}, {"ten": "Người Phụ Trách"}]}),
            ["tab", "cua-so-don", "chat-doc", ..] => json!({"chuoi": [
                {"id": "c1", "tin": [{"id": "c1"}, {"id": "m0"}]},
                {"id": "c2", "tin": [{"id": "c2"}, {"id": "m1"}]}]}),
            ["tab", "cua-so-don", "chat-cam-xuc", ..] => json!({"lenh": "chat-cam-xuc"}),
            ["tool", "doc-don"] => json!({"result": {"id": "7", "ma": "AB-7",
                "do_kho": self.level, "nguoi_check": "Người Kiểm", "trang_thai": "Đang triển khai",
                "cot": {"担当者 (Phụ Trách)": self.charge}}}),
            ["tool", "doc-chuoi"] => json!({"result": {"tin": []}}),
            ["tool", "gui-tin"] => match *self.refuse.lock().unwrap() {
                Some(why) => json!({"error": why}),
                None => json!({"result": {"chuoi": "c1"}}),
            },
            _ => json!({"result": {}}),
        };
        Ok(Ran {
            code: Some(0),
            stdout: out.to_string(),
            stderr: String::new(),
        })
    }
}

fn order() -> OrderRef {
    OrderRef {
        plugin: "teams".into(),
        source: "Đơn hàng".into(),
        id: "7".into(),
    }
}

struct Rig {
    dir: tempfile::TempDir,
    fake: Arc<Fake>,
    board: Arc<Board>,
}

impl Rig {
    fn new(fake: Arc<Fake>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        Settings::turn_on(dir.path(), ON).unwrap();
        std::fs::create_dir_all(order().folder(dir.path())).unwrap();
        let board = Board::open(&outbox_dir(dir.path()).join("board.json")).unwrap();
        Self {
            dir,
            fake,
            board: Arc::new(board),
        }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn teams(&self) -> Teams {
        Teams::new(Arc::clone(&self.fake) as Arc<dyn PluginRun>, order())
    }

    /// The tools of one turn.
    fn turn(&self) -> OrderSession {
        let teams = Arc::new(self.teams());
        let board = Arc::clone(&self.board);
        order_session(Arc::new(Desk::new(order(), self.path(), teams, board)))
    }

    fn records(&self) -> Vec<Record> {
        Outbox::open(&outbox_dir(self.path())).unwrap().records()
    }

    /// One read of Teams that gives these messages and assignments.
    fn hear(&self, tin: Vec<Value>, giao: Vec<Value>) {
        *self.fake.feed.lock().unwrap() = json!({
            "ai": {"id": "ai", "ten": "Máy AI"}, "chu": {"id": "giao", "ten": "Người Giao"},
            "tin": tin, "giao": giao, "moc": null, "loi": []});
        let inbox = Inbox::new(self.path());
        inbox.poll(&*self.fake, "teams", ON + 60_000).unwrap();
    }

    fn given(self) -> Self {
        self.hear(vec![msg("m1", "giao", "Người Giao", "/lamdon")], vec![]);
        self
    }
}

fn msg(id: &str, who: &str, name: &str, text: &str) -> Value {
    json!({"id": id, "nguon": "Đơn hàng", "don": "7", "ma": "AB-7", "nguoi_id": who,
        "nguoi": name, "noi_dung": text, "luc_ms": ON + 1, "tep": []})
}

fn call(s: &OrderSession, name: &str, args: Value) -> Result<String, String> {
    (s.call)(name, &args).map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
}

fn cannot() -> Value {
    json!({"vi_sao": "Đơn không có bản vẽ.", "can_gi": "Người giao đính bản vẽ vào đơn."})
}

#[test]
fn g32_01_an_outbox_of_before_is_read_and_the_new_kind_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let old = json!({"records": [{"id": "a", "at_ms": 1, "status": "sent", "auto": true,
        "level": 2, "unsure_ms": null, "draft": {"order": "x", "kind": "question",
            "text": "Lỗ nào?", "tags": [], "files": [], "columns": {}}}]});
    std::fs::write(dir.path().join("outbox.json"), old.to_string()).unwrap();
    let records = Outbox::open(dir.path()).unwrap().records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].kind, SendKind::Question);

    let rig = Rig::new(Fake::new("2")).given();
    call(&rig.turn(), TOOL, cannot()).unwrap();
    assert_eq!(rig.records()[0].kind, SendKind::Unable);
}

#[test]
fn g32_02_it_has_the_rights_of_a_check_at_every_level() {
    let rules = Rules::default();
    for level in 0..=6 {
        for on in [true, false] {
            assert_eq!(
                gate(SendKind::Unable, level, on, &rules),
                gate(SendKind::Check, level, on, &rules),
                "{level} {on}"
            );
        }
    }
    assert_eq!(gate(SendKind::Unable, 3, true, &rules), Verdict::Send);
    assert_eq!(gate(SendKind::Unable, 4, true, &rules), Verdict::Approve);
}

#[test]
fn g32_03_one_message_goes_to_who_gave_the_order_and_ends_the_turn() {
    let rig = Rig::new(Fake::new("2")).given();
    let s = rig.turn();
    let said = call(&s, TOOL, cannot()).unwrap();
    assert!(said.contains("Đã gửi") && said.contains("Dừng"), "{said}");
    let sent = rig.fake.ran("gui-tin");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1["tag"], json!(["Người Giao"]));
    assert_eq!(sent[0].1["tai_khoan"], "AI");
    let text = sent[0].1["noi_dung"].as_str().unwrap();
    for part in [
        "AB-7",
        "không làm được",
        "Đơn không có bản vẽ.",
        "Người giao đính bản vẽ vào đơn.",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(rig.fake.ran("sua-don").is_empty(), "no column changes");
    assert!(rig.records()[0].columns.is_empty());

    // Nothing more goes into the thread in this turn, in whatever words.
    let again = json!({"vi_sao": "Vẫn thiếu.", "can_gi": "Gửi bản vẽ."});
    assert!(call(&s, TOOL, again.clone()).is_err());
    for name in ["gui_check", "gui_cau_hoi", "nop_bai", "ask_user"] {
        assert!(
            call(&s, name, json!({"noi_dung": "a"})).is_err(),
            "{name} after it"
        );
    }
    call(&s, "doc_don", json!({})).unwrap();
    assert_eq!(rig.fake.ran("gui-tin").len(), 1);

    // Somebody answered: the next turn may say it again.
    call(&rig.turn(), TOOL, again).unwrap();
    assert_eq!(rig.fake.ran("gui-tin").len(), 2);
}

#[test]
fn g32_04_without_a_known_giver_the_person_in_charge_is_tagged() {
    let tagged = |rig: &Rig| {
        call(&rig.turn(), TOOL, cannot()).unwrap();
        rig.fake.ran("gui-tin")[0].1["tag"].clone()
    };
    // Opened by the PO in the app.
    let rig = Rig::new(Fake::new("2"));
    assert_eq!(tagged(&rig), json!(["Người Phụ Trách"]));
    // Who gave it is no longer in the channel.
    let rig = Rig::new(Fake::new("2"));
    rig.hear(vec![msg("m1", "giao", "Người Đã Nghỉ", "/lamdon")], vec![]);
    assert_eq!(tagged(&rig), json!(["Người Phụ Trách"]));

    // Nobody at all: nothing is sent and the PO hears it at the bell.
    let rig = Rig::new(Fake::with("2", ""));
    let why = call(&rig.turn(), TOOL, cannot()).unwrap_err();
    assert!(why.contains("không làm được"), "{why}");
    assert!(rig.fake.ran("gui-tin").is_empty() && rig.records().is_empty());
    assert_eq!(Inbox::new(rig.path()).notices().len(), 1);
}

#[test]
fn g32_05_a_hard_order_waits_for_the_po_and_changes_no_column() {
    let rig = Rig::new(Fake::new("4")).given();
    let said = call(&rig.turn(), TOOL, cannot()).unwrap();
    assert!(said.contains("chờ PO duyệt"), "{said}");
    assert!(rig.fake.ran("gui-tin").is_empty());
    let record = rig.records()[0].clone();
    assert_eq!(record.status, Status::Waiting);
    assert_eq!(record.tags, ["Người Giao"]);
    let outbox = Outbox::open(&outbox_dir(rig.path())).unwrap();
    let got = outbox.approve(&record.id, &rig.teams(), ON + 9).unwrap();
    assert_eq!(got, Outcome::Sent);
    assert_eq!(rig.fake.ran("gui-tin").len(), 1);
    assert!(rig.fake.ran("sua-don").is_empty());
}

#[test]
fn g32_06_both_why_and_what_is_needed_must_be_said() {
    let rig = Rig::new(Fake::new("2")).given();
    let s = rig.turn();
    for bad in [
        json!({}),
        json!({"vi_sao": "Thiếu bản vẽ."}),
        json!({"can_gi": "Gửi bản vẽ."}),
        json!({"vi_sao": " ", "can_gi": "Gửi bản vẽ."}),
    ] {
        assert!(call(&s, TOOL, bad.clone()).is_err(), "{bad}");
    }
    assert!(rig.records().is_empty());
    // A call that was wrong does not use up the one message.
    call(&s, TOOL, cannot()).unwrap();
    assert_eq!(rig.fake.ran("gui-tin").len(), 1);
}

#[test]
fn g32_07_the_heart_is_put_by_the_ai_account_on_that_very_message() {
    let rig = Rig::new(Fake::new("2"));
    rig.teams().heart("m1").unwrap();
    let put = rig.fake.ran("chat-cam-xuc");
    assert_eq!(put.len(), 1);
    assert_eq!(
        put[0].0,
        ["tab", "cua-so-don", "chat-cam-xuc", "Đơn hàng", "AI"]
    );
    assert_eq!(
        put[0].1,
        json!({"nguon": "Đơn hàng", "don": "7", "chuoi": "c2", "tin": "m1", "loai": "heart",
            "bat": true})
    );
    assert_eq!(rig.fake.ran("chat-doc")[0].0[4], "AI");
    // A message that is in no thread of the order.
    assert!(rig.teams().heart("m9").is_err());
    assert_eq!(rig.fake.ran("chat-cam-xuc").len(), 1);
    assert!(rig.fake.ran("gui-tin").is_empty());

    let inbox = Inbox::new(rig.path());
    assert_eq!(inbox.heart_once("m1"), Ok(true));
    assert_eq!(Inbox::new(rig.path()).heart_once("m1"), Ok(false));
}

#[test]
fn g32_08_after_three_rounds_the_session_is_pointed_to_the_tool() {
    let rig = Rig::new(Fake::new("1")).given();
    for n in 0..4 {
        let check = json!({"noi_dung": format!("bản {n}")});
        call(&rig.turn(), "gui_check", check).unwrap();
    }
    let s = rig.turn();
    let why = call(&s, "gui_check", json!({"noi_dung": "bản 5"})).unwrap_err();
    assert!(why.contains(TOOL), "{why}");
    let stuck = json!({"vi_sao": "Đã sửa 3 vòng chưa đạt.", "can_gi": "Người khác xem giúp."});
    call(&s, TOOL, stuck).unwrap();
    assert_eq!(rig.fake.ran("gui-tin").len(), 5);
}

#[test]
fn g32_09_the_giver_is_who_opened_the_work_not_who_wrote_later() {
    let giver = |rig: &Rig| {
        let book = Inbox::new(rig.path()).book();
        book.get(&order().key())
            .map_or_else(String::new, |k| k.giver.clone())
    };
    let kiem = ahw_core::donai::settings::Person {
        id: "kiem".into(),
        name: "Người Kiểm".into(),
    };
    let rig = Rig::new(Fake::new("2")).given();
    assert_eq!(giver(&rig), "Người Giao");
    Settings::allow(rig.path(), kiem.clone()).unwrap();
    ensure_chat(rig.path(), &order()).unwrap();
    rig.hear(vec![msg("m2", "kiem", "Người Kiểm", "Sửa lỗ")], vec![]);
    let jobs: Vec<Job> = (Inbox::new(rig.path()).pending().iter())
        .map(|d| d.job)
        .collect();
    assert_eq!(jobs, [Job::Start, Job::Message]);
    assert_eq!(giver(&rig), "Người Giao");

    // Words the coordinator reads first, and an assignment, tell who gave it too.
    let rig = Rig::new(Fake::new("2"));
    rig.hear(
        vec![msg("m1", "giao", "Người Giao", "làm giúp đơn này")],
        vec![],
    );
    assert_eq!(Inbox::new(rig.path()).pending()[0].job, Job::Coordinator);
    assert_eq!(giver(&rig), "Người Giao");
    let rig = Rig::new(Fake::new("2"));
    let row = json!({"nguon": "Đơn hàng", "don": "7", "ma": "AB-7", "boi_id": "giao",
        "boi": "Người Giao", "luc_ms": ON + 1});
    rig.hear(vec![], vec![row]);
    assert_eq!(giver(&rig), "Người Giao");
}

#[test]
fn g32_16_a_refused_send_stays_as_a_card_and_is_not_tried_again_by_the_ai() {
    let rig = Rig::new(Fake::new("2")).given();
    *rig.fake.refuse.lock().unwrap() = Some("Graph 403: x");
    let s = rig.turn();
    assert!(call(&s, TOOL, cannot()).is_err());
    assert_eq!(rig.records()[0].status, Status::Failed);
    assert!(call(&s, TOOL, cannot()).is_err());
    assert_eq!(rig.fake.ran("gui-tin").len(), 1);
}
