//! OS-01..OS-28 (`docs/specs/mo-don-nhanh.md` A1, A2, A4, A5, A8, A9): the 60 second look at Teams.
//! Teams, the order store, the recycle bin and the clock are fakes in memory.

use ahw_core::donai::order::OrderRef;
use ahw_core::donai::teams::{PluginRun, Ran, RunError};
use ahw_core::order_copy::{Kind, Part, load_part, local_file, save_part};
use ahw_core::order_sync::{Event, Host, OrderSync, Stored};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const DAY: u64 = 86_400_000;
const T0: u64 = 1_800_000_000_000;

#[derive(Clone, Default)]
struct Order {
    status: Vec<&'static str>,
    ver: u64,
    files: Vec<(String, String)>,
    said: Vec<String>,
    /// (name, bytes) of files in the chat; the address is made of the name.
    chat_files: Vec<(String, String)>,
    moved: i64,
}

#[derive(Default)]
struct World {
    now: u64,
    ver: u64,
    account: &'static str,
    signed_in: Vec<&'static str>,
    orders: BTreeMap<u32, Order>,
    removed: Vec<(u64, u32)>,
    calls: Vec<(String, Value)>,
    /// Command (or `command id`) to the error it gives.
    fail: BTreeMap<String, String>,
    busy: BTreeSet<String>,
    open: BTreeSet<String>,
    store: Option<Vec<Stored>>,
    trashed: Vec<PathBuf>,
    trash_fails: bool,
    events: Vec<Event>,
    no_plugin: bool,
}

struct Fake(Mutex<World>);

impl Fake {
    fn answer(&self, cmd: &str, i: &Value) -> Result<Value, String> {
        let mut w = self.0.lock().unwrap();
        w.calls.push((cmd.to_owned(), i.clone()));
        let id = i["don"].as_str().unwrap_or_default().to_owned();
        if let Some(e) = w.fail.get(&format!("{cmd} {id}")).or(w.fail.get(cmd)) {
            return Err(e.clone());
        }
        let acc = w.account;
        if cmd == "dang-dung" {
            return Ok(json!({"tai_khoan_id": acc, "cac_id": w.signed_in, "nguon": ["Đơn hàng"]}));
        }
        if cmd == "doi" {
            let since: Option<u64> = i["delta"].as_str().and_then(|d| d.parse().ok());
            let asked =
                |k: &str, x: &str| i[k].as_array().is_some_and(|a| a.iter().any(|v| v == x));
            let row = |(id, o): (&u32, &Order)| {
                json!({"id": id.to_string(), "ma": format!("AB-{id}"),
                "trang_thai": o.status, "etag": o.ver.to_string(),
                "chuoi": [{"id": format!("c{id}"), "kenh": "k1"}]})
            };
            let changed: Vec<Value> = w
                .orders
                .iter()
                .filter(|(id, o)| match since {
                    Some(s) => o.ver > s,
                    None => {
                        asked("can", &id.to_string())
                            || o.status.iter().any(|t| asked("trang_thai", t))
                    }
                })
                .map(row)
                .collect();
            let gone: Vec<String> = match since {
                Some(s) => w
                    .removed
                    .iter()
                    .filter(|(v, _)| *v > s)
                    .map(|(_, id)| id.to_string())
                    .collect(),
                None => i["can"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter(|c| !w.orders.contains_key(&c.parse().unwrap()))
                    .map(str::to_owned)
                    .collect(),
            };
            let mark = i["kenh"]["k1"].as_i64();
            let moved: Vec<Value> = w
                .orders
                .iter()
                .filter(|(_, o)| mark.is_some_and(|m| o.moved > m))
                .map(|(id, _)| json!({"id": format!("c{id}"), "kenh": "k1"}))
                .collect();
            let top = w.orders.values().map(|o| o.moved).chain(mark).max();
            return Ok(
                json!({"tai_khoan_id": acc, "day_du": since.is_none(), "delta": w.ver.to_string(),
                "don": changed, "xoa": gone, "chuoi_moi": moved,
                "kenh": if i["kenh"].get("k1").is_some() { json!({"k1": top}) } else { json!({}) }}),
            );
        }
        if cmd == "tai" {
            let mut out = Vec::new();
            for v in i["viec"].as_array().unwrap() {
                let at = v["duong_dan"]
                    .as_str()
                    .or(v["url"].as_str())
                    .unwrap()
                    .to_owned();
                if let Some(e) = w.fail.get(&at) {
                    out.push(json!({"dich": v["dich"], "loi": e}));
                    continue;
                }
                let bytes = w
                    .orders
                    .iter()
                    .flat_map(|(id, o)| {
                        o.files
                            .iter()
                            .map(move |(n, b)| (format!("/{id}/{n}"), b))
                            .chain(
                                o.chat_files
                                    .iter()
                                    .map(move |(n, b)| (format!("https://x/{id}/{n}"), b)),
                            )
                    })
                    .find(|(k, _)| *k == at)
                    .map(|(_, b)| b.clone());
                let Some(b) = bytes else {
                    out.push(json!({"dich": v["dich"], "loi": "Graph 404"}));
                    continue;
                };
                let to = Path::new(v["dich"].as_str().unwrap());
                let mark = format!("{}|{b}", b.len());
                let same = v["dau"] == mark.as_str() && to.is_file();
                if !same {
                    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                    std::fs::write(to, &b).unwrap();
                }
                out.push(json!({"dich": v["dich"], "duong_dan_may": v["dich"], "kich_thuoc": b.len(), "dau": mark, "khong_doi": same}));
            }
            return Ok(json!({"tai_khoan_id": acc, "ket_qua": out}));
        }
        let Some(o) = w.orders.get(&id.parse().unwrap_or(0)) else {
            return Err("Graph 404: The specified item was not found".into());
        };
        Ok(match cmd {
            "doc" => {
                json!({"tai_khoan_id": acc, "don": {"id": id, "ma": format!("AB-{id}"), "etag": o.ver.to_string()}})
            }
            "tep-ds" => json!({"tai_khoan_id": acc, "tep": o.files.iter().map(|(n, b)|
                json!({"ten": n, "kich_thuoc": b.len(), "thoi_gian": b, "duong_dan": format!("/{id}/{n}")})).collect::<Vec<_>>()}),
            "chat-doc" => {
                json!({"tai_khoan_id": acc, "chuoi": [{"id": format!("c{id}"), "tin": [{"id": "m1",
                "noi_dung": o.said.join("\n"), "tep": o.chat_files.iter().map(|(n, _)|
                json!({"ten": n, "url": format!("https://x/{id}/{n}")})).collect::<Vec<_>>()}]}]})
            }
            _ => return Err(format!("Lệnh `{cmd}` không có")),
        })
    }
}

impl PluginRun for Fake {
    fn run(&self, args: &[&str], stdin: &Value, _: Duration) -> Result<Ran, RunError> {
        assert_eq!(
            &args[..2],
            ["tab", "cua-so-don"],
            "only the window's reading commands"
        );
        let (code, stdout, stderr) = match self.answer(args[2], stdin) {
            Ok(v) => (Some(0), v.to_string(), String::new()),
            Err(e) => (Some(1), String::new(), e),
        };
        Ok(Ran {
            code,
            stdout,
            stderr,
        })
    }
}

struct FakeHost(Arc<Fake>);

impl Host for FakeHost {
    fn now(&self) -> u64 {
        self.0.0.lock().unwrap().now
    }
    fn plugin(&self) -> Option<(String, Arc<dyn PluginRun>)> {
        (!self.0.0.lock().unwrap().no_plugin)
            .then(|| ("teams".into(), self.0.clone() as Arc<dyn PluginRun>))
    }
    fn ai_busy(&self, o: &OrderRef) -> bool {
        self.0.0.lock().unwrap().busy.contains(&o.id)
    }
    fn is_open(&self, o: &OrderRef) -> bool {
        self.0.0.lock().unwrap().open.contains(&o.id)
    }
    fn stored(&self) -> Result<Vec<Stored>, String> {
        self.0
            .0
            .lock()
            .unwrap()
            .store
            .clone()
            .ok_or_else(|| "không hỏi được kho".into())
    }
    fn trash(&self, p: &Path) -> io::Result<()> {
        let mut w = self.0.0.lock().unwrap();
        if w.trash_fails {
            return Err(io::Error::other("bin is full"));
        }
        w.trashed.push(p.to_owned());
        if p.is_dir() {
            std::fs::remove_dir_all(p)
        } else {
            std::fs::remove_file(p)
        }
    }
    fn tell(&self, e: Event) {
        self.0.0.lock().unwrap().events.push(e);
    }
}

struct Rig {
    dir: tempfile::TempDir,
    fake: Arc<Fake>,
    sync: OrderSync,
}

impl Rig {
    fn new() -> Self {
        let fake = Arc::new(Fake(Mutex::new(World {
            now: T0,
            account: "a",
            signed_in: vec!["a", "b"],
            store: Some(Vec::new()),
            ..World::default()
        })));
        let dir = tempfile::tempdir().unwrap();
        let sync = OrderSync::new(dir.path(), Arc::new(FakeHost(fake.clone())));
        Self { dir, fake, sync }
    }
    fn w<T>(&self, f: impl FnOnce(&mut World) -> T) -> T {
        f(&mut self.fake.0.lock().unwrap())
    }
    fn set(&self, id: u32, f: impl FnOnce(&mut Order)) {
        self.w(|w| {
            w.ver += 1;
            let ver = w.ver;
            let o = w.orders.entry(id).or_default();
            f(o);
            o.ver = ver;
        });
    }
    fn say(&self, id: u32, text: &str) {
        self.w(|w| {
            let now = w.now as i64;
            let o = w.orders.get_mut(&id).unwrap();
            o.said.push(text.into());
            o.moved = now;
        });
    }
    fn order(&self, id: u32) -> OrderRef {
        OrderRef {
            plugin: "teams".into(),
            source: "Đơn hàng".into(),
            id: id.to_string(),
        }
    }
    fn folder(&self, id: u32) -> PathBuf {
        self.order(id).folder(self.dir.path())
    }
    fn wait(&self, ms: u64) {
        self.w(|w| w.now += ms);
    }
    /// One beat and everything it asks for.
    fn beat(&self) {
        self.wait(60_000);
        let _ = self.sync.look();
        while self.sync.text_step() {}
        while self.sync.media_step() {}
    }
    fn calls(&self, cmd: &str) -> Vec<Value> {
        self.w(|w| {
            w.calls
                .iter()
                .filter(|c| c.0 == cmd)
                .map(|c| c.1.clone())
                .collect()
        })
    }
    fn read_ids(&self, cmd: &str) -> Vec<String> {
        self.calls(cmd)
            .iter()
            .map(|v| v["don"].as_str().unwrap().to_owned())
            .collect()
    }
    fn forget_calls(&self) {
        self.w(|w| w.calls.clear());
    }
    fn has(&self, id: u32, part: Part) -> bool {
        load_part(&self.folder(id), part, "a").is_some()
    }
    fn chat_text(&self, id: u32) -> String {
        let c = load_part(&self.folder(id), Part::Chat, "a").unwrap();
        c.data["chuoi"][0]["tin"][0]["noi_dung"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn clean(&self) -> Vec<String> {
        self.w(|w| w.trashed.clear());
        self.sync.clean();
        self.w(|w| {
            w.trashed
                .iter()
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        })
    }
}

fn file(n: &str, b: &str) -> (String, String) {
    (n.into(), b.into())
}

#[test]
fn os_01_every_order_in_work_is_fetched_text_first() {
    let r = Rig::new();
    r.set(1, |o| {
        o.status = vec!["Đang check"];
        o.files = vec![file("a.pdf", "A")];
        o.chat_files = vec![file("c.pdf", "C")];
    });
    r.set(2, |o| o.status = vec!["Đã hoàn thành", "Đã nhập giá"]);
    r.set(3, |o| o.status = vec!["STOP"]);
    r.set(4, |o| o.status = vec!["Đã hoàn thành", "Liên lạc"]);
    r.set(5, |o| o.status = vec![]);
    r.beat();
    for (id, kept) in [(1, true), (2, false), (3, false), (4, true), (5, false)] {
        assert_eq!(
            r.has(id, Part::Doc) && r.has(id, Part::Files) && r.has(id, Part::Chat),
            kept,
            "{id}"
        );
        assert_eq!(r.folder(id).exists(), kept, "{id}");
    }
    assert_eq!(
        std::fs::read_to_string(r.folder(1).join("a.pdf")).unwrap(),
        "A"
    );
    let c = local_file(&r.folder(1), Kind::Chat, "https://x/1/c.pdf", None).unwrap();
    assert_eq!(std::fs::read_to_string(c).unwrap(), "C");
    let order: Vec<String> = r.w(|w| w.calls.iter().map(|c| c.0.clone()).collect());
    let first_file = order.iter().position(|c| c == "tai").unwrap();
    assert!(
        order[first_file..].iter().all(|c| c == "tai"),
        "text of every order before any file: {order:?}"
    );
}

#[test]
fn os_02_a_quiet_beat_reads_no_order() {
    let r = Rig::new();
    r.set(1, |o| o.status = vec!["Đang check"]);
    r.beat();
    r.beat();
    r.forget_calls();
    r.beat();
    let cmds: Vec<String> = r.w(|w| w.calls.iter().map(|c| c.0.clone()).collect());
    assert_eq!(cmds, ["dang-dung", "doi"]);
}

#[test]
fn os_03_a_change_fetches_that_order_and_only_what_changed() {
    let r = Rig::new();
    for id in [1, 2] {
        r.set(id, |o| {
            o.status = vec!["Đang check"];
            o.files = vec![file("a.pdf", "A"), file("b.pdf", "B")];
        });
    }
    r.beat();
    r.beat();
    r.forget_calls();
    r.set(2, |o| o.files[0].1 = "A mới".into());
    r.beat();
    assert_eq!(r.read_ids("doc"), ["2"]);
    assert!(r.calls("chat-doc").is_empty());
    let jobs: Vec<Value> = r
        .calls("tai")
        .iter()
        .flat_map(|c| c["viec"].as_array().unwrap().clone())
        .collect();
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    assert_eq!(
        std::fs::read_to_string(r.folder(2).join("a.pdf")).unwrap(),
        "A mới"
    );
    r.forget_calls();
    r.say(1, "tin mới");
    r.beat();
    assert_eq!(r.read_ids("chat-doc"), ["1"]);
    assert!(r.calls("doc").is_empty());
    assert_eq!(r.chat_text(1), "tin mới");
}

#[test]
fn os_04_a_message_during_the_first_load_is_not_missed() {
    let r = Rig::new();
    r.set(1, |o| o.status = vec!["Đang check"]);
    r.wait(60_000);
    r.sync.look().unwrap();
    while r.sync.text_step() {}
    // Written after the chat was read and before the next look.
    r.wait(1000);
    r.say(1, "chen giữa");
    r.beat();
    assert_eq!(r.chat_text(1), "chen giữa");
}

#[test]
fn os_05_a_restart_goes_on_where_it_stopped() {
    let r = Rig::new();
    for id in 1..=3 {
        r.set(id, |o| o.status = vec!["Đang check"]);
    }
    r.wait(60_000);
    r.sync.look().unwrap();
    assert!(r.sync.text_step());
    let Rig { dir, fake, sync } = r;
    drop(sync);
    let sync = OrderSync::new(dir.path(), Arc::new(FakeHost(fake.clone())));
    let r = Rig { dir, fake, sync };
    r.forget_calls();
    r.beat();
    assert!((1..=3).all(|id| r.has(id, Part::Doc)));
    assert_eq!(
        r.read_ids("doc").len(),
        2,
        "the one that was read is not read again"
    );
    assert!(
        r.calls("doi")[0]["delta"].is_string(),
        "from the mark, not from the start"
    );
}

#[test]
fn os_06_a_new_order_goes_before_the_first_load() {
    let r = Rig::new();
    for id in 1..=5 {
        r.set(id, |o| o.status = vec!["Chưa triển khai"]);
    }
    r.wait(60_000);
    r.sync.look().unwrap();
    assert!(r.sync.text_step());
    r.set(6, |o| o.status = vec!["Chưa triển khai"]);
    r.wait(60_000);
    r.sync.look().unwrap();
    r.forget_calls();
    assert!(r.sync.text_step());
    assert_eq!(r.read_ids("doc"), ["6"]);
}

#[test]
fn os_07_a_finished_order_is_followed_until_it_is_in_the_store() {
    let r = Rig::new();
    r.set(1, |o| o.status = vec!["Đang check"]);
    r.beat();
    r.set(1, |o| o.status = vec!["Đã hoàn thành"]);
    r.beat();
    r.forget_calls();
    r.say(1, "sau khi xong");
    r.beat();
    assert_eq!(r.chat_text(1), "sau khi xong");
    r.w(|w| {
        w.store = Some(vec![Stored {
            id: "1".into(),
            code: "AB-1".into(),
            at: Some(w.now),
        }])
    });
    r.sync.clean();
    r.forget_calls();
    r.say(1, "sau khi vào kho");
    r.set(1, |_| {});
    r.beat();
    assert!(r.calls("chat-doc").is_empty() && r.calls("doc").is_empty());
}

#[test]
fn os_08_a_file_waits_while_the_ai_works() {
    let r = Rig::new();
    r.set(1, |o| {
        o.status = vec!["Đang triển khai"];
        o.files = vec![file("a.pdf", "A"), file("b.pdf", "B")];
    });
    r.beat();
    r.w(|w| w.busy.insert("1".into()));
    r.set(1, |o| {
        o.files.remove(1);
        o.files[0].1 = "A2".into();
        o.files.push(file("c.pdf", "C"));
    });
    r.w(|w| w.events.clear());
    r.beat();
    let read = |n: &str| std::fs::read_to_string(r.folder(1).join(n)).ok();
    assert_eq!(
        (read("a.pdf").as_deref(), read("b.pdf").as_deref()),
        (Some("A"), Some("B"))
    );
    assert_eq!(
        read("c.pdf").as_deref(),
        Some("C"),
        "a new file harms nothing"
    );
    assert!(r.w(|w| w.events.contains(&Event::Changed {
        order: OrderRef {
            plugin: "teams".into(),
            source: "Đơn hàng".into(),
            id: "1".into()
        },
        part: Part::Files
    })));
    r.beat();
    assert_eq!(read("a.pdf").as_deref(), Some("A"));
    r.w(|w| w.busy.clear());
    r.beat();
    assert_eq!(
        (read("a.pdf").as_deref(), read("b.pdf")),
        (Some("A2"), None)
    );
    assert!(
        r.w(|w| w.trashed.iter().any(|p| p.ends_with("b.pdf"))),
        "to the recycle bin"
    );
}

#[test]
fn os_09_what_the_app_did_not_fetch_stays() {
    let r = Rig::new();
    r.set(1, |o| {
        o.status = vec!["Đang triển khai"];
        o.files = vec![file("a.pdf", "A")];
    });
    r.beat();
    std::fs::write(r.folder(1).join("AB-1-s.dxf"), "AI").unwrap();
    std::fs::write(r.folder(1).join("a.pdf"), "sửa trên máy").unwrap();
    r.beat();
    assert_eq!(
        std::fs::read_to_string(r.folder(1).join("a.pdf")).unwrap(),
        "sửa trên máy",
        "same version: left alone"
    );
    r.set(1, |o| o.files[0].1 = "A2".into());
    r.beat();
    assert_eq!(
        std::fs::read_to_string(r.folder(1).join("a.pdf")).unwrap(),
        "A2"
    );
    r.set(1, |o| o.files.clear());
    r.beat();
    assert!(!r.folder(1).join("a.pdf").exists());
    assert_eq!(
        std::fs::read_to_string(r.folder(1).join("AB-1-s.dxf")).unwrap(),
        "AI"
    );
}

#[test]
fn os_10_a_file_that_fails_is_tried_at_the_next_beat() {
    let r = Rig::new();
    r.set(1, |o| {
        o.status = vec!["Đang check"];
        o.files = vec![file("a.pdf", "A"), file("b.pdf", "B")];
    });
    r.w(|w| {
        w.fail.insert(
            "/1/a.pdf".into(),
            "Không ghi được `a.pdf`: đang được dùng (os error 32)".into(),
        )
    });
    r.beat();
    assert!(r.folder(1).join("b.pdf").is_file() && !r.folder(1).join("a.pdf").exists());
    r.w(|w| w.fail.clear());
    r.beat();
    assert!(r.folder(1).join("a.pdf").is_file());
}

#[test]
fn os_11_throttling_stops_everything_for_as_long_as_asked() {
    let r = Rig::new();
    for id in 1..=3 {
        r.set(id, |o| o.status = vec!["Đang check"]);
    }
    r.wait(60_000);
    r.sync.look().unwrap();
    r.w(|w| {
        w.fail.insert(
            "doc".into(),
            "Microsoft đang giới hạn tần suất, thử lại sau 200 giây".into(),
        )
    });
    while r.sync.text_step() {}
    assert_eq!(r.calls("doc").len(), 1, "no second order after the refusal");
    r.w(|w| w.fail.clear());
    r.forget_calls();
    r.beat();
    assert!(r.w(|w| w.calls.is_empty()), "still waiting");
    r.wait(150_000);
    r.beat();
    assert!((1..=3).all(|id| r.has(id, Part::Doc)));
}

#[test]
fn os_12_one_order_that_fails_does_not_hold_the_others() {
    let r = Rig::new();
    for id in 1..=3 {
        r.set(id, |o| o.status = vec!["Đang check"]);
    }
    r.w(|w| w.fail.insert("chat-doc 2".into(), "Graph 500: x".into()));
    r.beat();
    assert!(r.has(1, Part::Chat) && r.has(3, Part::Chat) && !r.has(2, Part::Chat));
    assert!(r.has(2, Part::Doc), "its cells do not wait for its chat");
    let n = r.calls("chat-doc").len();
    assert!(n <= 4, "not again and again in one beat: {n}");
    r.w(|w| w.fail.clear());
    r.wait(DAY / 24);
    r.beat();
    assert!(r.has(2, Part::Chat));
}

#[test]
fn os_13_an_order_that_is_gone_hides_its_copy() {
    let r = Rig::new();
    for id in 1..=2 {
        r.set(id, |o| o.status = vec!["Đang check"]);
    }
    r.beat();
    r.w(|w| {
        w.ver += 1;
        let v = w.ver;
        w.orders.remove(&1);
        w.removed.push((v, 1));
    });
    r.w(|w| {
        w.fail
            .insert("doc 2".into(), "Graph 403: Access denied".into())
    });
    r.set(2, |_| {});
    r.beat();
    assert!(!r.has(1, Part::Doc) && !r.has(2, Part::Doc));
    assert!(r.folder(1).is_dir(), "the folder waits its 30 days");
}

#[test]
fn os_14_the_store_date_decides_after_thirty_days() {
    let r = Rig::new();
    for id in 1..=6 {
        r.set(id, |o| {
            o.status = vec!["Đang check"];
            o.files = vec![file("a.pdf", "A")];
        });
    }
    r.beat();
    for id in 1..=6 {
        r.set(id, |o| o.status = vec!["Đã hoàn thành"]);
    }
    r.beat();
    let at = r.w(|w| w.now);
    let kept = |id: u32, at: Option<u64>| Stored {
        id: id.to_string(),
        code: format!("AB-{id}"),
        at,
    };
    // 6 never enters the store; 5 has another code there, so it is another order.
    let mut five = kept(5, Some(at));
    five.code = "KHAC-5".into();
    r.w(|w| {
        w.store = Some(vec![
            kept(1, Some(at)),
            kept(2, Some(at + DAY)),
            kept(3, Some(at)),
            kept(4, Some(at)),
            five,
        ])
    });
    assert!(r.clean().is_empty());
    r.wait(29 * DAY);
    assert!(r.clean().is_empty(), "29 days");
    r.set(3, |o| o.status = vec!["Đang sửa"]);
    r.beat();
    r.w(|w| w.open.insert("4".into()));
    r.wait(DAY);
    r.w(|w| w.store = None);
    assert!(r.clean().is_empty(), "the store cannot be asked");
    r.w(|w| {
        w.store = Some(vec![
            kept(1, Some(at)),
            kept(2, Some(at + DAY)),
            kept(3, Some(at)),
            kept(4, Some(at)),
        ])
    });
    assert_eq!(r.clean(), ["1"]);
    assert!(!r.folder(1).exists() && r.folder(6).exists());
    r.w(|w| {
        w.open.clear();
        w.busy.insert("4".into());
    });
    assert!(r.clean().is_empty(), "the AI works on it");
    r.w(|w| w.busy.clear());
    assert_eq!(r.clean(), ["4"]);
}

#[test]
fn os_15_without_a_date_the_first_sight_in_the_store_counts() {
    let r = Rig::new();
    r.set(1, |o| o.status = vec!["Đang check"]);
    r.beat();
    r.set(1, |o| o.status = vec!["Đã hoàn thành"]);
    r.beat();
    r.wait(40 * DAY);
    r.w(|w| {
        w.store = Some(vec![Stored {
            id: "1".into(),
            code: "AB-1".into(),
            at: None,
        }])
    });
    assert!(r.clean().is_empty());
    r.wait(29 * DAY);
    assert!(r.clean().is_empty());
    r.wait(DAY);
    assert_eq!(r.clean(), ["1"]);
}

#[test]
fn os_16_a_stopped_or_deleted_order_is_cleaned_after_thirty_days() {
    let r = Rig::new();
    for id in 1..=3 {
        r.set(id, |o| o.status = vec!["Đang check"]);
    }
    r.beat();
    r.set(1, |o| o.status = vec!["STOP"]);
    r.set(3, |o| o.status = vec!["STOP"]);
    r.w(|w| {
        w.ver += 1;
        let v = w.ver;
        w.orders.remove(&2);
        w.removed.push((v, 2));
    });
    r.beat();
    r.wait(20 * DAY);
    r.set(3, |o| o.status = vec!["Đang sửa"]);
    r.beat();
    r.wait(9 * DAY);
    assert!(r.clean().is_empty());
    r.set(3, |o| o.status = vec!["STOP"]);
    r.beat();
    r.wait(DAY);
    assert_eq!(
        r.clean(),
        ["1", "2"],
        "3 was opened again: its days start over"
    );
}

#[test]
fn os_17_an_old_order_only_looked_at_loses_its_text() {
    let r = Rig::new();
    r.set(9, |o| o.status = vec!["Đã hoàn thành", "Đã nhập giá"]);
    save_part(&r.folder(9), Part::Doc, &json!({"tai_khoan_id": "a"}), T0).unwrap();
    std::fs::write(r.folder(9).join("ghi-chu.txt"), "của tôi").unwrap();
    r.sync.viewed(&r.order(9), "AB-9");
    r.beat();
    assert!(
        r.calls("doc").is_empty(),
        "looking does not start following"
    );
    r.wait(29 * DAY);
    assert!(r.clean().is_empty());
    r.sync.viewed(&r.order(9), "AB-9");
    r.wait(29 * DAY);
    assert!(r.clean().is_empty(), "opened again meanwhile");
    r.wait(DAY);
    assert_eq!(r.clean(), ["ban-luu"]);
    assert!(r.folder(9).join("ghi-chu.txt").is_file());
}

#[test]
fn os_18_a_bin_that_refuses_keeps_the_folder_and_says_so_once() {
    let r = Rig::new();
    r.set(1, |o| o.status = vec!["Đang check"]);
    r.beat();
    r.set(1, |o| o.status = vec!["STOP"]);
    r.beat();
    r.wait(31 * DAY);
    r.w(|w| {
        w.trash_fails = true;
        w.events.clear();
    });
    r.sync.clean();
    r.sync.clean();
    assert!(r.folder(1).is_dir());
    assert_eq!(
        r.w(|w| w
            .events
            .iter()
            .filter(|e| matches!(e, Event::Notice(_)))
            .count()),
        1
    );
}

#[test]
fn os_19_signing_out_removes_that_accounts_text_and_keeps_the_files() {
    let r = Rig::new();
    r.set(1, |o| {
        o.status = vec!["Đang check"];
        o.files = vec![file("a.pdf", "A")];
    });
    r.beat();
    // On the list, but not in work: this account has no copy of it.
    r.set(50, |o| o.status = vec!["Đã hoàn thành"]);
    let theirs = OrderRef {
        id: "50".into(),
        ..r.order(1)
    }
    .folder(r.dir.path());
    save_part(&theirs, Part::Doc, &json!({"tai_khoan_id": "b"}), T0).unwrap();
    let view = ahw_core::order_copy::view_file(r.dir.path(), "teams", "Đơn hàng", "v1");
    ahw_core::order_copy::save_copy(&view, &json!({"tai_khoan_id": "a"}), T0).unwrap();
    r.w(|w| {
        w.account = "b";
        w.signed_in = vec!["b"];
    });
    r.wait(60_000);
    r.sync.look().unwrap();
    assert!(!r.has(1, Part::Doc) && !view.exists());
    assert!(r.folder(1).join("a.pdf").is_file());
    assert!(load_part(&theirs, Part::Doc, "b").is_some());
    // The other account reads everything for itself.
    while r.sync.text_step() {}
    assert!(load_part(&r.folder(1), Part::Doc, "b").is_some());
}

#[test]
fn os_20_a_full_disk_stops_files_and_says_so_once() {
    let r = Rig::new();
    for id in 1..=3 {
        r.set(id, |o| {
            o.status = vec!["Đang check"];
            o.files = vec![file("a.pdf", "A")];
        });
        r.w(|w| {
            w.fail.insert(
                format!("/{id}/a.pdf"),
                "Không ghi được `a.pdf`: hết chỗ (os error 112)".into(),
            )
        });
    }
    r.beat();
    assert_eq!(r.calls("tai").len(), 1, "no other file is tried");
    r.beat();
    assert!((1..=3).all(|id| r.has(id, Part::Doc)));
    assert_eq!(
        r.w(|w| w
            .events
            .iter()
            .filter(|e| matches!(e, Event::Notice(_)))
            .count()),
        1
    );
    // Without the plugin, or with one that lacks the commands, nothing happens and nothing breaks.
    r.w(|w| w.no_plugin = true);
    assert!(r.sync.look().is_err());
    r.w(|w| {
        w.no_plugin = false;
        w.fail
            .insert("dang-dung".into(), "Lệnh `dang-dung` không có.".into());
    });
    assert!(r.sync.look().is_err());
    assert!(r.has(1, Part::Doc));
}

#[test]
fn os_21_an_open_order_is_read_by_its_window() {
    let r = Rig::new();
    r.set(1, |o| {
        o.status = vec!["Đang check"];
        o.files = vec![file("a.pdf", "A")];
    });
    r.beat();
    r.w(|w| {
        w.open.insert("1".into());
        w.events.clear();
    });
    r.forget_calls();
    r.set(1, |o| o.files[0].1 = "A2".into());
    r.beat();
    assert!(r.calls("doc").is_empty() && r.calls("tep-ds").is_empty());
    let told = |p| Event::Changed {
        order: r.order(1),
        part: p,
    };
    assert!(r.w(|w| w.events.contains(&told(Part::Files)) && w.events.contains(&told(Part::Doc))));
    // The window read it and says so: the file is fetched.
    let answer = json!({"tai_khoan_id": "a", "tep": [{"ten": "a.pdf", "kich_thuoc": 2, "thoi_gian": "A2", "duong_dan": "/1/a.pdf"}]});
    save_part(&r.folder(1), Part::Files, &answer, 1).unwrap();
    r.sync.saved(&r.order(1), Part::Files, &answer);
    while r.sync.media_step() {}
    assert_eq!(
        std::fs::read_to_string(r.folder(1).join("a.pdf")).unwrap(),
        "A2"
    );
}

#[test]
fn os_22_a_chat_that_says_nothing_new_asks_for_no_file() {
    let r = Rig::new();
    r.set(1, |o| {
        o.status = vec!["Đang check"];
        o.chat_files = vec![file("c.pdf", "C")];
    });
    r.beat();
    r.forget_calls();
    // Teams lists a long thread as changed on every look.
    r.w(|w| w.orders.get_mut(&1).unwrap().moved = w.now as i64);
    r.beat();
    assert_eq!(r.calls("chat-doc").len(), 1);
    assert!(r.calls("tai").is_empty());
}

#[test]
fn os_23_an_old_order_the_ai_works_on_is_followed_again() {
    let r = Rig::new();
    r.set(9, |o| {
        o.status = vec!["Đã hoàn thành"];
        o.files = vec![file("a.pdf", "A")];
    });
    r.sync.viewed(&r.order(9), "AB-9");
    r.beat();
    assert!(r.calls("doc").is_empty());
    r.w(|w| w.busy.insert("9".into()));
    r.beat();
    assert!(r.has(9, Part::Doc) && r.folder(9).join("a.pdf").is_file());
}

#[test]
fn os_24_after_hours_without_network_everything_is_made_up_for() {
    let r = Rig::new();
    let fail = |cmd: &str| r.w(|w| w.fail.insert(cmd.into(), "error sending request".into()));
    let a = || std::fs::read_to_string(r.folder(1).join("a.pdf")).unwrap();
    r.set(1, |o| {
        o.status = vec!["Đang check"];
        o.files = vec![file("a.pdf", "A")];
    });
    fail("tai");
    r.beat();
    fail("doi");
    r.forget_calls();
    for _ in 0..180 {
        r.beat();
    }
    assert!(r.calls("tai").is_empty(), "nothing else is tried meanwhile");
    r.w(|w| w.fail.clear());
    r.beat();
    assert_eq!(a(), "A");
    // Also when only the downloads fail, for a day.
    fail("tai");
    r.set(1, |o| o.files[0].1 = "A2".into());
    for _ in 0..24 * 60 {
        r.beat();
    }
    r.w(|w| w.fail.clear());
    for _ in 0..61 {
        r.beat();
    }
    assert_eq!(a(), "A2");
}

#[test]
fn os_25_an_order_taken_back_into_work_gets_its_thirty_days_again() {
    let r = Rig::new();
    let both = |f: fn(&mut Order)| (1..=2).for_each(|id| r.set(id, f));
    both(|o| {
        o.status = vec!["Đang check"];
        o.files = vec![file("a.pdf", "A")];
    });
    r.beat();
    let at = Some(r.w(|w| w.now));
    let stored = |id: u32| Stored {
        id: id.to_string(),
        code: format!("AB-{id}"),
        at,
    };
    r.w(|w| w.store = Some((1..=2).map(stored).collect()));
    both(|o| o.status = vec!["Đã hoàn thành"]);
    r.beat();
    assert!(r.clean().is_empty());
    r.wait(29 * DAY);
    // One is taken back, the AI works on the other.
    r.set(1, |o| o.status = vec!["Đang sửa"]);
    r.w(|w| w.busy.insert("2".into()));
    r.beat();
    r.beat();
    r.set(1, |o| {
        o.status = vec!["Đã hoàn thành"];
        o.files[0].1 = "A2".into();
    });
    r.w(|w| w.busy.clear());
    r.beat();
    assert_eq!(
        std::fs::read_to_string(r.folder(1).join("a.pdf")).unwrap(),
        "A2"
    );
    r.wait(2 * DAY);
    assert!(r.clean().is_empty(), "worked on two days ago");
    r.wait(29 * DAY);
    assert_eq!(r.clean(), ["1", "2"]);
}

#[test]
fn os_26_a_file_somebody_put_there_goes_to_the_bin_first() {
    let r = Rig::new();
    std::fs::create_dir_all(r.folder(1)).unwrap();
    for (n, b) in [("a.pdf", "mine"), ("b.pdf", "B"), ("c.pdf", "mine too")] {
        std::fs::write(r.folder(1).join(n), b).unwrap();
    }
    r.set(1, |o| {
        o.status = vec!["Đang check"];
        o.files = vec![file("a.pdf", "A"), file("b.pdf", "B"), file("c.pdf", "C")];
    });
    r.w(|w| w.fail.insert("/1/c.pdf".into(), "Graph 503: x".into()));
    r.beat();
    let read = |n: &str| std::fs::read_to_string(r.folder(1).join(n)).unwrap();
    assert_eq!(
        [read("a.pdf"), read("b.pdf"), read("c.pdf")],
        ["A", "B", "mine too"]
    );
    let binned = r.w(|w| w.trashed.clone());
    assert_eq!(binned.len(), 1, "only the one that was lost: {binned:?}");
    assert!(binned[0].ends_with("a.pdf") && binned[0] != r.folder(1).join("a.pdf"));
}

#[test]
fn os_27_a_window_that_closes_before_it_read_leaves_the_change_to_the_beat() {
    let r = Rig::new();
    r.set(1, |o| {
        o.status = vec!["Đang check"];
        o.files = vec![file("a.pdf", "A")];
    });
    r.beat();
    r.w(|w| w.open.insert("1".into()));
    r.set(1, |o| o.files[0].1 = "A2".into());
    r.beat();
    r.w(|w| w.open.clear());
    r.beat();
    assert_eq!(
        std::fs::read_to_string(r.folder(1).join("a.pdf")).unwrap(),
        "A2"
    );
    // Read, and nothing new: it is not asked for again.
    r.w(|w| w.open.insert("1".into()));
    r.say(1, "x");
    r.beat();
    r.sync.same(&r.order(1), Part::Chat);
    r.w(|w| w.events.clear());
    r.beat();
    assert!(r.w(|w| w.events.is_empty()));
}

#[test]
fn os_28_an_order_only_looked_at_gets_its_files_when_it_is_in_work_again() {
    let r = Rig::new();
    r.set(9, |o| {
        o.status = vec!["Đã hoàn thành"];
        o.files = vec![file("a.pdf", "A")];
        o.chat_files = vec![file("c.pdf", "C")];
    });
    // Its window kept the text: the list of files is here, the files are not.
    r.sync.viewed(&r.order(9), "AB-9");
    let list = json!({"tai_khoan_id": "a", "tep": [{"ten": "a.pdf", "kich_thuoc": 1, "thoi_gian": "A", "duong_dan": "/9/a.pdf"}]});
    save_part(&r.folder(9), Part::Files, &list, 1).unwrap();
    r.beat();
    assert!(!r.folder(9).join("a.pdf").exists());
    r.set(9, |o| o.status = vec!["Đang sửa"]);
    r.beat();
    assert!(r.folder(9).join("a.pdf").is_file());
    assert!(r.folder(9).join("tep-chat/c.pdf").is_file());
}

#[test]
fn os_90_the_orders_in_work_are_known_only_after_a_whole_look() {
    let r = Rig::new();
    r.set(1, |o| o.status = vec!["Đang check"]);
    r.set(2, |o| o.status = vec!["Đã hoàn thành"]);
    assert_eq!(r.sync.orders(), None);
    r.beat();
    let all = r.sync.orders().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].order, r.order(1));
    assert_eq!(all[0].status, ["Đang check"]);
    // A look that did not reach Teams is no empty list.
    r.w(|w| w.no_plugin = true);
    r.beat();
    assert_eq!(r.sync.orders(), None);
}
