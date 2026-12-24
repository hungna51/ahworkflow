//! Claude Code as the second engine of the panel (G19 batch 2): finding it, the engine of each
//! turn, the engine of each chat, folders, hot or cold and keeping a chat warm. No drawing here.

use std::collections::{BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ahw_core::ai::keepwarm::{Schedule, schedule};
use ahw_core::ai::models::{ModelDef, ModelKind};
use ahw_core::ai::provider::{Provider, ProviderError, Request, Response};
use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::engines::{self, Engines};
use ahw_core::assistant::pool::ChatState;
use ahw_core::assistant::session::{SessionEvent as E, Sessions};
use ahw_core::claude::warm::{Heat, heat};
use ahw_core::claude::{self, Cli, Engine, Mode, SystemCli};
use ahw_core::donai::order::{OrderRef, chat_of};

use super::picker::Tab;
use super::{Assistant, ORDER_CHAT, coordinator_id, load_settings, lock};
use crate::strings::t;

/// Picker values of Claude Code are "claude:<alias>"; the alias is empty for its own default.
pub const PREFIX: &str = "claude:";
/// (alias, key of its name), until Claude Code told its own list.
pub const MODELS: [(&str, &str); 4] = [
    ("opus", "assistant.cc_opus"),
    ("fable", "assistant.cc_fable"),
    ("sonnet", "assistant.cc_sonnet"),
    ("haiku", "assistant.cc_haiku"),
];
/// (mode, key of its name, key of what it does)
pub const MODES: [(Mode, &str, &str); 4] = [
    (Mode::Ask, "assistant.mode_ask", "assistant.mode_ask_about"),
    (
        Mode::AcceptEdits,
        "assistant.mode_edits",
        "assistant.mode_edits_about",
    ),
    (
        Mode::Plan,
        "assistant.mode_plan",
        "assistant.mode_plan_about",
    ),
    (
        Mode::Auto,
        "assistant.mode_auto",
        "assistant.mode_auto_about",
    ),
];

/// How long the warm thread sleeps between looks.
const WARM_TICK: Duration = Duration::from_secs(30);
/// A failed ping is tried again after this long.
const RETRY_MS: u64 = 60_000;
/// `claude update` runs once in this long.
const UPDATE_EVERY_MS: u64 = 24 * 60 * 60_000;

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The Claude Code alias of a picker value; `None` for an AHW model id.
pub fn alias_of(model: &str) -> Option<&str> {
    model.strip_prefix(PREFIX)
}

pub fn kind_of(model: &str) -> &'static str {
    if alias_of(model).is_some() {
        "claude"
    } else {
        "ahw"
    }
}

/// The name of an engine as the history and the head show it.
pub fn engine_name(engine: &str) -> &'static str {
    if engine == "claude" {
        t("assistant.group_claude")
    } else {
        t("assistant.group_ahw")
    }
}

/// The name of a Claude Code alias.
pub fn alias_name(alias: &str) -> String {
    MODELS
        .iter()
        .find(|(a, _)| *a == alias)
        .map_or_else(|| alias.to_owned(), |(_, k)| t(k).to_owned())
}

/// The engine a chat ran on last; `None` while it has no message.
pub fn engine_of(events: &[E]) -> Option<&'static str> {
    events.iter().find(|e| matches!(e, E::User { .. }))?;
    Some(marker_of(events).unwrap_or("ahw"))
}

fn marker_of(events: &[E]) -> Option<&'static str> {
    events.iter().rev().find_map(|e| match e {
        E::Engine { engine } if engine == "claude" => Some("claude"),
        E::Engine { .. } => Some("ahw"),
        E::ClaudeSession { .. } => Some("claude"),
        _ => None,
    })
}

// ---- is it installed ----------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Ready { program: PathBuf, version: String },
    Old { version: String },
    Missing,
}

pub type Look = Arc<dyn Fn() -> Status + Send + Sync>;
pub type Open = Arc<dyn Fn(PathBuf) -> Arc<dyn Cli> + Send + Sync>;

/// Where Claude Code is. A debug build takes `AHW_FAKE_CLAUDE` instead, for screenshots.
#[cfg(not(test))]
fn program() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(p) = std::env::var_os("AHW_FAKE_CLAUDE") {
        return Some(p.into()).filter(|p: &PathBuf| p.is_file());
    }
    claude::find()
}

#[cfg(not(test))]
pub fn look() -> Status {
    let Some(program) = program() else {
        return Status::Missing;
    };
    match claude::version(&program) {
        Ok(version) if claude::version_ok(&version) => Status::Ready { program, version },
        Ok(version) => Status::Old { version },
        Err(_) => Status::Missing,
    }
}

/// Tests never start a real `claude`: they give their own finder.
#[cfg(test)]
pub fn look() -> Status {
    Status::Missing
}

// ---- state ---------------------------------------------------------------------------------

/// What one turn of a chat needs beyond the settings.
#[derive(Debug, Clone, Default)]
pub struct Turn {
    pub workflow: String,
    /// Folders of the files the message names.
    pub dirs: Vec<PathBuf>,
}

#[derive(Default, Clone)]
struct Kept {
    on: bool,
    /// Order of switching on, for the limit.
    order: u64,
    /// (session, time) of the last ping that worked.
    pinged: Option<(String, u64)>,
    /// The real turn the failures below came after.
    turn_ms: u64,
    errors: u32,
    tried_ms: u64,
    limit: bool,
    /// The chat is of an order that waits for a reply.
    waiting: bool,
    /// Switched off by hand.
    off: bool,
}

/// The session of a chat as its log says.
struct Session {
    id: String,
    cwd: PathBuf,
    at_ms: u64,
    ttl_min: u64,
    /// A summary or a change of engine came after it.
    changed: bool,
    out_of_limit: bool,
}

fn session_of(events: &[E]) -> Option<Session> {
    let (at, mut s) = events.iter().enumerate().rev().find_map(|(i, e)| match e {
        E::ClaudeSession {
            session,
            cwd,
            at_ms,
            ttl_min,
            ..
        } => Some((
            i,
            Session {
                id: session.clone(),
                cwd: cwd.into(),
                at_ms: *at_ms,
                ttl_min: *ttl_min,
                changed: false,
                out_of_limit: false,
            },
        )),
        _ => None,
    })?;
    s.changed = events[at + 1..]
        .iter()
        .any(|e| matches!(e, E::Summary { .. } | E::Engine { .. }));
    let turn = events
        .iter()
        .rposition(|e| matches!(e, E::User { .. }))
        .unwrap_or(0);
    let marker = t("assistant.limit_marker");
    s.out_of_limit = events[turn..]
        .iter()
        .any(|e| matches!(e, E::SystemNote { text } if text.contains(marker)));
    Some(s)
}

/// What the hot or cold mark of a chat shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub engine: &'static str,
    pub heat: Heat,
    pub keep: bool,
}

pub struct Hub {
    look: Mutex<Look>,
    open: Mutex<Open>,
    status: Mutex<Option<Status>>,
    checking: AtomicBool,
    pub(super) turns: Mutex<HashMap<String, Turn>>,
    /// The engine of the last real turn of each chat, as a ping must send it again.
    engines: Mutex<HashMap<String, Engine>>,
    kept: Mutex<HashMap<String, Kept>>,
    order: AtomicU64,
    warming: AtomicBool,
    started_ms: u64,
    /// What the engines offer.
    offers: Mutex<Engines>,
    /// When Claude Code and Antigravity were asked last.
    asked: Mutex<[u64; 2]>,
}

impl Default for Hub {
    fn default() -> Self {
        Self {
            look: Mutex::new(Arc::new(look)),
            open: Mutex::new(Arc::new(|p| Arc::new(SystemCli::new(p)) as Arc<dyn Cli>)),
            status: Mutex::default(),
            checking: AtomicBool::new(false),
            turns: Mutex::default(),
            engines: Mutex::default(),
            kept: Mutex::default(),
            order: AtomicU64::new(0),
            warming: AtomicBool::new(false),
            started_ms: now_ms(),
            offers: Mutex::default(),
            asked: Mutex::default(),
        }
    }
}

impl Hub {
    /// Another finder and process maker, so a test never starts a real program.
    #[cfg(test)]
    pub fn fake(&self, look: Look, open: Open) {
        *lock(&self.look) = look;
        *lock(&self.open) = open;
        *lock(&self.status) = None;
    }

    /// What is known now; `None` before the first check ended.
    pub fn status(&self) -> Option<Status> {
        lock(&self.status).clone()
    }

    /// Checks now, on the caller's thread.
    pub fn check(&self) -> Status {
        let look = Arc::clone(&lock(&self.look));
        let found = look();
        *lock(&self.status) = Some(found.clone());
        found
    }

    fn known(&self) -> Status {
        self.status().unwrap_or_else(|| self.check())
    }

    /// Checks on its own thread, unless a check runs.
    pub fn refresh(self: &Arc<Self>) {
        if self.checking.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = Arc::clone(self);
        thread::spawn(move || {
            me.check();
            me.checking.store(false, Ordering::SeqCst);
        });
    }

    /// Takes what the engines said in an earlier run of the app.
    pub(super) fn load(&self, data_dir: &Path) {
        *lock(&self.offers) = Engines::load(data_dir);
    }

    /// The models and limits as the engines told them last.
    pub fn engines(&self) -> Engines {
        lock(&self.offers).clone()
    }

    fn keep(&self, data_dir: &Path, edit: impl FnOnce(&mut Engines)) {
        let mut offers = lock(&self.offers);
        edit(&mut offers);
        offers.save(data_dir);
    }

    /// Asks the engine of `tab` for its models and limits on a thread, unless it was asked less
    /// than `max_age` ago (at least a minute: one answer takes some seconds).
    pub fn ask(self: &Arc<Self>, data_dir: &Path, tab: Tab, max_age: u64) {
        let at = match tab {
            Tab::Claude => 0,
            Tab::Agy => 1,
            Tab::Api => return,
        };
        let now = now_ms();
        {
            let mut asked = lock(&self.asked);
            if now.saturating_sub(asked[at]) < max_age.max(60_000) {
                return;
            }
            asked[at] = now;
        }
        let (me, data_dir) = (Arc::clone(self), data_dir.to_owned());
        thread::spawn(move || {
            let got = if tab == Tab::Agy {
                engines::ask_agy(now_ms())
            } else {
                let Status::Ready { program, .. } = me.known() else {
                    return;
                };
                let open = Arc::clone(&lock(&me.open));
                claude::ask(open(program), now_ms())
            };
            match got {
                Ok(new) => me.keep(&data_dir, |all| {
                    let old = if tab == Tab::Agy {
                        &mut all.agy
                    } else {
                        &mut all.claude
                    };
                    if !new.models.is_empty() {
                        old.models = new.models;
                    }
                    // The old figures stay, with their time.
                    if !new.limits.is_empty() {
                        old.limits = new.limits;
                        old.at_ms = new.at_ms;
                    }
                }),
                Err(why) => eprintln!("assistant: {why}"),
            }
        });
    }

    /// Updates Claude Code once a day, while the app has no process of it open.
    pub fn update_daily(self: &Arc<Self>, data_dir: &Path) {
        let now = now_ms();
        let due = now.saturating_sub(lock(&self.offers).updated_ms) >= UPDATE_EVERY_MS;
        let Some(Status::Ready { program, .. }) = self.status().filter(|_| due) else {
            return;
        };
        if claude::running() > 0 {
            return;
        }
        self.keep(data_dir, |e| e.updated_ms = now);
        let (me, data_dir) = (Arc::clone(self), data_dir.to_owned());
        thread::spawn(move || {
            let error = claude::update(&program).err();
            me.keep(&data_dir, |e| e.update_error = error);
            me.check();
            // The new version may have new models.
            lock(&me.asked)[0] = 0;
        });
    }

    /// The engine of one turn of chat `chat`, remembered for the warm pings.
    pub(super) fn engine(
        &self,
        data_dir: &Path,
        settings: &AssistantSettings,
        chat: &str,
        alias: &str,
    ) -> Result<Engine, String> {
        let program = match self.known() {
            Status::Ready { program, .. } => program,
            Status::Old { version } => {
                return Err(t("assistant.cc_old").replace("{version}", &version));
            }
            Status::Missing => return Err(t("assistant.cc_missing").to_owned()),
        };
        let turn = lock(&self.turns).get(chat).cloned().unwrap_or_default();
        let mut dirs: Vec<PathBuf> = folders(data_dir, settings, &turn.workflow)
            .into_iter()
            .map(|f| f.path)
            .collect();
        for d in turn.dirs {
            if !dirs.iter().any(|x| d.starts_with(x)) {
                // With no folder chosen the session still runs from the data folder.
                if dirs.is_empty() {
                    dirs.push(data_dir.to_owned());
                }
                dirs.push(d);
            }
        }
        let open = Arc::clone(&lock(&self.open));
        let engine = Engine {
            cli: open(program),
            model: (!alias.is_empty()).then(|| alias.to_owned()),
            effort: Some(settings.effort()),
            mode: settings.claude_mode,
            dirs,
        };
        lock(&self.engines).insert(chat.to_owned(), engine.clone());
        Ok(engine)
    }

    /// The engine of the last real turn of a chat made elsewhere (an order, the
    /// coordinator), so a ping repeats it.
    pub fn record_engine(&self, chat: &str, engine: Engine) {
        lock(&self.engines).insert(chat.to_owned(), engine);
    }

    fn pinged(&self, chat: &str) -> Option<(String, u64)> {
        lock(&self.kept).get(chat).and_then(|k| k.pinged.clone())
    }

    pub fn keeping(&self, chat: &str) -> bool {
        lock(&self.kept).get(chat).is_some_and(|k| k.on)
    }

    /// Whether the chat had a turn of this run of the app, so a ping can repeat it.
    pub fn can_ping(&self, chat: &str) -> bool {
        lock(&self.engines).contains_key(chat)
    }
}

// ---- folders and paths ----------------------------------------------------------------------

/// One folder Claude Code may work in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub path: PathBuf,
    /// The open workflow's: added by the app, not removable.
    pub workflow: bool,
}

/// The open workflow's folder first, then those the user added.
pub fn folders(data_dir: &Path, settings: &AssistantSettings, workflow: &str) -> Vec<Folder> {
    let mut out = Vec::new();
    let plain = !workflow.is_empty() && !workflow.contains(['/', '\\', '.']);
    let dir = data_dir.join("workflows").join(workflow);
    if plain && dir.is_dir() {
        out.push(Folder {
            path: dir,
            workflow: true,
        });
    }
    for d in &settings.claude_dirs {
        let path = PathBuf::from(d);
        if !out.iter().any(|f: &Folder| f.path == path) {
            out.push(Folder {
                path,
                workflow: false,
            });
        }
    }
    out
}

/// A path below the data folder that names a file there.
fn file_below(data_dir: &Path, rel: &str) -> Option<PathBuf> {
    let rel = Path::new(rel);
    let plain = rel.components().all(|c| matches!(c, Component::Normal(_)));
    let full = data_dir.join(rel);
    (plain && full.is_file()).then(|| full.components().collect())
}

fn mention(path: &Path) -> String {
    let text = path.display().to_string();
    if text.contains(char::is_whitespace) {
        format!("@\"{text}\"")
    } else {
        format!("@{text}")
    }
}

/// Claude Code does not run in the data folder, so "@file" and the lines of attached files get
/// the whole path; their folders come back so Claude Code may read them without asking.
pub fn absolute_paths(data_dir: &Path, text: &str) -> (String, Vec<PathBuf>) {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut add = |p: &Path| {
        if let Some(d) = p.parent()
            && !dirs.iter().any(|x| x == d)
        {
            dirs.push(d.to_owned());
        }
    };
    let line = t("assistant.file_line");
    let (before, after) = line.split_once("{path}").unwrap_or((line, ""));
    let mut out = Vec::new();
    for l in text.split('\n') {
        let attached = l
            .strip_prefix(before)
            .and_then(|r| r.strip_suffix(after))
            .and_then(|rel| file_below(data_dir, rel));
        if let Some(full) = attached {
            add(&full);
            out.push(line.replace("{path}", &full.display().to_string()));
            continue;
        }
        let mut done = String::new();
        let mut rest = l;
        while let Some(at) = rest.find('@') {
            done.push_str(&rest[..at]);
            let tail = &rest[at + 1..];
            // A name may hold spaces: the longest text up to a space that is a file.
            let ends = tail
                .char_indices()
                .filter(|(_, c)| c.is_whitespace())
                .map(|(i, _)| i)
                .chain([tail.len()]);
            let found = ends
                .filter_map(|e| file_below(data_dir, &tail[..e]).map(|p| (e, p)))
                .next_back();
            match found {
                Some((end, full)) => {
                    add(&full);
                    done.push_str(&mention(&full));
                    rest = &tail[end..];
                }
                None => {
                    done.push('@');
                    rest = tail;
                }
            }
        }
        done.push_str(rest);
        out.push(done);
    }
    (out.join("\n"), dirs)
}

// ---- the placeholder model ------------------------------------------------------------------

/// Claude Code calls its own model; the agent still wants one, which is never called.
struct NoModel;

impl Provider for NoModel {
    fn complete(&self, _: &Request) -> Result<Response, ProviderError> {
        Err(ProviderError::Invalid(t("assistant.no_model").to_owned()))
    }
}

pub fn placeholder() -> (ModelDef, Arc<dyn Provider>) {
    let def = ModelDef {
        id: "claude".into(),
        name: t("assistant.group_claude").into(),
        kind: ModelKind::OpenAi,
        model_id: String::new(),
        endpoint: String::new(),
        key_env: String::new(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 0,
        max_parallel: 1,
    };
    (def, Arc::new(NoModel))
}

// ---- what the panel asks --------------------------------------------------------------------

impl Assistant {
    fn events(&self, id: &str) -> Vec<E> {
        // The chat of an order lives in a folder of its own.
        let log = match id.strip_prefix(ORDER_CHAT) {
            Some(key) => {
                let Some(order) = OrderRef::from_key(key) else {
                    return Vec::new();
                };
                let Some(chat) = chat_of(&self.data_dir, &order) else {
                    return Vec::new();
                };
                Sessions::new(&order.chat_root(&self.data_dir)).open(&chat)
            }
            None => Sessions::new(&self.data_dir).open(id),
        };
        let lines = log.and_then(|l| l.events()).unwrap_or_default();
        lines.into_iter().map(|l| l.event).collect()
    }

    pub fn claude(&self) -> &Arc<Hub> {
        &self.hub
    }

    /// Opus for someone who has not chosen a model yet, once Claude Code is known to be there.
    pub(super) fn preset(&self) {
        if load_settings(&self.data_dir).model.is_some() {
            return;
        }
        match self.hub.status() {
            None => self.hub.refresh(),
            Some(Status::Ready { .. }) => {
                let _ = self.set_model(&format!("{PREFIX}opus"));
            }
            Some(_) => {}
        }
    }

    pub fn claude_selected(&self) -> bool {
        load_settings(&self.data_dir)
            .model
            .is_some_and(|m| alias_of(&m).is_some())
    }

    /// The engine chat `id` ran on last; `None` while it has no message.
    pub fn chat_engine(&self, id: &str) -> Option<&'static str> {
        engine_of(&self.events(id))
    }

    /// The model picker value that sending in chat `id` would change its engine to, if the
    /// chosen model is of another engine than the chat.
    pub fn needs_switch(&self, id: &str) -> Option<String> {
        if coordinator_id(&self.data_dir).as_deref() == Some(id) {
            return None;
        }
        let model = load_settings(&self.data_dir)
            .model
            .filter(|m| !m.is_empty())?;
        let engine = self.chat_engine(id)?;
        (engine != kind_of(&model)).then_some(model)
    }

    /// Marks an empty chat with the engine its first message goes to.
    pub(super) fn mark_engine(&self, id: &str, engine: &str) -> Result<(), String> {
        let events = self.events(id);
        if engine_of(&events).is_some() {
            return Ok(());
        }
        let marker = marker_of(&events);
        if marker == Some(engine) || (marker.is_none() && engine == "ahw") {
            return Ok(());
        }
        let log = Sessions::new(&self.data_dir)
            .open(id)
            .map_err(|e| e.to_string())?;
        log.append(&E::Engine {
            engine: engine.to_owned(),
        })
        .map_err(|e| e.to_string())
    }

    /// The yes of the box: the chat goes over with a summary and the picker to `model`.
    pub fn switch(&self, id: &str, model: &str) -> Result<(), String> {
        if self.pool.active().iter().any(|(c, _)| c == id) {
            return Err(t("assistant.busy").to_owned());
        }
        let log = Sessions::new(&self.data_dir)
            .with_redactor(self.redactor())
            .open(id)
            .map_err(|e| e.to_string())?;
        claude::switch_engine(&log, kind_of(model)).map_err(|e| e.to_string())?;
        self.set_model(model)
    }

    pub fn set_mode(&self, mode: Mode) -> Result<(), String> {
        self.change(|s| s.claude_mode = mode)
    }

    pub fn set_effort(&self, effort: &str) -> Result<(), String> {
        self.change(|s| s.claude_effort = (!effort.is_empty()).then(|| effort.to_owned()))
    }

    pub fn add_folder(&self, dir: &Path) -> Result<(), String> {
        let dir = dir.display().to_string();
        self.change(|s| {
            if !s.claude_dirs.contains(&dir) {
                s.claude_dirs.push(dir);
            }
        })
    }

    pub fn drop_folder(&self, dir: &Path) -> Result<(), String> {
        self.change(|s| s.claude_dirs.retain(|d| Path::new(d) != dir))
    }

    fn change(&self, edit: impl FnOnce(&mut AssistantSettings)) -> Result<(), String> {
        let mut s = AssistantSettings::load(&self.data_dir).map_err(|e| e.to_string())?;
        edit(&mut s);
        s.save(&self.data_dir).map_err(|e| e.to_string())
    }

    /// Hot or cold at `now`, counting the pings that worked. `None` for a chat of an AHW model.
    pub fn heat_at(&self, id: &str, now: u64) -> Option<Mark> {
        let mut events = self.events(id);
        let engine = engine_of(&events)?;
        let keep = self.hub.keeping(id);
        if engine != "claude" {
            return Some(Mark {
                engine,
                heat: Heat::None,
                keep,
            });
        }
        if let Some((session, at)) = self.hub.pinged(id) {
            for e in events.iter_mut() {
                if let E::ClaudeSession {
                    session: s, at_ms, ..
                } = e
                    && *s == session
                {
                    *at_ms = (*at_ms).max(at);
                }
            }
        }
        let chosen = load_settings(&self.data_dir).model.unwrap_or_default();
        let recorded = events.iter().rev().find_map(|e| match e {
            E::ClaudeSession { model, .. } => Some(model.clone()),
            _ => None,
        });
        let model = match alias_of(&chosen) {
            Some(alias) => alias.to_owned(),
            None => recorded.unwrap_or_default(),
        };
        let model = (!model.is_empty()).then_some(model.as_str());
        Some(Mark {
            engine,
            heat: heat(&events, model, now),
            keep,
        })
    }

    /// The "Giữ ấm chat này" switch.
    pub fn set_keep(&self, id: &str, on: bool) -> Result<(), String> {
        let max = load_settings(&self.data_dir).warm_max;
        let mut kept = lock(&self.hub.kept);
        if on {
            let others = kept.iter().filter(|(c, k)| k.on && *c != id).count();
            if others >= max as usize {
                return Err(t("assistant.warm_full").replace("{max}", &max.to_string()));
            }
        }
        let k = kept.entry(id.to_owned()).or_default();
        k.on = on;
        k.off = !on;
        k.order = self.hub.order.fetch_add(1, Ordering::SeqCst);
        k.errors = 0;
        k.tried_ms = 0;
        Ok(())
    }

    /// Keeps the chats of the orders that wait for a reply warm, within the limit of the
    /// panel's chats (item 65). One that stops waiting goes cold, however it was switched on;
    /// one switched off by hand stays off while it waits.
    pub fn sync_order_warm(&self, orders: &BTreeSet<String>) {
        let max = load_settings(&self.data_dir).warm_max as usize;
        let wanted: BTreeSet<String> = (orders.iter())
            .map(|key| format!("{ORDER_CHAT}{key}"))
            .collect();
        let mut kept = lock(&self.hub.kept);
        for (id, k) in kept.iter_mut() {
            if k.waiting && !wanted.contains(id) {
                (k.on, k.waiting, k.off) = (false, false, false);
            }
        }
        for id in wanted {
            let others = kept.values().filter(|k| k.on).count();
            let k = kept.entry(id).or_default();
            k.waiting = true;
            // With every place taken it is tried again at the next look.
            if !k.on && !k.off && others < max {
                k.on = true;
                k.order = self.hub.order.fetch_add(1, Ordering::SeqCst);
                k.errors = 0;
                k.tried_ms = 0;
            }
        }
    }

    /// One look of the warm keeping at `now`: pings the kept chats that are due. Writes
    /// nothing into any chat.
    pub fn warm_tick(&self, now: u64) {
        let settings = load_settings(&self.data_dir);
        let mut chats: Vec<(String, Kept)> = lock(&self.hub.kept)
            .iter()
            .filter(|(_, k)| k.on)
            .map(|(c, k)| (c.clone(), k.clone()))
            .collect();
        chats.sort_by_key(|(_, k)| k.order);
        let mut live = 0;
        for (chat, mut k) in chats {
            let Some(s) = session_of(&self.events(&chat)) else {
                continue;
            };
            // A new real turn starts over.
            if s.at_ms != k.turn_ms {
                k.turn_ms = s.at_ms;
                k.errors = 0;
                k.limit = false;
                k.tried_ms = 0;
            }
            k.limit |= s.out_of_limit;
            let ping_ms = k
                .pinged
                .as_ref()
                .filter(|(id, _)| *id == s.id)
                .map_or(0, |(_, at)| *at);
            let engine = lock(&self.hub.engines).get(&chat).cloned();
            let due = schedule(
                now,
                s.at_ms.max(ping_ms),
                s.at_ms,
                s.ttl_min,
                settings.warm_hours,
                k.errors,
            );
            let stopped = s.changed || k.limit || matches!(due, Schedule::Stop(_));
            if !stopped {
                live += 1;
            }
            let running =
                (self.pool.active().iter()).any(|(c, st)| *c == chat && *st != ChatState::Idle);
            // Only after a real turn of this run: a ping repeats its tools and system note.
            if !stopped
                && live <= settings.warm_max
                && due == Schedule::Ping
                && !running
                && s.at_ms >= self.hub.started_ms
                && now.saturating_sub(k.tried_ms) >= RETRY_MS
                && let Some(engine) = engine
            {
                k.tried_ms = now;
                match engine.ping(&s.id, &s.cwd) {
                    Ok(_) => {
                        k.errors = 0;
                        k.pinged = Some((s.id.clone(), now));
                    }
                    Err(why) => {
                        k.errors += 1;
                        k.limit |= why.to_lowercase().contains("limit");
                    }
                }
            }
            if let Some(mine) = lock(&self.hub.kept).get_mut(&chat) {
                let now = mine.clone();
                *mine = Kept {
                    on: now.on,
                    order: now.order,
                    waiting: now.waiting,
                    off: now.off,
                    ..k
                };
            }
        }
    }

    /// Starts the warm thread once; it ends with the assistant (or the app).
    pub fn start_warmer(self: &Arc<Self>) {
        if self.hub.warming.swap(true, Ordering::SeqCst) {
            return;
        }
        let weak = Arc::downgrade(self);
        thread::spawn(move || {
            loop {
                thread::sleep(WARM_TICK);
                let Some(me) = weak.upgrade() else { return };
                me.warm_tick(now_ms());
            }
        });
    }
}
