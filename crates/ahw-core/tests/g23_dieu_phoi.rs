//! G23: the coordinator reads the orders on Lists (G23-01 to G23-13). The plugin and Claude
//! Code are fakes; nothing leaves the machine.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::confirm::Confirmer;
use ahw_core::claude::OrderSession;
use ahw_core::claude::guard::Folder;
use ahw_core::donai::board::{self, Board, State};
use ahw_core::donai::coordinator;
use ahw_core::donai::inbox::Inbox;
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::outbox::{Draft, Outbox, SendError, Sender};
use ahw_core::donai::settings::Settings;
use ahw_core::donai::teams::{PluginRun, Ran, RunError};
use ahw_core::donai::tools::outbox_dir;
use ahw_core::donai::{Permit, Rules, SendKind};
use chrono::{Days, FixedOffset, NaiveDate, Utc};
use serde_json::{Value, json};

use crate::agent_rig::{Chat, chat};
use crate::fake_model::FakeModel;
use crate::g19_nhan::{FakeCli, engine, ok_result};
use crate::tool_rig::rig;

static NO: AtomicBool = AtomicBool::new(false);

fn today() -> NaiveDate {
    let vn = FixedOffset::east_opt(7 * 3600).unwrap();
    Utc::now().with_timezone(&vn).date_naive()
}

/// Midnight in Việt Nam of the day `days` from today, as Lists keeps it: 17:00 UTC the day
/// before.
fn due(days: i64) -> String {
    let day = if days < 0 {
        today() - Days::new(days.unsigned_abs())
    } else {
        today() + Days::new(days.unsigned_abs())
    };
    format!("{}T17:00:00+00:00", day - Days::new(1))
}

fn say(day: NaiveDate) -> String {
    day.format("%d/%m/%Y").to_string()
}

fn row(id: &str, code: &str, status: &str, han: Option<String>, who: &str) -> Value {
    json!({"nguon": "Đơn hàng", "id": id, "ma": code, "trang_thai": status, "han": han,
        "nguoi_lam": who, "nguoi_check": "Người Kiểm", "do_kho": "2", "co_tep": false, "url": "",
        "xong": status.contains("Đã hoàn thành"),
        "cot": {"納期 (Ngày Giao)": "30/12/2026", "担当者 (Phụ Trách)": "ウオ"}})
}

/// The rows of each source, the thread of every order, and whether Teams answers.
struct Fake {
    rows: BTreeMap<&'static str, Vec<Value>>,
    thread: Option<Vec<Value>>,
    down: bool,
    calls: Mutex<Vec<(String, Value)>>,
}

impl Fake {
    fn new(rows: Vec<Value>) -> Self {
        Self {
            rows: [("Đơn hàng", rows)].into(),
            thread: Some(Vec::new()),
            down: false,
            calls: Mutex::default(),
        }
    }

    fn actions(&self) -> Vec<String> {
        let calls = self.calls.lock().unwrap();
        calls.iter().map(|(a, _)| a.clone()).collect()
    }
}

impl PluginRun for Fake {
    fn run(&self, args: &[&str], stdin: &Value, _: Duration) -> Result<Ran, RunError> {
        let action = args.last().unwrap().to_string();
        (self.calls.lock().unwrap()).push((action.clone(), stdin.clone()));
        let source = stdin["nguon"].as_str().unwrap_or_default();
        let rows = self.rows.get(source);
        let out = match action.as_str() {
            "tai-khoan" => json!({"ai": {"id": "ai", "ten": "Máy AI"}}),
            _ if self.down => json!({"error": "mất mạng"}),
            _ if rows.is_none() => json!({"error": format!("Không có nguồn `{source}`")}),
            "liet-ke-don" => json!({"result": {"don": rows, "tong": rows.map(Vec::len),
                "con_nua": false, "cac_nguon": self.rows.keys().collect::<Vec<_>>()}}),
            "doc-don" => {
                let found = rows.unwrap().iter().find(|r| r["id"] == stdin["don"]);
                json!({ "result": found })
            }
            "doc-chuoi" => match &self.thread {
                Some(tin) => json!({"result": {"tin": tin}}),
                None => json!({"error": "không đọc được chuỗi"}),
            },
            other => panic!("the coordinator ran `{other}`"),
        };
        Ok(Ran {
            code: Some(i32::from(out["error"].is_string())),
            stdout: out.to_string(),
            stderr: String::new(),
        })
    }
}

fn tools(data: &Path, fake: &Arc<Fake>) -> OrderSession {
    let fake = Arc::clone(fake);
    coordinator::session(
        data,
        Arc::new(move || Some(("teams".to_owned(), Arc::clone(&fake) as Arc<dyn PluginRun>))),
    )
}

fn call(data: &Path, fake: Fake, name: &str, args: Value) -> Result<Value, String> {
    (tools(data, &Arc::new(fake)).call)(name, &args)
}

fn codes(answer: &Value) -> Vec<&str> {
    (answer["don"].as_array().unwrap().iter())
        .map(|d| d["ma"].as_str().unwrap())
        .collect()
}

fn order(id: &str) -> OrderRef {
    OrderRef {
        plugin: "teams".into(),
        source: "Đơn hàng".into(),
        id: id.into(),
    }
}

struct Sends;

impl Sender for Sends {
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

fn at_ms(time: &str) -> u64 {
    chrono::NaiveDateTime::parse_from_str(time, "%Y-%m-%dT%H:%M:%S")
        .unwrap()
        .and_local_timezone(chrono::Local)
        .unwrap()
        .timestamp_millis() as u64
}

/// A session of the order that ended, with one message sent in it.
fn session_of(data: &Path, id: &str, code: &str, kind: SendKind, text: &str, at: u64) {
    std::fs::create_dir_all(outbox_dir(data)).unwrap();
    let board = Board::open(&outbox_dir(data).join("board.json")).unwrap();
    board.set(&order(id).key(), State::Done).unwrap();
    Inbox::new(data)
        .set_code(&order(id), code, Some("2"))
        .unwrap();
    let draft = Draft {
        order: order(id).key(),
        kind,
        text: text.into(),
        tags: vec![],
        files: vec![],
        columns: BTreeMap::new(),
    };
    Outbox::open(&outbox_dir(data))
        .unwrap()
        .submit(&draft, &Sends, true, &Rules::default(), at)
        .unwrap();
}

fn many() -> Vec<Value> {
    vec![
        row("1", "A-1", "Đang check", Some(due(0)), "Người Một"),
        row("2", "A-2", "Đang triển khai", Some(due(0)), "Người Một"),
        row("3", "A-3", "Chưa triển khai", Some(due(0)), "Người Hai"),
        row("4", "A-4", "Chưa triển khai", Some(due(0)), ""),
        row("5", "A-5", "Đã hoàn thành", Some(due(0)), "Người Một"),
        row("6", "A-6", "STOP", Some(due(0)), "Người Một"),
        row("7", "B-1", "Chưa triển khai", Some(due(-1)), ""),
        row("8", "B-2", "stop", Some(due(-9)), ""),
        row("9", "B-3", "Đã hoàn thành", Some(due(-9)), ""),
        row("10", "C-1", "Chưa triển khai", Some(due(1)), ""),
        row("11", "D-1", "Đang check", None, "Người Một"),
        row("12", "OLD", "", None, ""),
        row("13", "B-4", "", Some(due(-3)), "Người Hai"),
    ]
}

#[test]
fn g23_01_the_orders_of_today_are_those_due_today_in_viet_nam_and_not_done() {
    let dir = tempfile::tempdir().unwrap();
    let got = call(
        dir.path(),
        Fake::new(many()),
        "liet_ke_don",
        json!({"han": "hom_nay"}),
    )
    .unwrap();
    // Nobody took it, taken, in work, in check, stopped.
    assert_eq!(codes(&got), ["A-4", "A-3", "A-2", "A-1", "A-6"]);
    assert_eq!((&got["tong"], &got["chua_hien"]), (&json!(5), &json!(0)));
    assert_eq!(got["hom_nay"], say(today()));
    assert_eq!(got["nguon"], "Đơn hàng");
    assert!(got["doc_luc"].as_str().unwrap().contains(':'), "{got}");
    assert_eq!(
        got["theo_nhom"],
        json!({"chưa ai nhận": 1, "đã nhận, chưa làm": 1, "đang làm": 1, "đang check": 1,
            "dừng (STOP)": 1})
    );
    assert_eq!(
        got["don"][1],
        json!({"nhom": "đã nhận, chưa làm", "ma": "A-3", "id": "3", "han": say(today()),
            "ngay_giao": "30/12/2026", "trang_thai": "Chưa triển khai", "nguoi_lam": "Người Hai",
            "nguoi_check": "Người Kiểm", "phu_trach": "ウオ", "do_kho": "2"})
    );
}

#[test]
fn g23_02_filters_and_the_groups_that_stand_apart() {
    let dir = tempfile::tempdir().unwrap();
    let ask = |args: Value| call(dir.path(), Fake::new(many()), "liet_ke_don", args).unwrap();
    let late = ask(json!({"han": "qua_han"}));
    assert_eq!(codes(&late), ["B-1", "B-4"], "no status, but a due date");
    assert_eq!(late["tong"], 2);
    assert_eq!(late["stop_qua_han"], json!(["B-2"]));
    let free = ask(json!({"chua_ai_nhan": true}));
    assert_eq!(codes(&free), ["B-1", "A-4", "C-1"]);
    let mine = ask(json!({"nguoi_lam": "người hai"}));
    assert_eq!(codes(&mine), ["B-4", "A-3"]);
    let check = ask(json!({"trang_thai": "đang check"}));
    assert_eq!(codes(&check), ["A-1", "D-1"]);
    let done = ask(json!({"trang_thai": "Đã hoàn thành", "han": "hom_nay"}));
    assert_eq!(codes(&done), ["A-5"], "done only when asked for");
    let day = (today() + Days::new(1)).to_string();
    assert_eq!(
        codes(&ask(json!({"tu_ngay": day, "den_ngay": day}))),
        ["C-1"]
    );
    let all = ask(json!({}));
    assert_eq!(all["tong"], 10, "neither the done ones nor the empty row");
    assert_eq!(all["theo_nhom"]["chưa có hạn"], 1);
    let cut = ask(json!({"toi_da": 2}));
    assert_eq!(codes(&cut).len(), 2);
    assert_eq!((&cut["tong"], &cut["chua_hien"]), (&json!(10), &json!(8)));
    let old = ask(json!({"han": "qua_han", "trang_thai": "Đã hoàn thành"}));
    assert_eq!(old["tong"], 0, "a finished order is not late");
    // A status nobody has is a wrong name, not zero orders.
    let wrong = json!({"trang_thai": "Hoàn thành"});
    let why = call(dir.path(), Fake::new(many()), "liet_ke_don", wrong).unwrap_err();
    assert!(
        why.contains("Đã hoàn thành") && why.contains("Đang check"),
        "{why}"
    );
    for bad in [
        json!({"han": "mai"}),
        json!({"tu_ngay": "26/12/2026"}),
        json!({"han": "hom_nay", "tu_ngay": day}),
    ] {
        assert!(call(dir.path(), Fake::new(many()), "liet_ke_don", bad).is_err());
    }
}

#[test]
fn g23_03_an_order_given_to_somebody_else_while_this_machine_has_it_is_told_first() {
    let dir = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let read_only = tempfile::tempdir().unwrap();
    let draw = |root: &Path, code: &str| {
        std::fs::create_dir_all(root.join(code)).unwrap();
        std::fs::write(root.join(code).join(format!("{code}-s.dxf")), "0").unwrap();
    };
    for code in ["A-1", "A-2", "A-3", "A-4", "A-5", "C-1"] {
        draw(work.path(), code);
    }
    draw(read_only.path(), "B-4");
    Settings::update(dir.path(), |s| {
        for (path, write) in [(work.path(), true), (read_only.path(), false)] {
            s.folders.push(Folder {
                path: path.to_owned(),
                write,
            });
        }
    })
    .unwrap();
    // A session that asked, and one whose order was handed in.
    session_of(dir.path(), "13", "B-4", SendKind::Question, "Hỏi", 1);
    session_of(dir.path(), "6", "A-6", SendKind::Submit, "Xong", 1);
    let mut rows = many();
    rows.push(row(
        "14",
        "C-1*",
        "Chưa triển khai",
        Some(due(0)),
        "Người Hai",
    ));
    rows.push(row(
        "15",
        "../A-2",
        "Chưa triển khai",
        Some(due(0)),
        "Người Hai",
    ));
    rows.push(row(
        "16",
        "A-1",
        "Đang triển khai",
        Some(due(0)),
        "Người Hai, máy ai",
    ));
    let got = call(
        dir.path(),
        Fake::new(rows),
        "liet_ke_don",
        json!({"han": "hom_nay"}),
    )
    .unwrap();
    // Told whatever the filter: B-4 is not due today.
    let told: Vec<(&str, &str)> = (got["giao_trung"].as_array().unwrap().iter())
        .map(|d| (d["ma"].as_str().unwrap(), d["dau_hieu"].as_str().unwrap()))
        .collect();
    assert_eq!(
        told,
        [
            ("B-4", "có phiên AI chưa nộp"),
            ("A-3", "máy này đã có bản vẽ"),
            ("C-1*", "máy này đã có bản vẽ"),
            ("A-2", "máy này đã có bản vẽ"),
        ],
        "not in check, nobody's, done, outside the folder, or the AI's own"
    );
    assert_eq!(got["giao_trung"][0]["nguoi_lam"], "Người Hai");
    assert_eq!(codes(&got)[..3], ["A-3", "C-1*", "A-2"], "they come first");
    // Nothing was stopped.
    let states = board::states(&outbox_dir(dir.path()).join("board.json")).unwrap();
    assert_eq!(states[&order("13").key()], State::Done);
}

#[test]
fn g23_04_when_lists_cannot_be_read_it_says_so_and_lists_nothing() {
    let dir = tempfile::tempdir().unwrap();
    session_of(dir.path(), "3", "A-3", SendKind::Check, "Nhờ check", 1);
    let mut fake = Fake::new(many());
    fake.down = true;
    let why = call(dir.path(), fake, "liet_ke_don", json!({})).unwrap_err();
    assert!(
        why.contains("Lists") && why.contains("mất mạng") && !why.contains("A-3"),
        "{why}"
    );
    // A plugin from before G23 does not say what is done.
    let mut old = many();
    for r in &mut old {
        r.as_object_mut().unwrap().remove("xong");
    }
    let why = call(dir.path(), Fake::new(old), "liet_ke_don", json!({})).unwrap_err();
    assert!(why.contains("cập nhật plugin Teams"), "{why}");
    let none = coordinator::session(dir.path(), Arc::new(|| None));
    assert!((none.call)("liet_ke_don", &json!({})).is_err());
}

fn wrote(who: &str, at: &str, text: &str) -> Value {
    json!({"nguoi": who, "luc": at, "noi_dung": text})
}

#[test]
fn g23_05_one_order_with_its_messages_and_who_answered() {
    let dir = tempfile::tempdir().unwrap();
    let sent = at_ms("2026-12-23T10:00:00");
    session_of(
        dir.path(),
        "3",
        "A-3",
        SendKind::Question,
        "Hỏi mã tấm",
        sent,
    );
    let question = wrote("Máy AI", "2026-12-23T10:00:05", "@Người Hỏi Hỏi mã tấm");
    let look = |thread: Option<Vec<Value>>, don: &str| {
        let mut fake = Fake::new(many());
        fake.thread = thread;
        call(dir.path(), fake, "xem_don", json!({"don": don})).unwrap()
    };
    let got = look(Some(vec![question.clone()]), "A-3");
    assert_eq!(got["don"]["cot"]["担当者 (Phụ Trách)"], "ウオ");
    assert_eq!(got["don"]["nguon"], "Đơn hàng");
    assert_eq!(got["phien_ai"], "Phiên đang nghỉ");
    assert_eq!(got["da_gui"][0]["viec"], "question");
    assert_eq!(got["da_gui"][0]["dau_tin"], "Hỏi mã tấm");
    assert_eq!(got["da_gui"][0]["luc"], "10:00 23/12/2026");
    assert_eq!(got["da_gui"][0]["tra_loi"], "chưa ai trả lời");
    // By its id; the first who answered and when.
    let answer = wrote("Người Hỏi", "2026-12-23T11:20:00", "Theo phiếu");
    let more = wrote("Người Kiểm", "2026-12-23T12:00:00", "đúng");
    let got = look(Some(vec![question, answer, more]), "3");
    assert_eq!(
        got["da_gui"][0]["tra_loi"],
        json!([{"nguoi": "Người Hỏi", "luc": "11:20 23/12/2026"},
            {"nguoi": "Người Kiểm", "luc": "12:00 23/12/2026"}])
    );
    assert_eq!(got["so_tin"], 3);
    assert_eq!(got["tin"][1]["noi_dung"], "Theo phiếu");
    // Not read is not the same as not answered.
    let got = look(None, "a-3");
    let why = got["da_gui"][0]["tra_loi"].as_str().unwrap();
    assert!(why.starts_with("chưa kiểm được"), "{why}");
    assert!(
        got["tin_loi"].as_str().unwrap().contains("không đọc được"),
        "{got}"
    );
}

#[test]
fn g23_06_long_threads_are_cut_from_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let mut fake = Fake::new(many());
    fake.thread = Some(
        (0..40)
            .map(|i| {
                wrote(
                    "Ai",
                    "2026-12-23T10:00:00",
                    &format!("{i} {}", "ữ".repeat(5000)),
                )
            })
            .collect(),
    );
    let got = call(dir.path(), fake, "xem_don", json!({"don": "A-3"})).unwrap();
    let tin = got["tin"].as_array().unwrap();
    assert_eq!((tin.len(), &got["so_tin"]), (15, &json!(40)));
    assert!(tin[14]["noi_dung"].as_str().unwrap().starts_with("39 "));
    assert!(tin[14]["noi_dung"].as_str().unwrap().chars().count() < 1600);
}

#[test]
fn g23_07_a_code_in_two_places_is_for_the_user_to_choose() {
    let dir = tempfile::tempdir().unwrap();
    let mut two = Fake::new(many());
    two.rows.insert(
        "Báo giá",
        vec![row("70", "A-3", "Chưa triển khai", None, "")],
    );
    let two = Arc::new(two);
    let s = tools(dir.path(), &two);
    let got = (s.call)("xem_don", &json!({"don": "A-3"})).unwrap();
    let which: Vec<(&str, &str)> = (got["nhieu_don"].as_array().unwrap().iter())
        .map(|d| (d["nguon"].as_str().unwrap(), d["id"].as_str().unwrap()))
        .collect();
    assert_eq!(which, [("Đơn hàng", "3"), ("Báo giá", "70")]);
    let one = (s.call)("xem_don", &json!({"don": "A-3", "nguon": "Báo giá"})).unwrap();
    assert_eq!(one["don"]["id"], "70");
    let why = (s.call)("xem_don", &json!({"don": "không có"})).unwrap_err();
    assert!(why.contains("Đơn hàng") && why.contains("Báo giá"), "{why}");
    // The list reads another source only when it is named.
    let quotes = (s.call)("liet_ke_don", &json!({"nguon": "Báo giá"})).unwrap();
    assert_eq!(codes(&quotes), ["A-3"]);
    assert_eq!((s.call)("liet_ke_don", &json!({})).unwrap()["tong"], 10);
}

#[test]
fn g23_08_the_sessions_say_how_their_orders_stand_on_lists() {
    let dir = tempfile::tempdir().unwrap();
    let at = at_ms("2026-12-23T10:00:00");
    session_of(dir.path(), "5", "A-5", SendKind::Question, "Hỏi mã tấm", at);
    let got = call(dir.path(), Fake::new(many()), "tinh_trang", json!({})).unwrap();
    let one = &got["don"][0];
    assert_eq!(one["dang_o"], "Phiên đang nghỉ");
    assert_eq!(
        one["lists"],
        json!({"trang_thai": "Đã hoàn thành", "han": say(today()), "nguoi_lam": "Người Một",
            "xong": true})
    );
    assert_eq!(one["da_gui"][0]["dau_tin"], "Hỏi mã tấm");
    assert_eq!(one["da_gui"][0]["luc"], "10:00 23/12/2026");
    // What AHW knows is still told when Lists is not.
    let mut fake = Fake::new(many());
    fake.down = true;
    let got = call(dir.path(), fake, "tinh_trang", json!({})).unwrap();
    assert_eq!(got["don"][0]["ma"], "A-5");
    assert!(got["don"][0].get("lists").is_none());
    assert!(
        got["lists_loi"].as_str().unwrap().contains("mất mạng"),
        "{got}"
    );
}

#[test]
fn g23_12_each_send_has_its_own_answers_also_in_the_same_words() {
    let dir = tempfile::tempdir().unwrap();
    for (kind, at) in [
        (SendKind::Question, "2026-12-23T10:00:00"),
        (SendKind::Check, "2026-12-23T12:00:00"),
    ] {
        session_of(dir.path(), "3", "A-3", kind, "Xem giúp", at_ms(at));
    }
    let mut fake = Fake::new(many());
    fake.thread = Some(vec![
        wrote("Máy AI", "2026-12-23T10:00:05", "Xem giúp"),
        wrote("Người Kiểm", "2026-12-23T11:00:00", "sửa lỗ"),
        wrote("Máy AI", "2026-12-23T12:00:05", "Xem giúp"),
    ]);
    let got = call(dir.path(), fake, "xem_don", json!({"don": "A-3"})).unwrap();
    let answers = |kind: &str| {
        (got["da_gui"].as_array().unwrap().iter())
            .find(|s| s["viec"] == kind)
            .unwrap()["tra_loi"]
            .clone()
    };
    assert_eq!(
        answers("question"),
        json!([{"nguoi": "Người Kiểm", "luc": "11:00 23/12/2026"}])
    );
    assert_eq!(answers("check"), "chưa ai trả lời");
}

#[test]
fn g23_13_one_order_and_the_sessions_tell_too_that_it_was_given_to_somebody_else() {
    let dir = tempfile::tempdir().unwrap();
    session_of(dir.path(), "13", "B-4", SendKind::Question, "Hỏi", 1);
    session_of(dir.path(), "4", "A-4", SendKind::Question, "Hỏi", 1);
    let one = call(
        dir.path(),
        Fake::new(many()),
        "xem_don",
        json!({"don": "B-4"}),
    )
    .unwrap();
    assert_eq!(one["giao_trung"], "có phiên AI chưa nộp");
    let all = call(dir.path(), Fake::new(many()), "tinh_trang", json!({})).unwrap();
    let sign = |code: &str| {
        (all["don"].as_array().unwrap().iter())
            .find(|d| d["ma"] == code)
            .unwrap()["giao_trung"]
            .clone()
    };
    assert_eq!(sign("B-4"), "có phiên AI chưa nộp");
    assert_eq!(sign("A-4"), Value::Null, "nobody took it on Lists");
}

#[test]
fn g23_09_it_reads_only_what_it_needs_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Arc::new(Fake::new(many()));
    let s = tools(dir.path(), &fake);
    // No session yet: nothing to look up.
    (s.call)("tinh_trang", &json!({})).unwrap();
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    (s.call)("liet_ke_don", &json!({})).unwrap();
    (s.call)("xem_don", &json!({"don": "A-3"})).unwrap();
    let ran = fake.actions();
    assert!(
        ran.iter()
            .all(|a| ["liet-ke-don", "tai-khoan", "doc-don", "doc-chuoi"].contains(&a.as_str())),
        "{ran:?}"
    );
    for name in ["gui_tin", "sua_don", "tai_tep", "doc_don"] {
        assert!((s.call)(name, &json!({"don": "3"})).is_err());
    }
}

/// Runs one turn of the coordinator in which Claude Code makes `requests`; gives its answers.
fn turn(requests: Vec<Value>) -> (tempfile::TempDir, Vec<Value>) {
    let r = rig();
    let data = tempfile::tempdir().unwrap();
    let lines: Arc<Mutex<Vec<Value>>> = Arc::default();
    let cli = FakeCli {
        requests,
        lines: Arc::clone(&lines),
        args: Arc::default(),
        result: ok_result(),
    };
    let model = FakeModel::from_value(json!({"steps": [{"text": "unused"}]}));
    let Chat { agent, .. } = chat(&r, &model, 100_000, AssistantSettings::default());
    let agent = agent
        .with_confirmer(Arc::new(Confirmer::with_timeout(Duration::from_millis(
            300,
        ))))
        .with_claude(engine(cli, vec![data.path().to_owned()]))
        .with_coordinator(tools(data.path(), &Arc::new(Fake::new(many()))));
    agent.run_turn("xem đơn", None, &NO).unwrap();
    let lines = lines.lock().unwrap().clone();
    (data, lines)
}

fn tool(id: &str, name: &str, args: Value) -> Value {
    json!({"type": "control_request", "request_id": id, "request": {
        "subtype": "mcp_message", "server_name": "ahw", "message": {
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": name, "arguments": args}}}})
}

fn said(lines: &[Value], id: &str) -> String {
    (lines.iter())
        .find(|l| l["response"]["request_id"] == id)
        .map(|l| l["response"]["response"].to_string())
        .unwrap_or_default()
}

#[test]
fn g23_10_after_reading_messages_opening_a_session_asks_the_user() {
    let open = |id: &str| {
        tool(
            id,
            "mo_phien",
            json!({"nguon": "Đơn hàng", "don": "3", "tin": "làm"}),
        )
    };
    // Nothing was read: it goes, as before.
    let (data, lines) = turn(vec![tool("a", "liet_ke_don", json!({})), open("b")]);
    assert!(
        said(&lines, "b").contains("Đã đưa vào phiên"),
        "{}",
        said(&lines, "b")
    );
    assert_eq!(Inbox::new(data.path()).pending().len(), 1);
    // The words of an order were read: a card, and nobody answers it.
    let (data, lines) = turn(vec![tool("a", "xem_don", json!({"don": "A-3"})), open("b")]);
    assert!(
        said(&lines, "b").contains("không được phép"),
        "{}",
        said(&lines, "b")
    );
    assert!(Inbox::new(data.path()).pending().is_empty());
}

#[test]
fn g23_11_only_its_own_tools_can_be_loaded() {
    let load = |id: &str, query: &str| {
        json!({"type": "control_request", "request_id": id, "request": {
            "subtype": "hook_callback", "callback_id": "h0", "tool_use_id": id,
            "input": {"tool_name": "ToolSearch", "tool_input": {"query": query}}}})
    };
    let (_data, lines) = turn(vec![
        load(
            "a",
            "select:mcp__ahw__liet_ke_don, mcp__ahw__xem_don,mcp__ahw__mo_phien",
        ),
        load("b", "select:mcp__ahw__liet_ke_don,WebFetch"),
        load("c", "ahw don"),
        load("d", "select:"),
    ]);
    assert!(!said(&lines, "a").contains("deny"), "{}", said(&lines, "a"));
    for id in ["b", "c", "d"] {
        assert!(said(&lines, id).contains("deny"), "{id}");
    }
    assert!(
        said(&lines, "c").contains("select:mcp__ahw__"),
        "says what works"
    );
}
