//! G19 batch 3, part 1: the sender over the Teams plugin, the tools of an order session and
//! where an order keeps its files and chat (G19-85 to G19-99). The plugin and Claude Code
//! are fakes; nothing leaves the machine.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::confirm::Confirmer;
use ahw_core::assistant::session::{SessionEvent as E, Sessions};
use ahw_core::claude::guard::Folder;
use ahw_core::claude::{Cli, Engine, Mode, OrderSession, Pipe};
use ahw_core::donai::board::Board;
use ahw_core::donai::order::{OrderRef, chat_of, ensure_chat};
use ahw_core::donai::outbox::{Draft, Outbox, SendError, Sender, Status};
use ahw_core::donai::settings::Settings;
use ahw_core::donai::teams::{PluginRun, Ran, RunError, Teams};
use ahw_core::donai::tools::{Desk, order_session, outbox_dir};
use ahw_core::donai::{Permit, SendKind};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::atomic::AtomicBool;

use crate::agent_rig;
use crate::fake_model;
use crate::tool_rig;
use agent_rig::{Chat, chat};
use fake_model::FakeModel;
use tool_rig::{ToolRig, rig};

static NO: AtomicBool = AtomicBool::new(false);

struct FakeCli {
    requests: Vec<Value>,
    lines: Arc<Mutex<Vec<Value>>>,
}

struct FakePipe {
    requests: Vec<Value>,
    lines: Arc<Mutex<Vec<Value>>>,
    out: VecDeque<String>,
}

impl Cli for FakeCli {
    fn open(&self, _: &[String], _: &Path) -> Result<Box<dyn Pipe>, String> {
        Ok(Box::new(FakePipe {
            requests: self.requests.clone(),
            lines: Arc::clone(&self.lines),
            out: VecDeque::new(),
        }))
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
            self.out.push_back(
                json!({"type": "result", "is_error": false, "session_id": "s", "result": "ok"})
                    .to_string(),
            );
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

fn request(id: &str, body: Value) -> Value {
    json!({"type": "control_request", "request_id": id, "request": body})
}

/// What the fake plugin answers to one command.
#[derive(Clone)]
enum Reply {
    Ok(Value),
    /// A tool error: `{"error": …}` with exit code 1.
    Error(&'static str),
    Timeout,
    Garbage,
}

/// The members of the channel.
const MEMBERS: [&str; 9] = [
    "Người Kiểm",
    "Người Phụ Trách",
    "グエン・クォック・コイ",
    "ドー・フー・チャック",
    "グエン・ディン・ホン",
    "グエン・ホン・ハイン",
    "Trần Văn An",
    "Lê Thị An",
    "Phạm Bình",
];

#[derive(Default)]
struct Fake {
    /// (command, stdin) of every run.
    calls: Mutex<Vec<(String, Value)>>,
    /// Replies that replace the usual one, by command.
    set: Mutex<BTreeMap<&'static str, Reply>>,
    level: Mutex<String>,
}

impl Fake {
    fn new(level: &str) -> Arc<Self> {
        let f = Self::default();
        *f.level.lock().unwrap() = level.into();
        Arc::new(f)
    }

    fn set(&self, command: &'static str, reply: Reply) {
        self.set.lock().unwrap().insert(command, reply);
    }

    fn ran(&self, command: &str) -> Vec<Value> {
        (self.calls.lock().unwrap().iter())
            .filter(|(c, _)| c == command)
            .map(|(_, v)| v.clone())
            .collect()
    }
}

impl PluginRun for Fake {
    fn run(&self, args: &[&str], stdin: &Value, _: Duration) -> Result<Ran, RunError> {
        let command = args.last().copied().unwrap_or_default().to_owned();
        let command = if command == "chat-thanh-vien" {
            command
        } else if args.first() == Some(&"tab") {
            "account".to_owned()
        } else {
            command
        };
        self.calls
            .lock()
            .unwrap()
            .push((command.clone(), stdin.clone()));
        let set = self.set.lock().unwrap().get(command.as_str()).cloned();
        let usual = match command.as_str() {
            "account" => json!({"tai_khoan": "AI", "mot_lan": true}),
            "doc-don" => json!({"result": {"id": "7", "ma": "AB-7",
                "do_kho": *self.level.lock().unwrap(), "nguoi_check": "Người Kiểm"}}),
            "doc-chuoi" => json!({"result": {"tin": []}}),
            "chat-thanh-vien" => {
                // The plugin leaves the accents out when it looks for a name.
                let bare = |s: &str| s.to_lowercase().replace(['ì', 'í'], "i");
                let part = bare(stdin["loc"].as_str().unwrap_or_default());
                let found: Vec<Value> = (MEMBERS.iter())
                    .filter(|m| bare(m).contains(&part))
                    .map(|m| json!({"ten": m}))
                    .collect();
                json!({"thanh_vien": found})
            }
            "gui-tin" => json!({"result": {"chuoi": "c1", "tao_chuoi_moi": false}}),
            _ => json!({"result": {}}),
        };
        let (code, stdout) = match set.unwrap_or(Reply::Ok(usual)) {
            Reply::Ok(v) => (0, v.to_string()),
            Reply::Error(e) => (1, json!({"error": e}).to_string()),
            Reply::Timeout => return Err(RunError::Timeout),
            Reply::Garbage => (0, "not json".into()),
        };
        Ok(Ran {
            code: Some(code),
            stdout,
            // A tab command says there why it failed.
            stderr: if code == 0 {
                ""
            } else {
                "AI OFT cần đăng nhập"
            }
            .into(),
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

fn teams(fake: &Arc<Fake>) -> Teams {
    Teams::new(Arc::clone(fake) as Arc<dyn PluginRun>, order())
}

fn draft(kind: SendKind, text: &str, files: Vec<PathBuf>) -> Draft {
    Draft {
        order: order().key(),
        kind,
        text: text.into(),
        tags: vec!["Người Kiểm".into()],
        files,
        columns: BTreeMap::from([("trang_thai".to_owned(), "Đang check".to_owned())]),
    }
}

/// Sends `d` as the outbox would: only the outbox can make a permit, so the draft goes
/// through one with the PO's press.
fn press(fake: &Arc<Fake>, d: &Draft) -> (tempfile::TempDir, ahw_core::donai::outbox::Outcome) {
    let dir = tempfile::tempdir().unwrap();
    let out = Outbox::open(dir.path()).unwrap();
    let t = teams(fake);
    let rules = Default::default();
    let got = out.submit(d, &t, false, &rules, now_ms()).unwrap();
    let ahw_core::donai::outbox::Outcome::Waiting(id) = got else {
        panic!("{got:?}");
    };
    let outcome = out.approve(&id, &t, now_ms()).unwrap();
    (dir, outcome)
}

fn now_ms() -> u64 {
    u64::try_from(chrono::Utc::now().timestamp_millis()).unwrap()
}

/// A PNG of `w` × `h` white pixels, stored without compression.
#[cfg(windows)]
fn white_png(w: u32, h: u32) -> Vec<u8> {
    let crc = |bytes: &[u8]| {
        !bytes.iter().fold(!0u32, |mut c, b| {
            c ^= u32::from(*b);
            for _ in 0..8 {
                c = (c >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(c & 1));
            }
            c
        })
    };
    let chunk = |kind: &[u8], data: &[u8]| {
        let body = [kind, data].concat();
        let mut out = (data.len() as u32).to_be_bytes().to_vec();
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
        out
    };
    let mut rows = vec![0xffu8; (h * (w * 3 + 1)) as usize];
    for y in 0..h {
        rows[(y * (w * 3 + 1)) as usize] = 0;
    }
    let (a, b) = rows.iter().fold((1u32, 0u32), |(a, b), v| {
        let a = (a + u32::from(*v)) % 65521;
        (a, (b + a) % 65521)
    });
    let len = rows.len() as u16;
    let mut z = vec![0x78, 0x01, 0x01];
    z.extend(len.to_le_bytes());
    z.extend((!len).to_le_bytes());
    z.extend(&rows);
    z.extend(((b << 16) | a).to_be_bytes());
    let mut head = [w.to_be_bytes(), h.to_be_bytes()].concat();
    head.extend([8, 2, 0, 0, 0]);
    let mut png = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    png.extend(chunk(b"IHDR", &head));
    png.extend(chunk(b"IDAT", &z));
    png.extend(chunk(b"IEND", &[]));
    png
}

// The permit of the sender is only made by the outbox, so this never runs; it pins the trait.
#[allow(dead_code)]
fn is_a_sender(t: &Teams, p: &Permit, d: &Draft) -> Result<(), SendError> {
    Sender::send(t, p, d)
}

#[test]
fn g19_85_an_order_has_its_own_folder_and_a_chat_outside_the_assistant_history() {
    let data = Path::new("C:/data");
    let o = order();
    assert_eq!(OrderRef::from_key(&o.key()), Some(o.clone()));
    assert_eq!(o.folder(data), data.join("don/teams/Đơn hàng/7"));
    assert_eq!(o.chat_root(data), data.join("donai/chats/teams/Đơn hàng/7"));
    let odd = OrderRef {
        plugin: "..".into(),
        source: "a/b\\c:d".into(),
        id: "con.".into(),
    };
    let folder = odd.folder(data);
    let rest = folder.strip_prefix(data.join("don")).unwrap();
    assert_eq!(rest.components().count(), 3, "{rest:?}");
    for c in rest.components() {
        let c = c.as_os_str().to_string_lossy();
        assert!(
            !c.contains([':', '\\', '/']) && c != ".." && !c.ends_with('.'),
            "{c}"
        );
    }
    let other = OrderRef {
        source: "a_b_c_d".into(),
        ..odd.clone()
    };
    assert_ne!(folder, other.folder(data), "two sources, one folder");

    let dir = tempfile::tempdir().unwrap();
    assert_eq!(chat_of(dir.path(), &o), None);
    let id = ensure_chat(dir.path(), &o).unwrap();
    assert_eq!(ensure_chat(dir.path(), &o).unwrap(), id);
    assert_eq!(chat_of(dir.path(), &o), Some(id));
    assert!(Sessions::new(dir.path()).list().unwrap().is_empty());
}

#[test]
fn g19_86_the_switch_is_off_until_saved_on_and_off_when_the_file_is_damaged() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Settings::load(dir.path());
    assert!(!s.auto);
    s.auto = true;
    s.save(dir.path()).unwrap();
    assert!(Settings::load(dir.path()).auto);
    std::fs::write(dir.path().join("donai/settings.json"), "{ half").unwrap();
    assert!(!Settings::load(dir.path()).auto);
}

#[test]
fn g19_87_the_difficulty_is_read_from_the_order_and_a_failed_read_is_an_error() {
    let fake = Fake::new("2");
    let t = teams(&fake);
    assert_eq!(t.difficulty(&order().key()).as_deref(), Ok("2"));
    let asked = &fake.ran("doc-don")[0];
    assert_eq!(
        (asked["don"].as_str(), asked["nguon"].as_str()),
        (Some("7"), Some("Đơn hàng"))
    );
    assert!(t.difficulty("another order").is_err());
    for bad in [Reply::Error("Graph 500: x"), Reply::Timeout, Reply::Garbage] {
        fake.set("doc-don", bad);
        assert!(t.difficulty(&order().key()).is_err());
    }
}

#[test]
fn g19_88_the_app_names_the_ai_account_and_refuses_without_one() {
    let fake = Fake::new("5");
    let (_d, got) = press(&fake, &draft(SendKind::Check, "Nhờ check", vec![]));
    assert_eq!(got, ahw_core::donai::outbox::Outcome::Sent);
    let sent = &fake.ran("gui-tin")[0];
    assert_eq!(sent["tai_khoan"], "AI");
    assert_eq!(sent["mot_lan"], true);
    assert_eq!(sent["don"], "7");
    assert_eq!(sent["noi_dung"], "Nhờ check");
    assert_eq!(sent["tag"], json!(["Người Kiểm"]));

    for account in [
        Reply::Ok(json!({"tai_khoan": null, "mot_lan": true})),
        // An older plugin may post twice.
        Reply::Ok(json!({"tai_khoan": "AI"})),
        Reply::Error("usage"),
    ] {
        let fake = Fake::new("5");
        fake.set("account", account);
        let (_d, got) = press(&fake, &draft(SendKind::Check, "Nhờ check", vec![]));
        assert!(
            matches!(got, ahw_core::donai::outbox::Outcome::Failed(_)),
            "{got:?}"
        );
        assert!(fake.ran("gui-tin").is_empty());
        assert!(fake.ran("sua-don").is_empty());
    }
}

#[test]
fn g19_89_only_a_clear_refusal_is_a_refusal() {
    use ahw_core::donai::outbox::Outcome;
    let refused = [
        "Graph 400: bad",
        "Graph 403: no",
        "Tài khoản `AI` cần đăng nhập lại",
        "Không có `X` trong kênh. Thành viên: A",
        "Thiếu tham số `noi_dung`",
    ];
    for e in refused {
        let fake = Fake::new("5");
        fake.set("gui-tin", Reply::Error(e));
        let (_d, got) = press(&fake, &draft(SendKind::Check, "a", vec![]));
        assert!(matches!(got, Outcome::Failed(_)), "{e}: {got:?}");
    }
    let unsure = [
        Reply::Error("Graph 500: x"),
        Reply::Error("Graph 502: x"),
        Reply::Error("Graph 408: x"),
        Reply::Error("Lỗi kết nối Graph: reset"),
        Reply::Error("Microsoft đang giới hạn tần suất, thử lại sau 30 giây"),
        Reply::Error("Teams không trả id tin vừa tạo."),
        Reply::Timeout,
        Reply::Garbage,
        Reply::Ok(json!({})),
    ];
    for reply in unsure {
        let fake = Fake::new("5");
        fake.set("gui-tin", reply);
        let (_d, got) = press(&fake, &draft(SendKind::Check, "a", vec![]));
        assert!(matches!(got, Outcome::Unknown(_)), "{got:?}");
        assert_eq!(fake.ran("gui-tin").len(), 1, "sent again on its own");
        assert!(fake.ran("sua-don").is_empty(), "columns of an unsure send");
    }
}

#[test]
fn g19_90_columns_and_attachments_follow_the_message_and_never_send_it_again() {
    use ahw_core::donai::outbox::Outcome;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.zip");
    std::fs::write(&file, "zip").unwrap();
    let fake = Fake::new("5");
    fake.set("sua-don", Reply::Error("Graph 403: no"));
    fake.set("dinh-tep", Reply::Error("Graph 500: x"));
    let t = teams(&fake);
    let out = Outbox::open(&dir.path().join("out")).unwrap();
    let d = draft(SendKind::Submit, "Đã xong", vec![file]);
    let Ok(Outcome::Waiting(id)) = out.submit(&d, &t, false, &Default::default(), 1) else {
        panic!("card");
    };
    assert_eq!(out.approve(&id, &t, 2), Ok(Outcome::Sent));
    let commands: Vec<String> = (fake.calls.lock().unwrap().iter())
        .map(|c| c.0.clone())
        .filter(|c| matches!(c.as_str(), "gui-tin" | "sua-don" | "dinh-tep"))
        .collect();
    assert_eq!(commands, ["gui-tin", "dinh-tep", "sua-don"]);
    assert_eq!(
        fake.ran("sua-don")[0]["sua"],
        json!({"trang_thai": "Đang check"})
    );
    assert_eq!(fake.ran("sua-don")[0]["tai_khoan"], "AI");
    assert!(
        fake.ran("gui-tin")[0]["tep"][0]
            .as_str()
            .unwrap()
            .ends_with("a.zip")
    );
    assert_eq!(t.take_warnings().len(), 2);
    assert!(t.take_warnings().is_empty());

    // A check attaches nothing to the order.
    let fake = Fake::new("5");
    let (_d, _) = press(&fake, &draft(SendKind::Check, "b", vec![]));
    assert!(fake.ran("dinh-tep").is_empty());
}

#[test]
fn g19_91_was_sent_reads_the_whole_thread_or_says_it_could_not() {
    let fake = Fake::new("1");
    let t = teams(&fake);
    let d = draft(SendKind::Check, "Nhờ check đơn\ntấm 2", vec![]);
    let at = |mins: i64| {
        (chrono::Local::now() + chrono::Duration::minutes(mins))
            .format("%Y-%m-%dT%H:%M:%S")
            .to_string()
    };
    let tin = |luc: String, text: &str| {
        Reply::Ok(json!({"result": {"tin": [{"luc": luc, "noi_dung": text}]}}))
    };
    assert_eq!(t.was_sent(&d, now_ms()), Ok(false));
    fake.set("doc-chuoi", tin(at(0), "Người Kiểm Nhờ check đơn tấm 2"));
    assert_eq!(t.was_sent(&d, now_ms()), Ok(true));
    // The server's clock a few minutes behind.
    fake.set("doc-chuoi", tin(at(-5), "Nhờ check đơn tấm 2"));
    assert_eq!(t.was_sent(&d, now_ms()), Ok(true));
    fake.set("doc-chuoi", tin(at(-60), "Nhờ check đơn tấm 2"));
    assert_eq!(t.was_sent(&d, now_ms()), Ok(false));
    fake.set("doc-chuoi", tin(at(0), "Tin khác"));
    assert_eq!(t.was_sent(&d, now_ms()), Ok(false));

    let full: Vec<Value> = (0..1000).map(|_| json!({"noi_dung": "x"})).collect();
    for unread in [
        Reply::Error("Graph 500: x"),
        Reply::Timeout,
        Reply::Garbage,
        Reply::Ok(json!({"result": {"tin": [], "canh_bao": "Graph 404"}})),
        Reply::Ok(json!({"result": {}})),
        Reply::Ok(json!({"result": {"tin": full}})),
    ] {
        fake.set("doc-chuoi", unread);
        assert!(t.was_sent(&d, now_ms()).is_err());
    }
}

struct Rig {
    dir: tempfile::TempDir,
    fake: Arc<Fake>,
    board: Arc<Board>,
}

impl Rig {
    fn new(level: &str, auto: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings {
            auto,
            ..Settings::default()
        };
        s.save(dir.path()).unwrap();
        std::fs::create_dir_all(order().folder(dir.path())).unwrap();
        std::fs::create_dir_all(outbox_dir(dir.path())).unwrap();
        let board = Arc::new(Board::open(&outbox_dir(dir.path()).join("board.json")).unwrap());
        Self {
            dir,
            fake: Fake::new(level),
            board,
        }
    }

    /// The person of the settings, for an order that names nobody in charge.
    fn owner(self) -> Self {
        let mut s = Settings::load(self.dir.path());
        s.owner = "Người Phụ Trách".into();
        s.save(self.dir.path()).unwrap();
        self
    }

    /// The tools of one turn.
    fn turn(&self) -> OrderSession {
        order_session(Arc::new(Desk::new(
            order(),
            self.dir.path(),
            Arc::new(teams(&self.fake)),
            Arc::clone(&self.board),
        )))
    }

    fn records(&self) -> Vec<ahw_core::donai::outbox::Record> {
        Outbox::open(&outbox_dir(self.dir.path()))
            .unwrap()
            .records()
    }
}

fn call(s: &OrderSession, name: &str, args: Value) -> Result<String, String> {
    (s.call)(name, &args).map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
}

#[test]
fn g19_92_the_app_sets_the_order_and_the_columns_and_the_switch_holds_every_send() {
    let rig = Rig::new("1", false).owner();
    let s = rig.turn();
    let names: Vec<&str> = s.tools.iter().map(|t| t.spec.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "doc_don",
            "doc_chuoi",
            "gui_check",
            "gui_cau_hoi",
            "nop_bai",
            "bao_khong_lam_duoc"
        ]
    );
    let got = call(
        &s,
        "gui_check",
        json!({"noi_dung": "Nhờ check", "order": "x", "don": "99", "tai_khoan": "Main",
               "tag": ["Ai đó"], "columns": {"trang_thai": "Đã hoàn thành"}}),
    )
    .unwrap();
    assert!(got.contains("chờ PO duyệt"), "{got}");
    assert!(rig.fake.ran("gui-tin").is_empty());
    let r = &rig.records()[0];
    assert_eq!(r.order, order().key());
    assert_eq!(r.tags, ["Người Kiểm"]);
    assert_eq!(
        r.columns,
        BTreeMap::from([("trang_thai".to_owned(), "Đang check".to_owned())])
    );
    call(&s, "nop_bai", json!({"noi_dung": "Đã xong"})).unwrap();
    assert_eq!(rig.records()[1].columns["trang_thai"], "Đã hoàn thành");
    assert!(rig.fake.ran("gui-tin").is_empty());
    for env in ["AHW_TEAMS_DATA", "AHW_TEAMS_TOKEN_STORE"] {
        let (_, v) = s.env.iter().find(|(k, _)| k == env).expect(env);
        assert!(Path::new(v).starts_with(rig.dir.path()));
        assert!(std::fs::read_dir(v).map_or(true, |mut d| d.next().is_none()));
    }
}

#[test]
fn g19_93_only_files_of_the_order_folder_are_sent() {
    let rig = Rig::new("1", true);
    let folder = order().folder(rig.dir.path());
    std::fs::write(folder.join("ban-ve.dxf"), "d").unwrap();
    std::fs::write(rig.dir.path().join("secret.txt"), "s").unwrap();
    let s = rig.turn();
    let outside = rig.dir.path().join("secret.txt");
    for bad in [
        outside.to_string_lossy().into_owned(),
        "../../../../secret.txt".to_owned(),
        "khong-co.dxf".to_owned(),
    ] {
        let got = call(&s, "gui_check", json!({"noi_dung": "a", "tep": [bad]}));
        assert!(got.is_err(), "{got:?}");
    }
    assert!(rig.records().is_empty());
    call(
        &s,
        "gui_check",
        json!({"noi_dung": "a", "tep": ["ban-ve.dxf"]}),
    )
    .unwrap();
    assert_eq!(rig.fake.ran("gui-tin").len(), 1);
}

#[test]
fn g19_94_a_second_send_of_the_same_kind_in_one_turn_waits() {
    let rig = Rig::new("2", true).owner();
    let s = rig.turn();
    let got = call(&s, "gui_check", json!({"noi_dung": "Nhờ check"})).unwrap();
    assert!(got.contains("Đã gửi"), "{got}");
    let got = call(&s, "gui_check", json!({"noi_dung": "Nhờ check nhé"})).unwrap();
    assert!(got.contains("chờ PO duyệt"), "{got}");
    assert_eq!(rig.fake.ran("gui-tin").len(), 1);
    // Level 2: handing in always waits.
    let got = call(&s, "nop_bai", json!({"noi_dung": "Đã xong"})).unwrap();
    assert!(got.contains("chờ PO duyệt"), "{got}");
}

#[test]
fn g19_95_a_new_waiting_card_replaces_the_old_one_of_its_kind() {
    let rig = Rig::new("5", true).owner();
    let s = rig.turn();
    call(&s, "gui_check", json!({"noi_dung": "bản 1"})).unwrap();
    call(&s, "nop_bai", json!({"noi_dung": "xong"})).unwrap();
    call(&s, "gui_check", json!({"noi_dung": "bản 2"})).unwrap();
    let waiting: Vec<String> = (rig.records().into_iter())
        .filter(|r| r.status == Status::Waiting)
        .map(|r| r.draft.text)
        .collect();
    assert_eq!(waiting, ["xong", "bản 2"]);
}

#[test]
fn g19_95_a_send_that_goes_out_drops_the_older_waiting_card() {
    let rig = Rig::new("2", true);
    let s = rig.turn();
    call(&s, "gui_check", json!({"noi_dung": "bản 1"})).unwrap();
    call(&s, "gui_check", json!({"noi_dung": "bản 2"})).unwrap();
    call(&rig.turn(), "gui_check", json!({"noi_dung": "bản 3"})).unwrap();
    assert!(rig.records().iter().all(|r| r.status != Status::Waiting));
    assert_eq!(rig.fake.ran("gui-tin").len(), 2);
}

#[test]
fn g19_96_after_three_rounds_of_fixing_nothing_more_is_sent() {
    let rig = Rig::new("1", true);
    for n in 0..4 {
        let got = call(
            &rig.turn(),
            "gui_check",
            json!({"noi_dung": format!("bản {n}")}),
        );
        assert!(got.is_ok(), "round {n}: {got:?}");
    }
    let got = call(&rig.turn(), "gui_check", json!({"noi_dung": "bản 5"}));
    assert!(got.is_err(), "{got:?}");
    assert_eq!(rig.fake.ran("gui-tin").len(), 4);
    rig.board.reset_rounds(&order().key()).unwrap();
    call(&rig.turn(), "gui_check", json!({"noi_dung": "bản 5"})).unwrap();
}

#[test]
fn g19_97_who_is_asked_follows_the_difficulty() {
    let files = tempfile::tempdir().unwrap();
    let ask = json!({"files_dir": files.path(), "questions": [{
        "title": "Tấm 3", "question": "Cắt hay uốn?",
        "options": [{"label": "Cắt"}, {"label": "Uốn", "description": "Theo nét mờ"}]}]});
    let easy = Rig::new("1", true);
    let got = call(&easy.turn(), "ask_user", ask.clone()).unwrap();
    assert!(got.contains("tự quyết"), "{got}");
    let mid = Rig::new("3", true);
    assert_eq!((mid.turn().call)("ask_user", &ask), Ok(Value::Null));
    assert!(mid.records().is_empty());

    // Difficulty 4 and "ask the owner" set: the question waits for the PO with the switch off.
    let hard = Rig::new("4", false);
    let mut s = Settings::load(hard.dir.path());
    s.rules.levels[3].question = ahw_core::donai::Ask::Owner;
    s.owner = "Người Phụ Trách".into();
    s.save(hard.dir.path()).unwrap();
    let got = call(&hard.turn(), "ask_user", ask.clone()).unwrap();
    assert!(got.contains("chờ PO duyệt"), "{got}");
    let r = &hard.records()[0];
    assert_eq!(r.kind, SendKind::Question);
    assert_eq!(r.tags, ["Người Phụ Trách"]);
    assert_eq!(r.columns["trang_thai"], "Câu hỏi - xác nhận");
    for part in ["AB-7", "Cắt hay uốn?", "Cắt", "Uốn", "Theo nét mờ"] {
        assert!(r.text.contains(part), "{}", r.text);
    }
    assert!(hard.fake.ran("gui-tin").is_empty());
}

#[cfg(windows)]
#[test]
fn g19_98_the_circles_are_drawn_into_the_picture_that_is_sent() {
    let white = white_png(40, 40);
    let marked = ahw_core::assistant::picture::burn(&white, &[[0.25, 0.25, 0.5, 0.5]]).unwrap();
    assert!(marked.starts_with(&[0x89, b'P', b'N', b'G']));
    assert_ne!(
        marked,
        ahw_core::assistant::picture::burn(&white, &[]).unwrap()
    );

    let rig = Rig::new("2", true);
    let files = tempfile::tempdir().unwrap();
    std::fs::write(files.path().join("h.png"), &white).unwrap();
    let mut s = Settings::load(rig.dir.path());
    s.rules.levels[1].question = ahw_core::donai::Ask::Owner;
    s.owner = "Người Phụ Trách".into();
    s.save(rig.dir.path()).unwrap();
    let ask = json!({"files_dir": files.path(), "questions": [{
        "title": "Lỗ", "question": "Lỗ nào?",
        "image": {"file": "h.png", "alt": "tấm", "mark": [[0.25, 0.25, 0.5, 0.5]]},
        "options": [{"label": "A"}, {"label": "B"}]}]});
    call(&rig.turn(), "ask_user", ask).unwrap();
    let sent = rig.fake.ran("gui-tin");
    let path = sent[0]["tep"][0].as_str().unwrap();
    assert_eq!(std::fs::read(path).unwrap(), marked);
}

/// The row of the order with this person in charge and these statuses.
fn row(charge: &str, status: &str) -> Reply {
    Reply::Ok(json!({"result": {"id": "7", "ma": "AB-7", "do_kho": "2",
        "nguoi_check": "Người Kiểm", "trang_thai": status,
        "cot": {"Tiêu đề": "AB-7", "担当者 (Phụ Trách)": charge}}}))
}

fn approve(rig: &Rig) -> Teams {
    let t = teams(&rig.fake);
    let out = Outbox::open(&outbox_dir(rig.dir.path())).unwrap();
    let id = rig.records()[0].id.clone();
    let got = out.approve(&id, &t, now_ms()).unwrap();
    assert_eq!(got, ahw_core::donai::outbox::Outcome::Sent);
    t
}

#[test]
fn g19_228_a_question_goes_to_the_person_in_charge_and_adds_a_status() {
    let rig = Rig::new("2", false);
    rig.fake
        .set("doc-don", row("チャック", "Chưa triển khai, Liên lạc"));
    let folder = order().folder(rig.dir.path());
    std::fs::write(folder.join("hoi.png"), "p").unwrap();
    let got = call(
        &rig.turn(),
        "gui_cau_hoi",
        json!({"noi_dung": "Lỗ nào?", "tep": ["hoi.png"], "tag": ["Người Kiểm"]}),
    )
    .unwrap();
    assert!(got.contains("chờ PO duyệt"), "{got}");
    assert!(rig.fake.ran("gui-tin").is_empty());
    let r = &rig.records()[0];
    assert_eq!(r.kind, SendKind::Question);
    assert_eq!(r.tags, ["ドー・フー・チャック"]);
    assert_eq!(r.files.len(), 1);
    assert_eq!(r.columns["trang_thai"], "Câu hỏi - xác nhận");

    approve(&rig);
    assert_eq!(
        rig.fake.ran("gui-tin")[0]["tag"],
        json!(["ドー・フー・チャック"])
    );
    assert_eq!(
        rig.fake.ran("sua-don")[0]["sua"],
        json!({"trang_thai": ["Chưa triển khai", "Liên lạc", "Câu hỏi - xác nhận"]})
    );
}

/// The pictures of a question lie where the skills work: `<granted folder>/<order code>`.
#[test]
fn g19_235_files_of_the_order_in_a_granted_folder_can_be_sent_and_no_others() {
    let rig = Rig::new("2", false);
    rig.fake.set("doc-don", row("チャック", "Chưa triển khai"));
    let work = rig.dir.path().join("DTK");
    for order in ["AB-7", "AB-8", "7"] {
        std::fs::create_dir_all(work.join(order).join("ai")).unwrap();
        std::fs::write(work.join(order).join("ai").join("hoi.png"), order).unwrap();
    }
    let full = |order: &str| {
        let f = work.join(order).join("ai").join("hoi.png");
        f.to_string_lossy().into_owned()
    };
    let ask = |file: String| {
        let args = json!({"noi_dung": "Lỗ nào?", "tep": [file]});
        call(&rig.turn(), "gui_cau_hoi", args)
    };
    assert!(ask(full("AB-7")).is_err(), "the folder is not granted yet");
    let mut s = Settings::load(rig.dir.path());
    s.folders = vec![Folder {
        path: work.clone(),
        write: false,
    }];
    s.save(rig.dir.path()).unwrap();

    let up = work.join("AB-7").join("..").join("AB-8").join("ai/hoi.png");
    for bad in [full("AB-8"), up.to_string_lossy().into_owned()] {
        assert!(ask(bad.clone()).is_err(), "{bad}");
    }
    assert!(rig.records().is_empty());
    let got = ask(full("AB-7")).unwrap();
    assert!(got.contains("chờ PO duyệt"), "{got}");
    // The gate keeps a copy: told apart by what is in it.
    let kept = std::fs::read_to_string(&rig.records()[0].files[0]).unwrap();
    assert_eq!(kept, "AB-7");

    // A link named like the order leads to the files of another place.
    #[cfg(windows)]
    {
        std::fs::remove_dir_all(work.join("AB-7")).unwrap();
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([work.join("AB-7"), work.join("AB-8")])
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
        assert!(std::fs::read(full("AB-7")).is_ok(), "the link works");
        assert!(ask(full("AB-7")).is_err());
    }

    // A row without a usable code opens no folder: its id may be the code of another order.
    for code in ["", ".", "..", "AB-8/..", "AB-7/ai"] {
        rig.fake.set(
            "doc-don",
            Reply::Ok(json!({"result": {"id": "7", "ma": code, "do_kho": "2",
                "trang_thai": "", "cot": {"担当者 (Phụ Trách)": "チャック"}}})),
        );
        for file in [full("7"), full("AB-8"), full("AB-7")] {
            assert!(ask(file.clone()).is_err(), "{code}: {file}");
        }
    }
}

#[test]
fn g19_229_a_name_that_is_not_one_member_sends_nothing_and_the_po_is_told() {
    let ask = |charge: &str, owner: &str, names: &str| {
        let rig = Rig::new("2", true);
        rig.fake.set("doc-don", row(charge, ""));
        let mut s = Settings::load(rig.dir.path());
        s.owner = owner.into();
        s.owner_names = names.into();
        s.save(rig.dir.path()).unwrap();
        let chat = ensure_chat(rig.dir.path(), &order()).unwrap();
        let got = call(&rig.turn(), "gui_cau_hoi", json!({"noi_dung": "Lỗ nào?"}));
        let log = Sessions::new(&order().chat_root(rig.dir.path()))
            .open(&chat)
            .unwrap();
        let notes: Vec<String> = (log.events().unwrap().into_iter())
            .filter_map(|l| match l.event {
                E::SystemNote { text } => Some(text),
                _ => None,
            })
            .collect();
        let tags = rig.records().first().map(|r| r.tags.clone());
        assert_eq!(rig.fake.ran("gui-tin").len(), usize::from(tags.is_some()));
        assert_eq!(got.is_ok(), tags.is_some(), "{got:?}");
        tags.ok_or_else(|| {
            assert!(!notes.is_empty(), "{charge}: the PO is not told");
            let bell = ahw_core::donai::inbox::Inbox::new(rig.dir.path()).notices();
            assert_eq!(bell.len(), 1, "{charge}: nothing at the bell");
            assert!(bell[0].who.contains("AB-7"), "{}", bell[0].who);
            got.unwrap_err()
        })
    };
    let ok = [
        // Two people in one value.
        (
            "コイ+チャック",
            "",
            "",
            vec!["グエン・クォック・コイ", "ドー・フー・チャック"],
        ),
        // The last part of a name before a part inside it.
        ("ホン", "", "", vec!["グエン・ディン・ホン"]),
        ("Bình", "Người Phụ Trách", "", vec!["Phạm Bình"]),
        // The names of the settings come first.
        (
            "アン",
            "",
            "ビン = Phạm Bình; アン = Lê Thị An",
            vec!["Lê Thị An"],
        ),
        ("チャック", "", "チャック=Phạm Bình", vec!["Phạm Bình"]),
        ("", "Người Phụ Trách", "", vec!["Người Phụ Trách"]),
    ];
    for (charge, owner, names, want) in ok {
        let want: Vec<String> = want.into_iter().map(str::to_owned).collect();
        assert_eq!(ask(charge, owner, names), Ok(want), "{charge}");
    }
    // Nobody, two people, one of two unknown, another accent, only a part of a name; the
    // checker is never asked instead.
    for charge in ["アン", "An", "コイ+アン", "Bính", "ハイ"] {
        let why = ask(charge, "Người Phụ Trách", "").unwrap_err();
        assert!(why.contains(charge.rsplit('+').next().unwrap()), "{why}");
    }
    assert!(ask("", "", "").is_err());

    let rig = Rig::new("2", true);
    rig.fake.set("doc-don", row("チャック", ""));
    rig.fake.set("chat-thanh-vien", Reply::Error("x"));
    let why = call(&rig.turn(), "gui_cau_hoi", json!({"noi_dung": "a"})).unwrap_err();
    assert!(rig.records().is_empty());
    // A plugin that does not answer is not a wrong name.
    assert!(
        why.contains("AI OFT cần đăng nhập") && !why.contains("Cài đặt"),
        "{why}"
    );
}

#[test]
fn g19_236_a_finished_order_goes_to_the_person_in_charge_and_never_to_the_checker() {
    let hand_in = |charge: &str, owner: bool| {
        let mut rig = Rig::new("2", true);
        if owner {
            rig = rig.owner();
        }
        rig.fake.set("doc-don", row(charge, "Đang check"));
        let got = call(&rig.turn(), "nop_bai", json!({"noi_dung": "Đã xong"}));
        (rig, got)
    };
    for (charge, owner, want) in [
        ("チャック", false, vec!["ドー・フー・チャック"]),
        // The order says who, not the settings.
        ("チャック", true, vec!["ドー・フー・チャック"]),
        (
            "コイ+チャック",
            false,
            vec!["グエン・クォック・コイ", "ドー・フー・チャック"],
        ),
        ("", true, vec!["Người Phụ Trách"]),
    ] {
        let (rig, got) = hand_in(charge, owner);
        got.unwrap();
        assert_eq!(rig.records()[0].kind, SendKind::Submit);
        assert_eq!(rig.records()[0].tags, want, "{charge}");
    }
    // Nobody is found: nothing goes out and the PO is told.
    for charge in ["", "アン"] {
        let (rig, got) = hand_in(charge, false);
        let why = got.unwrap_err();
        assert!(why.starts_with("Chưa nộp bài"), "{why}");
        assert!(rig.records().is_empty() && rig.fake.ran("gui-tin").is_empty());
        let bell = ahw_core::donai::inbox::Inbox::new(rig.dir.path()).notices();
        assert_eq!(bell.len(), 1);
    }
    // A check still goes to the checker.
    let rig = Rig::new("2", true);
    rig.fake.set("doc-don", row("チャック", ""));
    call(&rig.turn(), "gui_check", json!({"noi_dung": "Nhờ check"})).unwrap();
    assert_eq!(rig.records()[0].tags, ["Người Kiểm"]);
}

#[test]
fn g19_230_statuses_that_are_there_or_cannot_be_read_are_not_written_over() {
    let rig = Rig::new("2", false);
    let there = row("チャック", "Đang sửa, Câu hỏi - xác nhận");
    rig.fake.set("doc-don", there);
    call(&rig.turn(), "gui_cau_hoi", json!({"noi_dung": "a"})).unwrap();
    assert!(approve(&rig).take_warnings().is_empty());
    assert!(rig.fake.ran("sua-don").is_empty());

    let unread = Reply::Ok(json!({"result": {"id": "7", "ma": "AB-7"}}));
    for bad in [Reply::Error("Graph 500: x"), unread] {
        let rig = Rig::new("2", false);
        rig.fake.set("doc-don", row("チャック", "Đang sửa"));
        call(&rig.turn(), "gui_cau_hoi", json!({"noi_dung": "a"})).unwrap();
        rig.fake.set("doc-don", bad);
        let warnings = approve(&rig).take_warnings();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("trạng thái"), "{warnings:?}");
        assert!(rig.fake.ran("sua-don").is_empty());
    }

    let rig = Rig::new("2", false);
    rig.fake.set("doc-don", row("チャック", ""));
    call(&rig.turn(), "gui_cau_hoi", json!({"noi_dung": "a"})).unwrap();
    approve(&rig);
    assert_eq!(
        rig.fake.ran("sua-don")[0]["sua"],
        json!({"trang_thai": ["Câu hỏi - xác nhận"]})
    );
}

#[test]
fn g19_231_with_nobody_to_ask_the_question_stays_with_the_po() {
    let rig = Rig::new("2", true);
    rig.fake.set("doc-don", row("アン", ""));
    let mut s = Settings::load(rig.dir.path());
    s.rules.levels[1].question = ahw_core::donai::Ask::Owner;
    s.save(rig.dir.path()).unwrap();
    let files = tempfile::tempdir().unwrap();
    let ask = json!({"files_dir": files.path(), "questions": [{"title": "t", "question": "q",
        "options": [{"label": "A"}, {"label": "B"}]}]});
    // Null: the card in the app.
    assert_eq!((rig.turn().call)("ask_user", &ask), Ok(Value::Null));
    assert!(rig.records().is_empty());
}

/// A turn of an order session on a fake Claude Code that sends `requests`.
fn order_turn(
    requests: Vec<Value>,
    call: Arc<ahw_core::claude::OrderCall>,
    confirmer: Arc<Confirmer>,
    dirs: Vec<PathBuf>,
    r: &ToolRig,
) -> (Vec<Value>, Vec<E>) {
    let model = FakeModel::from_value(json!({"steps": [{"text": "unused"}]}));
    let Chat { agent, log } = chat(r, &model, 100_000, AssistantSettings::default());
    let lines: Arc<Mutex<Vec<Value>>> = Arc::default();
    let agent = agent
        .with_confirmer(confirmer)
        .with_questions()
        .with_claude(Engine {
            cli: Arc::new(FakeCli {
                requests,
                lines: Arc::clone(&lines),
            }),
            model: None,
            effort: None,
            mode: Mode::Auto,
            dirs,
        })
        .with_order(OrderSession {
            env: Vec::new(),
            tools: Vec::new(),
            call,
        });
    agent.run_turn("làm đơn", None, &NO).unwrap();
    let events = log.events().unwrap().into_iter().map(|l| l.event).collect();
    let lines = lines.lock().unwrap().clone();
    (lines, events)
}

#[test]
fn g19_99_questions_of_an_order_session_go_through_its_policy() {
    let r = rig();
    let folder = tempfile::tempdir().unwrap();
    // A picture in the data folder but outside the order folder.
    std::fs::write(r.dir.path().join("khac.png"), [0x89, b'P', b'N', b'G']).unwrap();
    let ask = json!({"questions": [{"title": "t", "question": "q",
        "image": {"path": r.dir.path().join("khac.png"), "alt": "a"},
        "options": [{"label": "A"}, {"label": "B"}]}]});
    let requests = vec![
        request(
            "r1",
            json!({"subtype": "mcp_message", "message": {"jsonrpc": "2.0", "id": 1,
                "method": "tools/call", "params": {"name": "ask_user", "arguments": ask}}}),
        ),
        request(
            "r2",
            json!({"subtype": "can_use_tool", "tool_name": "AskUserQuestion",
                "input": {"questions": []}, "tool_use_id": "q2"}),
        ),
    ];
    let asked: Arc<Mutex<Vec<Value>>> = Arc::default();
    let seen = Arc::clone(&asked);
    let (lines, events) = order_turn(
        requests,
        Arc::new(move |name, args| {
            assert_eq!(name, "ask_user");
            seen.lock().unwrap().push(args.clone());
            Ok(json!("tự quyết"))
        }),
        Arc::new(Confirmer::with_timeout(Duration::from_millis(200))),
        vec![folder.path().to_path_buf()],
        &r,
    );
    let asked = asked.lock().unwrap();
    assert_eq!(asked.len(), 1);
    assert!(asked[0]["files_dir"].is_string());
    assert!(
        asked[0]["questions"][0]["image"]["error"].is_string(),
        "{}",
        asked[0]
    );
    let answer = |id: &str| {
        lines
            .iter()
            .find(|v| v["response"]["request_id"] == id)
            .map(|v| v["response"]["response"].to_string())
            .unwrap()
    };
    assert!(answer("r1").contains("tự quyết"));
    assert!(answer("r2").contains("deny"));
    assert!(events.iter().any(
        |e| matches!(e, E::ToolResult { ok: true, summary, .. } if summary.contains("tự quyết"))
    ));
}

#[test]
fn g19_92_a_command_of_the_session_cannot_reach_the_books_of_the_gate() {
    use ahw_core::claude::guard::{Guard, check_order};
    let data = Path::new("C:/data");
    let folder = order().folder(data);
    for command in [
        r#"Set-Content C:\data\donai\settings.json '{"auto":true}'"#,
        "echo x > ../../../../donai/settings.json",
    ] {
        let got = check_order(
            "PowerShell",
            &json!({"command": command}),
            &folder,
            std::slice::from_ref(&folder),
            data,
        );
        assert!(matches!(got, Guard::Deny(_)), "{command}: {got:?}");
    }
}

#[test]
fn g19_107_a_second_submit_of_an_order_waits_for_the_po() {
    let rig = Rig::new("1", true).owner();
    let got = call(&rig.turn(), "nop_bai", json!({"noi_dung": "Đã xong"})).unwrap();
    assert!(got.contains("Đã gửi"), "{got}");
    // Another turn, other words.
    let got = call(&rig.turn(), "nop_bai", json!({"noi_dung": "Đã xong rồi"})).unwrap();
    assert!(got.contains("chờ PO duyệt"), "{got}");
    assert_eq!(rig.fake.ran("gui-tin").len(), 1);
    assert_eq!(rig.fake.ran("sua-don").len(), 1);
}

/// The outbox of a rig with the switch and the difficulty given to it directly.
fn submit(rig: &Rig, kind: SendKind, text: &str, auto: bool) -> ahw_core::donai::outbox::Outcome {
    let out = Outbox::open(&outbox_dir(rig.dir.path())).unwrap();
    let d = draft(kind, text, vec![]);
    out.submit(&d, &teams(&rig.fake), auto, &Default::default(), now_ms())
        .unwrap()
}

fn status_of(rig: &Rig, text: &str) -> Status {
    let found = rig.records().into_iter().find(|r| r.draft.text == text);
    found.expect(text).status
}

#[test]
fn g19_108_a_newer_send_drops_the_older_cards() {
    use ahw_core::donai::outbox::Outcome;
    // A refused one and a waiting one of the same kind, then one that goes out.
    let rig = Rig::new("1", true);
    rig.fake.set("gui-tin", Reply::Error("Graph 403: no"));
    assert!(matches!(
        submit(&rig, SendKind::Check, "bị từ chối", true),
        Outcome::Failed(_)
    ));
    rig.fake.set("gui-tin", Reply::Ok(json!({"result": {}})));
    assert_eq!(submit(&rig, SendKind::Check, "mới", true), Outcome::Sent);
    assert_eq!(status_of(&rig, "bị từ chối"), Status::Rejected);

    // A submit the PO approves takes every older card with it, of every kind.
    submit(&rig, SendKind::Check, "check chờ", false);
    submit(&rig, SendKind::Question, "hỏi chờ", false);
    let Outcome::Waiting(id) = submit(&rig, SendKind::Submit, "nộp", false) else {
        panic!("card");
    };
    assert_eq!(status_of(&rig, "check chờ"), Status::Waiting);
    let out = Outbox::open(&outbox_dir(rig.dir.path())).unwrap();
    assert_eq!(
        out.approve(&id, &teams(&rig.fake), now_ms()),
        Ok(Outcome::Sent)
    );
    assert_eq!(status_of(&rig, "check chờ"), Status::Rejected);
    assert_eq!(status_of(&rig, "hỏi chờ"), Status::Rejected);

    // What may have arrived is left for the PO to look at.
    let rig = Rig::new("1", true);
    rig.fake.set("gui-tin", Reply::Timeout);
    submit(&rig, SendKind::Check, "không rõ", true);
    rig.fake.set("gui-tin", Reply::Ok(json!({"result": {}})));
    assert_eq!(submit(&rig, SendKind::Submit, "nộp", true), Outcome::Sent);
    assert_eq!(status_of(&rig, "không rõ"), Status::Unknown);
}

#[test]
fn g19_109_the_assistant_cannot_write_the_books_of_the_gate() {
    use ahw_core::claude::guard::{Guard, check};
    let data = Path::new("C:/data");
    let dirs = [data.to_path_buf()];
    for file in ["settings.json", "outbox.json"] {
        let path = format!("C:/data/donai/{file}");
        let got = check("Write", &json!({"file_path": path}), data, &dirs, data);
        assert!(matches!(got, Guard::Deny(_)), "{file}: {got:?}");
    }
    for command in [
        "Set-Content donai/settings.json '{}'",
        r"cd C:\data\donai; Set-Content outbox.json '{}'",
    ] {
        let got = check(
            "PowerShell",
            &json!({"command": command}),
            data,
            &dirs,
            data,
        );
        assert!(!matches!(got, Guard::Pass), "{command}: {got:?}");
    }
}

#[test]
fn g19_110_a_check_with_new_drawings_counts_as_a_round_even_with_the_same_words() {
    let rig = Rig::new("1", true);
    let file = order().folder(rig.dir.path()).join("ban-ve.dxf");
    let send = |n: u32| {
        std::fs::write(&file, format!("bản {n}")).unwrap();
        let args = json!({"noi_dung": "Nhờ check lại", "tep": ["ban-ve.dxf"]});
        call(&rig.turn(), "gui_check", args)
    };
    for n in 0..4 {
        assert!(send(n).is_ok(), "round {n}");
    }
    assert!(send(4).is_err());
    assert_eq!(rig.fake.ran("gui-tin").len(), 4);
}

#[test]
fn g19_111_the_po_is_told_when_a_column_did_not_change() {
    let rig = Rig::new("1", true);
    let chat = ensure_chat(rig.dir.path(), &order()).unwrap();
    rig.fake.set("sua-don", Reply::Error("Graph 403: no"));
    call(&rig.turn(), "gui_check", json!({"noi_dung": "Nhờ check"})).unwrap();
    let log = Sessions::new(&order().chat_root(rig.dir.path()))
        .open(&chat)
        .unwrap();
    assert!(
        log.events()
            .unwrap()
            .iter()
            .any(|l| matches!(&l.event, E::SystemNote { text } if text.contains("chưa đổi cột")))
    );
}
