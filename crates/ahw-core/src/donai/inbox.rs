//! Taking work (spec 37 to 41, 56): what the Teams plugin says is new, routed and kept in
//! `<data>/donai/inbox.json` until a session has done it. Work is on disk before its message
//! counts as handled (`seen.json`), and leaves only when its turn ended.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::intake::{self, Incoming, IntakeConfig, Route, Seen};
use super::locked;
use super::order::{OrderRef, chat_of};
use super::settings::{Person, Settings};
use super::teams::PluginRun;
use super::tools::outbox_dir;
use crate::store::write_atomic;

/// Each read goes back this far, for what Teams shows late; `seen.json` keeps it once.
pub const OVERLAP_MS: u64 = 10 * 60 * 1000;
const READ: Duration = Duration::from_secs(300);
/// The skill of an order with no command of its own.
pub const ORDER_SKILL: &str = "ohta-lamdon";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Job {
    /// The first message of an order's session.
    Start,
    /// One more message of a session.
    Message,
    Stop,
    Coordinator,
}

/// Where the work came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Taken from Teams by itself: dropped when the switch is off.
    Teams,
    /// Asked for in the app.
    Local,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attached {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delivery {
    pub id: String,
    pub job: Job,
    pub origin: Origin,
    pub order: Option<OrderRef>,
    pub code: String,
    /// What the model gets.
    pub text: String,
    pub files: Vec<Attached>,
    /// Empty for work of the app; else the person must still be on the list.
    pub sender_id: String,
    pub at_ms: u64,
    pub not_before_ms: u64,
    /// A turn was started for it and did not end.
    pub started: bool,
}

/// How the id of an order given by its column begins; every other id is that of a message.
const GIVEN: &str = "giao:";

impl Delivery {
    /// The order whose thread has the message this work came with, when it gets a heart: words
    /// of Teams the AI took as work.
    pub fn to_heart(&self) -> Option<&OrderRef> {
        let taken = self.origin == Origin::Teams && self.job != Job::Stop;
        (self.order.as_ref()).filter(|_| taken && !self.id.starts_with(GIVEN))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    /// Not on the list.
    Stranger,
    /// An order went to the AI and the list does not say who did it.
    UnknownAssigner,
    /// `who` is the whole line.
    Problem,
}

/// A line for the bell, kept until the window took it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    pub id: String,
    pub kind: NoticeKind,
    pub who: String,
    pub code: String,
    /// Offered to be put on the list.
    pub add: Option<Person>,
}

/// What the app remembers of an order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    pub code: String,
    pub level: String,
    /// Who gave it to the AI on Teams, by the name there; empty when that is not known.
    pub giver: String,
    /// The last message that came for it from outside.
    pub replied_ms: u64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Data {
    /// The switch-on time `mark_ms` and `cursor` belong to.
    since_ms: Option<u64>,
    /// Everything before this was read.
    mark_ms: u64,
    /// The plugin's own, given back to it.
    cursor: Value,
    pending: Vec<Delivery>,
    notices: Vec<Notice>,
    book: BTreeMap<String, Known>,
}

impl Data {
    fn drop_taken(&mut self) {
        self.pending.retain(|d| d.origin != Origin::Teams);
    }

    fn push(&mut self, d: Delivery) {
        if !self.pending.iter().any(|p| p.id == d.id) {
            self.pending.push(d);
        }
    }

    fn notice(&mut self, n: Notice) {
        if !self.notices.iter().any(|x| x.id == n.id) {
            self.notices.push(n);
        }
    }

    fn has_work(&self, order: &OrderRef) -> bool {
        self.pending
            .iter()
            .any(|d| matches!(d.job, Job::Start | Job::Message) && d.order.as_ref() == Some(order))
    }
}

/// What `tab nhan-viec` of the plugin gives.
#[derive(Deserialize)]
struct Feed {
    ai: Account,
    #[serde(default)]
    chu: Option<Account>,
    #[serde(default)]
    tin: Vec<Message>,
    #[serde(default)]
    giao: Vec<Assignment>,
    #[serde(default)]
    moc: Value,
    #[serde(default)]
    loi: Vec<String>,
}

#[derive(Deserialize)]
struct Account {
    id: String,
    ten: String,
}

#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct Message {
    id: String,
    nguon: String,
    don: String,
    ma: String,
    nguoi_id: String,
    nguoi: String,
    noi_dung: String,
    luc_ms: u64,
    tep: Vec<File>,
}

#[derive(Deserialize)]
struct File {
    ten: String,
    url: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Assignment {
    nguon: String,
    don: String,
    ma: String,
    boi_id: String,
    boi: String,
    luc_ms: u64,
}

fn one_line(text: &str) -> String {
    intake::quoted(&text.replace(['\r', '\n'], " "))
}

/// Routes one item of the feed into `data`; `true`: it is to be marked as handled.
struct Router<'a> {
    data_dir: &'a Path,
    plugin: &'a str,
    ai: &'a Account,
    config: IntakeConfig,
}

impl Router<'_> {
    fn order(&self, source: &str, id: &str) -> Option<OrderRef> {
        (!id.is_empty()).then(|| OrderRef {
            plugin: self.plugin.to_owned(),
            source: source.to_owned(),
            id: id.to_owned(),
        })
    }

    fn has_session(&self, data: &Data, order: &OrderRef) -> bool {
        chat_of(self.data_dir, order).is_some() || data.has_work(order)
    }

    fn message(&self, data: &mut Data, m: Message) {
        if m.nguoi_id == self.ai.id {
            return;
        }
        let order = self.order(&m.nguon, &m.don);
        let code = if m.ma.is_empty() { &m.don } else { &m.ma };
        let code = one_line(code);
        let has_session = order.as_ref().is_some_and(|o| self.has_session(data, o));
        let msg = Incoming {
            id: m.id.clone(),
            order: order.as_ref().map(|_| code.clone()),
            sender_id: m.nguoi_id.clone(),
            sender: m.nguoi.clone(),
            // The plugin only gives messages that tag the account.
            mentions: vec![self.ai.ten.clone()],
            text: m.noi_dung,
            at_ms: m.luc_ms,
        };
        let skill = intake::command_of(&msg, &self.config).map(|c| c.skill.clone());
        let (job, text) = match intake::route(&msg, &self.config, has_session) {
            Route::Ignore => return,
            Route::Stranger { sender, .. } => {
                let who = one_line(&sender);
                let add = (!m.nguoi_id.trim().is_empty()).then(|| Person {
                    id: m.nguoi_id,
                    name: who.clone(),
                });
                data.notice(Notice {
                    id: m.id,
                    kind: NoticeKind::Stranger,
                    who,
                    code,
                    add,
                });
                return;
            }
            Route::Start { prompt, .. } => {
                let skill = skill.unwrap_or_else(|| ORDER_SKILL.to_owned());
                (Job::Start, format!("/{skill} {code}\n\n{prompt}"))
            }
            Route::ToSession { prompt, .. } => (Job::Message, prompt),
            Route::Stop { .. } => {
                // Nothing that still waits for the order may start after this.
                data.pending
                    .retain(|d| d.order != order || d.job == Job::Coordinator);
                (Job::Stop, String::new())
            }
            Route::Coordinator { prompt, .. } => {
                let about = order.as_ref().map_or_else(String::new, |o| {
                    format!(
                        "\n[Đơn: nguồn `{}`, id `{}`, mã `{code}`]",
                        one_line(&o.source),
                        one_line(&o.id)
                    )
                });
                (Job::Coordinator, format!("{prompt}{about}"))
            }
        };
        if let Some(order) = &order {
            let known = data.book.entry(order.key()).or_default();
            known.code.clone_from(&code);
            known.replied_ms = known.replied_ms.max(m.luc_ms);
            // What comes to a session later is about the work, it does not give it.
            if matches!(job, Job::Start | Job::Coordinator) {
                m.nguoi.trim().clone_into(&mut known.giver);
            }
        }
        data.push(Delivery {
            id: m.id,
            job,
            origin: Origin::Teams,
            order,
            code,
            text,
            files: (m.tep.into_iter())
                .map(|f| Attached {
                    name: f.ten,
                    url: f.url,
                })
                .collect(),
            sender_id: m.nguoi_id,
            at_ms: m.luc_ms,
            not_before_ms: 0,
            started: false,
        });
    }

    fn assignment(&self, data: &mut Data, id: String, a: Assignment) {
        if a.boi_id == self.ai.id {
            return;
        }
        let Some(order) = self.order(&a.nguon, &a.don) else {
            return;
        };
        let code = if a.ma.is_empty() { &a.don } else { &a.ma };
        let code = one_line(code);
        let who = one_line(&a.boi);
        if a.boi_id.is_empty() {
            data.notice(Notice {
                id,
                kind: NoticeKind::UnknownAssigner,
                who: String::new(),
                code,
                add: None,
            });
            return;
        }
        if !self.config.allowed_ids.contains(&a.boi_id) {
            data.notice(Notice {
                id,
                kind: NoticeKind::Stranger,
                add: Some(Person {
                    id: a.boi_id,
                    name: who.clone(),
                }),
                who,
                code,
            });
            return;
        }
        if self.has_session(data, &order) {
            return;
        }
        let skill = (self.config.commands.iter())
            .find(|c| c.on && c.name == "/lamdon")
            .map_or(ORDER_SKILL, |c| c.skill.as_str());
        let known = data.book.entry(order.key()).or_default();
        known.code.clone_from(&code);
        a.boi.trim().clone_into(&mut known.giver);
        data.push(Delivery {
            id,
            job: Job::Start,
            origin: Origin::Teams,
            order: Some(order),
            text: format!(
                "/{skill} {code}\n\nĐơn này vừa được {who} giao cho AI (đặt Người triển khai)."
            ),
            code,
            files: Vec::new(),
            sender_id: a.boi_id,
            at_ms: a.luc_ms,
            not_before_ms: 0,
            started: false,
        });
    }
}

fn read_feed(plugin: &dyn PluginRun, tu_ms: u64, cursor: &Value) -> Result<Feed, String> {
    let ran = plugin
        .run(
            &["tab", "nhan-viec"],
            &json!({"tu_ms": tu_ms, "moc": cursor}),
            READ,
        )
        .map_err(|_| "không chạy được plugin Teams".to_owned())?;
    if ran.code != Some(0) {
        return Err(format!("plugin Teams báo lỗi: {}", ran.stderr.trim()));
    }
    let feed: Feed = serde_json::from_str(&ran.stdout).map_err(|_| {
        "plugin Teams không trả dữ liệu nhận việc đọc được: cập nhật plugin".to_owned()
    })?;
    if feed.ai.id.trim().is_empty() || feed.ai.ten.trim().is_empty() {
        return Err("plugin Teams chưa đặt tài khoản AI".into());
    }
    Ok(feed)
}

/// The books of intake in one data folder.
pub struct Inbox {
    data_dir: PathBuf,
}

impl Inbox {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
        }
    }

    fn file(&self) -> PathBuf {
        outbox_dir(&self.data_dir).join("inbox.json")
    }

    fn load(&self) -> Result<Data, String> {
        let path = self.file();
        match fs::read(&path) {
            Ok(b) => {
                serde_json::from_slice(&b).map_err(|e| format!("{} bị hỏng: {e}", path.display()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Data::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    fn save(&self, data: &Data) -> Result<(), String> {
        let path = self.file();
        let bytes = serde_json::to_vec(data).map_err(|e| e.to_string())?;
        write_atomic(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn seen(&self) -> Result<Seen, String> {
        Seen::open(&outbox_dir(&self.data_dir).join("seen.json"))
    }

    /// Reads, changes and writes the file under its lock.
    fn change<T>(&self, edit: impl FnOnce(&mut Data) -> Result<T, String>) -> Result<T, String> {
        let _lock = locked(&outbox_dir(&self.data_dir).join("inbox.lock"))?;
        let mut data = self.load()?;
        let before = serde_json::to_vec(&data).map_err(|e| e.to_string())?;
        let out = edit(&mut data)?;
        // The service looks every second: an unchanged file is not written again.
        if serde_json::to_vec(&data).map_err(|e| e.to_string())? != before {
            self.save(&data)?;
        }
        Ok(out)
    }

    fn peek<T: Default>(&self, read: impl FnOnce(Data) -> T) -> T {
        self.load().map(read).unwrap_or_default()
    }

    fn drop_taken(&self) -> Result<(), String> {
        if !self.file().exists() {
            return Ok(());
        }
        self.change(|d| {
            d.drop_taken();
            Ok(())
        })
    }

    /// One read of the plugin. With the switch off it is not asked at all.
    pub fn poll(&self, plugin: &dyn PluginRun, plugin_id: &str, now_ms: u64) -> Result<(), String> {
        // Settings that cannot be read hold everything: only a switch-off drops work.
        let settings = Settings::read(&self.data_dir)?;
        let Some(on) = settings.on_since_ms.filter(|_| settings.auto) else {
            return self.drop_taken();
        };
        let (tu, cursor) = self.change(|d| {
            if d.since_ms != Some(on) {
                d.since_ms = Some(on);
                d.mark_ms = on;
                d.cursor = Value::Null;
                d.drop_taken();
            }
            Ok((
                d.mark_ms.saturating_sub(OVERLAP_MS).max(on),
                d.cursor.clone(),
            ))
        })?;
        let feed = read_feed(plugin, tu, &cursor)?;

        // Turned off while the plugin read: nothing is taken.
        let mut settings = Settings::read(&self.data_dir)?;
        if !settings.auto || settings.on_since_ms != Some(on) {
            return self.drop_taken();
        }
        if settings.allowed.is_none()
            && let Some(chu) = &feed.chu
        {
            let me = Person {
                id: chu.id.clone(),
                name: chu.ten.clone(),
            };
            let same = chu.id == feed.ai.id;
            settings = Settings::update(&self.data_dir, |s| {
                if s.allowed.is_none() {
                    s.allowed = Some(if same { Vec::new() } else { vec![me] });
                }
            })?;
        }
        let router = Router {
            data_dir: &self.data_dir,
            plugin: plugin_id,
            ai: &feed.ai,
            config: IntakeConfig {
                on_since_ms: Some(on),
                ai_name: feed.ai.ten.clone(),
                allowed_ids: (settings.allowed.iter().flatten())
                    .map(|p| p.id.clone())
                    .collect(),
                commands: settings.commands.clone(),
            },
        };
        let same_account = feed.chu.as_ref().is_some_and(|c| c.id == feed.ai.id);

        let _lock = locked(&outbox_dir(&self.data_dir).join("inbox.lock"))?;
        let mut data = self.load()?;
        let seen = self.seen()?;
        let mut marks = Vec::new();
        let mut items: Vec<(u64, String, Result<Message, Assignment>)> = Vec::new();
        for m in feed.tin {
            items.push((m.luc_ms, m.id.clone(), Ok(m)));
        }
        for a in feed.giao {
            let when = if a.boi_id.is_empty() {
                "?".to_owned()
            } else {
                a.luc_ms.to_string()
            };
            items.push((
                a.luc_ms,
                format!("{GIVEN}{}:{}:{when}", a.nguon, a.don),
                Err(a),
            ));
        }
        items.sort_by_key(|(at, ..)| *at);
        for (at, id, item) in items {
            if at < on || id.is_empty() || seen.has(&id)? {
                continue;
            }
            // Still waiting from a read that was cut off before it could mark it.
            if !data.pending.iter().any(|p| p.id == id) {
                match item {
                    Ok(m) => router.message(&mut data, m),
                    Err(a) => router.assignment(&mut data, id.clone(), a),
                }
            }
            marks.push(id);
        }
        if same_account {
            let id = format!("same-account:{on}");
            if !seen.has(&id)? {
                data.notice(Notice {
                    id: id.clone(),
                    kind: NoticeKind::Problem,
                    who: "Tài khoản AI trùng tài khoản workflow: AI không nhận tin từ chính nó."
                        .into(),
                    code: String::new(),
                    add: None,
                });
                marks.push(id);
            }
        }
        data.cursor = feed.moc;
        if feed.loi.is_empty() {
            data.mark_ms = now_ms;
        } else {
            // Told once for each text; the mark stays, so the next read tries again.
            let why = format!("Đọc Teams chưa trọn: {}", one_line(&feed.loi.join("; ")));
            let id = format!("loi:{on}:{why}");
            if !seen.has(&id)? {
                data.notice(Notice {
                    id,
                    kind: NoticeKind::Problem,
                    who: why,
                    code: String::new(),
                    add: None,
                });
            }
        }
        // First the work, then the marks.
        self.save(&data)?;
        for id in marks {
            seen.first(&id)?;
        }
        Ok(())
    }

    pub fn pending(&self) -> Vec<Delivery> {
        self.peek(|d| d.pending)
    }

    /// What may be delivered at `now_ms`. What the switch or the list no longer lets
    /// through is dropped here.
    pub fn due(&self, now_ms: u64) -> Result<Vec<Delivery>, String> {
        if !self.file().exists() {
            return Ok(Vec::new());
        }
        let settings = Settings::read(&self.data_dir).ok();
        self.change(|d| {
            if let Some(s) = &settings {
                d.pending
                    .retain(|p| p.origin != Origin::Teams || s.auto && s.allows(&p.sender_id));
            }
            Ok((d.pending.iter())
                // While they cannot be read, Teams work waits.
                .filter(|p| p.not_before_ms <= now_ms)
                .filter(|p| settings.is_some() || p.origin != Origin::Teams)
                .cloned()
                .collect())
        })
    }

    /// Puts work in line; the same id twice is once.
    pub fn push(&self, delivery: Delivery) -> Result<(), String> {
        self.change(|d| {
            d.push(delivery);
            Ok(())
        })
    }

    fn edit(&self, id: &str, change: impl FnOnce(&mut Delivery)) -> Result<(), String> {
        self.change(|d| {
            if let Some(p) = d.pending.iter_mut().find(|p| p.id == id) {
                change(p);
            }
            Ok(())
        })
    }

    pub fn start(&self, id: &str) -> Result<(), String> {
        self.edit(id, |p| p.started = true)
    }

    /// Waits until `until_ms`, e.g. for the usage limit to open again.
    pub fn defer(&self, id: &str, until_ms: u64) -> Result<(), String> {
        self.edit(id, |p| {
            p.not_before_ms = until_ms;
            p.started = false;
        })
    }

    pub fn done(&self, id: &str) -> Result<(), String> {
        self.seen()?.first(id)?;
        self.change(|d| {
            d.pending.retain(|p| p.id != id);
            Ok(())
        })
    }

    /// Whether the message `id` has no heart yet. It is written down first: a heart lost when
    /// the app closes is better than a second one.
    pub fn heart_once(&self, id: &str) -> Result<bool, String> {
        self.seen()?.first(&format!("tim:{id}"))
    }

    /// A line for the bell that does not come from a read of Teams.
    pub fn notify(&self, notice: Notice) -> Result<(), String> {
        self.change(|d| {
            d.notice(notice);
            Ok(())
        })
    }

    pub fn notices(&self) -> Vec<Notice> {
        self.peek(|d| d.notices)
    }

    pub fn clear_notices(&self, ids: &[String]) -> Result<(), String> {
        let seen = self.seen()?;
        for id in ids {
            seen.first(id)?;
        }
        self.change(|d| {
            d.notices.retain(|n| !ids.contains(&n.id));
            Ok(())
        })
    }

    pub fn set_code(
        &self,
        order: &OrderRef,
        code: &str,
        level: Option<&str>,
    ) -> Result<(), String> {
        self.change(|d| {
            let known = d.book.entry(order.key()).or_default();
            if !code.is_empty() {
                known.code = code.to_owned();
            }
            if let Some(level) = level {
                known.level = level.to_owned();
            }
            Ok(())
        })
    }

    pub fn replied(&self, order: &OrderRef, at_ms: u64) -> Result<(), String> {
        self.change(|d| {
            let known = d.book.entry(order.key()).or_default();
            known.replied_ms = known.replied_ms.max(at_ms);
            Ok(())
        })
    }

    pub fn book(&self) -> BTreeMap<String, Known> {
        self.peek(|d| d.book)
    }
}
