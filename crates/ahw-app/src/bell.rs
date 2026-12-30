//! The notification bell (G2 V33): one row each time a block pauses on an error and one per
//! plugin that failed to load. Kept in memory only; a block's error state stays on disk.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use ahw_core::donai::inbox::{Notice, NoticeKind};
use ahw_core::engine;
use ahw_core::events::{self, Event, EventKind};
use ahw_core::quy_trinh::dieu_kien::{Fire, Why};
use dioxus::prelude::*;
use serde_json::{Value, json};

use crate::state::close_on_escape;
use crate::status::clock_in;
use crate::strings::t;

/// Rows kept; a new row past this pushes the oldest out.
pub const ROWS: usize = 100;
/// Notifications older than 7 days are pruned when loading or saving.
pub const MAX_AGE_MS: u64 = 7 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Folder and name of the workflow; `None` for a plugin that failed to load.
    pub workflow: Option<(PathBuf, String)>,
    pub block: String,
    pub reason: String,
    pub time_ms: u64,
    pub read: bool,
    /// The job the row is about; empty for a plugin error.
    pub job: String,
    /// A job waiting for approval (as against a block paused on an error).
    pub awaiting: bool,
    /// Optional heading for plugin notifications (avoids showing "Plugin không nạp được").
    pub title: Option<String>,
    /// Optional `(source, id, code)` link to open an order detail window on click.
    pub order: Option<(String, String, String)>,
    /// Whether this notification is an `@tag` / mention notice.
    pub tagged: bool,
    /// (Teams user id, name) of someone the row offers to put on the list of the AI.
    pub add: Option<(String, String)>,
    /// The session of a process a click opens, once (G20).
    pub fire: Option<Fire>,
    /// A click opens the lessons that wait for the user (G31).
    pub lessons: bool,
    /// What the watchdog found (G32): the key of the order a click opens, and the turn the button
    /// stops until it was pressed.
    pub watch: Option<(String, Option<usize>)>,
}

/// Shared bell handle in Dioxus context so tabs can push notifications with order links.
#[derive(Clone, Copy)]
pub struct BellHandle(pub Signal<Bell>);

/// Template `OrderOpen` supplied by the Orders tab so clicking a bell row can open the order.
#[derive(Clone, Copy)]
pub struct OrderTemplate(pub Signal<Option<crate::order_window::OrderOpen>>);

impl Row {
    /// The row for a `BlockPaused`, `AwaitingApproval`, or `PluginNotify` event of `workflow`; other events give none.
    pub fn paused(ev: &Event, workflow: Option<(PathBuf, String)>) -> Option<Self> {
        let (error, awaiting, title) = match &ev.kind {
            EventKind::BlockPaused { error } => (error.clone(), false, None),
            EventKind::AwaitingApproval { prompt } => (waiting_text(prompt), true, None),
            EventKind::PluginNotify { plugin, message } => {
                let heading = if plugin == "teams" {
                    "Thông báo Teams".to_owned()
                } else {
                    format!("Thông báo · {plugin}")
                };
                (message.clone(), false, Some(heading))
            }
            _ => return None,
        };
        Some(Self {
            workflow,
            block: ev.block.clone(),
            reason: error,
            time_ms: ev.time_ms,
            read: false,
            job: ev.job.clone(),
            awaiting,
            title,
            order: None,
            tagged: false,
            add: None,
            fire: None,
            lessons: false,
            watch: None,
        })
    }

    /// A notification row from a plugin with an optional order window link.
    pub fn plugin_notify(
        plugin: &str,
        message: String,
        order: Option<(String, String, String)>,
        time_ms: u64,
    ) -> Self {
        let heading = if plugin == "teams" {
            "Thông báo Teams".to_owned()
        } else {
            format!("Thông báo · {plugin}")
        };
        let tagged = message.contains("đã tag ");
        Self {
            workflow: None,
            block: String::new(),
            reason: message,
            time_ms,
            read: false,
            job: String::new(),
            awaiting: false,
            title: Some(heading),
            order,
            tagged,
            add: None,
            fire: None,
            lessons: false,
            watch: None,
        }
    }

    /// A line of the intake of orders (G19 spec 41).
    pub fn intake(notice: &Notice, time_ms: u64) -> Self {
        let fill = |key: &'static str| {
            t(key)
                .replace("{who}", &notice.who)
                .replace("{code}", &notice.code)
        };
        let (title, reason) = match notice.kind {
            NoticeKind::Stranger => (
                // An assignment has an id of its own kind.
                fill(if notice.id.starts_with("giao:") {
                    "donai.bell_assign"
                } else {
                    "donai.bell_tag"
                }),
                t("donai.bell_stranger").to_owned(),
            ),
            NoticeKind::UnknownAssigner => (
                fill("donai.bell_unknown_title"),
                t("donai.bell_unknown").to_owned(),
            ),
            NoticeKind::Problem => (t("donai.bell_problem").to_owned(), notice.who.clone()),
        };
        Self {
            title: Some(title),
            add: notice.add.as_ref().map(|p| (p.id.clone(), p.name.clone())),
            ..Self::plugin_error(reason, time_ms)
        }
    }

    /// What a rule of a process says (G20).
    pub fn ring(ring: crate::quy_trinh::chay::Ring, time_ms: u64) -> Self {
        Self {
            title: Some(ring.title),
            fire: ring.fire,
            ..Self::plugin_error(ring.words, time_ms)
        }
    }

    /// Lessons wait for the user (G31).
    pub fn lessons(n: usize, time_ms: u64) -> Self {
        Self {
            title: Some(t("lesson.bell_title").to_owned()),
            lessons: true,
            ..Self::plugin_error(t("lesson.bell").replace("{n}", &n.to_string()), time_ms)
        }
    }

    /// A long turn that looks wrong (G32 item 24).
    pub fn watch(alarm: &crate::order_ai::hub::Alarm, time_ms: u64) -> Self {
        let words = t("watch.bell")
            .replace("{code}", &alarm.code)
            .replace("{words}", &alarm.found.words);
        Self {
            title: Some(t("watch.title").to_owned()),
            watch: Some((alarm.key.clone(), Some(alarm.turn))),
            ..Self::plugin_error(words, time_ms)
        }
    }

    /// A plain message that points at no workflow (a plugin error, a new version).
    pub fn info(message: String, time_ms: u64) -> Self {
        Self::plugin_error(message, time_ms)
    }

    pub fn plugin_error(message: String, time_ms: u64) -> Self {
        Self {
            workflow: None,
            block: String::new(),
            reason: message,
            time_ms,
            read: false,
            job: String::new(),
            awaiting: false,
            title: None,
            order: None,
            tagged: false,
            add: None,
            fire: None,
            lessons: false,
            watch: None,
        }
    }

    /// Whether this row represents a `@tag` / mention notification.
    pub fn is_tag(&self) -> bool {
        self.tagged || self.reason.contains("đã tag ")
    }

    /// Heading shown in the bell list and corner toast.
    pub fn heading(&self) -> String {
        if let Some(h) = &self.title {
            h.clone()
        } else if let Some((_, wf)) = &self.workflow {
            format!("{wf} · {}", self.block)
        } else {
            t("bell.plugin_error").to_owned()
        }
    }
}

fn waiting_text(prompt: &str) -> String {
    format!("{} {prompt}", t("approval.label"))
}

/// The rows, newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bell {
    pub rows: VecDeque<Row>,
}

fn row_to_json(r: &Row) -> Value {
    json!({
        "workflow": r.workflow.as_ref().map(|(d, n)| json!([d.to_string_lossy(), n])),
        "block": r.block,
        "reason": r.reason,
        "time_ms": r.time_ms,
        "read": r.read,
        "job": r.job,
        "awaiting": r.awaiting,
        "title": r.title,
        "order": r.order.as_ref().map(|(s, id, c)| json!([s, id, c])),
        "tagged": r.tagged,
        "add": r.add.as_ref().map(|(id, name)| json!([id, name])),
        "fire": r.fire,
        "lessons": r.lessons,
        "watch": r.watch,
    })
}

fn row_from_json(v: &Value) -> Option<Row> {
    let o = v.as_object()?;
    let str_of = |k: &str| {
        o.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let workflow = o.get("workflow").and_then(Value::as_array).and_then(|a| {
        Some((
            PathBuf::from(a.first()?.as_str()?),
            a.get(1)?.as_str()?.to_owned(),
        ))
    });
    let order = o.get("order").and_then(Value::as_array).and_then(|a| {
        Some((
            a.first()?.as_str()?.to_owned(),
            a.get(1)?.as_str()?.to_owned(),
            a.get(2)?.as_str()?.to_owned(),
        ))
    });
    let add = o.get("add").and_then(Value::as_array).and_then(|a| {
        Some((
            a.first()?.as_str()?.to_owned(),
            a.get(1)?.as_str()?.to_owned(),
        ))
    });
    Some(Row {
        add,
        fire: (o.get("fire")).and_then(|f| serde_json::from_value(f.clone()).ok()),
        lessons: o.get("lessons").and_then(Value::as_bool).unwrap_or(false),
        watch: (o.get("watch")).and_then(|w| serde_json::from_value(w.clone()).ok()?),
        workflow,
        block: str_of("block"),
        reason: str_of("reason"),
        time_ms: o.get("time_ms").and_then(Value::as_u64).unwrap_or(0),
        read: o.get("read").and_then(Value::as_bool).unwrap_or(false),
        job: str_of("job"),
        awaiting: o.get("awaiting").and_then(Value::as_bool).unwrap_or(false),
        title: o.get("title").and_then(Value::as_str).map(str::to_owned),
        order,
        tagged: o.get("tagged").and_then(Value::as_bool).unwrap_or(false),
    })
}

impl Bell {
    pub fn push(&mut self, row: Row) {
        self.rows.push_front(row);
        self.rows.truncate(ROWS);
    }

    /// Drops rows older than 7 days (`MAX_AGE_MS`) and keeps at most `ROWS`.
    pub fn prune_old(&mut self, now_ms: u64) {
        self.rows
            .retain(|r| now_ms.saturating_sub(r.time_ms) <= MAX_AGE_MS);
        self.rows.truncate(ROWS);
    }

    /// Loads saved notifications from `path`, discarding entries older than 7 days.
    pub fn load_file(path: &Path, now_ms: u64) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(v) = serde_json::from_str::<Value>(&raw) else {
            return Self::default();
        };
        let rows = v
            .get("rows")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(row_from_json)
            .collect();
        let mut bell = Self { rows };
        bell.prune_old(now_ms);
        bell
    }

    /// Saves notifications to `path` (pruning entries older than 7 days first) using atomic replace.
    pub fn save_file(&self, path: &Path, now_ms: u64) {
        let mut copy = self.clone();
        copy.prune_old(now_ms);
        let payload = json!({
            "rows": copy.rows.iter().map(row_to_json).collect::<Vec<_>>()
        });
        let Ok(json) = serde_json::to_string(&payload) else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }

    /// One unread row for each job found waiting for approval in `workflows` (folder and name),
    /// oldest first so the newest ends on top. A killed app leaves its waiting jobs on disk and
    /// emits nothing when they are found again, so this is how the bell remembers them (G3 Q9).
    /// A workflow that cannot be read adds nothing; a job already in the bell is not added twice.
    pub fn remind_waiting(&mut self, workflows: &[(PathBuf, String)]) {
        let mut found: Vec<(u64, Row)> = Vec::new();
        for (dir, name) in workflows {
            for p in engine::pending_in(dir).unwrap_or_default() {
                let row = Row {
                    workflow: Some((dir.clone(), name.clone())),
                    block: p.block,
                    reason: waiting_text(&p.prompt),
                    time_ms: p.since_ms,
                    read: false,
                    job: p.job,
                    awaiting: true,
                    title: None,
                    order: None,
                    tagged: false,
                    add: None,
                    fire: None,
                    lessons: false,
                    watch: None,
                };
                found.push((p.since_ms, row));
            }
        }
        found.sort_by_key(|(since, _)| *since);
        for (_, row) in found {
            let twice = self.rows.iter().any(|r| {
                r.awaiting && r.job == row.job && r.block == row.block && r.workflow == row.workflow
            });
            if !twice {
                self.push(row);
            }
        }
    }

    pub fn unread(&self) -> usize {
        self.rows.iter().filter(|r| !r.read).count()
    }

    /// Marks row `i` read and returns its order link `(source, id, code)` if it points to an order.
    pub fn open_order(&mut self, i: usize) -> Option<(String, String, String)> {
        let row = self.rows.get_mut(i)?;
        row.read = true;
        row.order.clone()
    }

    /// Whether row `i` opens the lessons; it is read then.
    pub fn open_lessons(&mut self, i: usize) -> bool {
        let row = self.rows.get_mut(i).filter(|r| r.lessons);
        row.map(|r| r.read = true).is_some()
    }

    /// The key of the order whose AI tab row `i` of the watchdog opens; it is read then.
    pub fn open_watch(&mut self, i: usize) -> Option<String> {
        let row = self.rows.get_mut(i)?;
        let (key, _) = row.watch.clone()?;
        row.read = true;
        Some(key)
    }

    /// The order and the turn the button of row `i` stops.
    pub fn stop_of(&self, i: usize) -> Option<(String, usize)> {
        let (key, turn) = self.rows.get(i)?.watch.clone()?;
        Some((key, turn?))
    }

    /// The button of row `i` was pressed: it goes, and `said` tells what came of it.
    pub fn stopped(&mut self, i: usize, said: &str) {
        let Some(row) = self.rows.get_mut(i) else {
            return;
        };
        if let Some((_, turn)) = &mut row.watch {
            *turn = None;
        }
        row.read = true;
        row.reason = format!("{} {said}", row.reason);
    }

    /// Marks row `i` read and takes the session it opens. Once one process has an order, the
    /// others that asked for it open nothing any more.
    pub fn take_fire(&mut self, i: usize) -> Option<Fire> {
        let row = self.rows.get_mut(i)?;
        let fire = row.fire.take()?;
        row.read = true;
        if fire.why == Why::Both {
            for r in &mut self.rows {
                let other = r.fire.as_ref();
                if other.is_some_and(|o| o.why == Why::Both && o.orders == fire.orders) {
                    r.fire = None;
                    r.read = true;
                }
            }
        }
        Some(fire)
    }

    /// The match with this id is not to be run: its rows are read and open nothing. Unlike
    /// [`Self::take_fire`], the other processes that ask for the order keep theirs.
    pub fn drop_fire(&mut self, id: &str) -> bool {
        let mut found = false;
        for row in &mut self.rows {
            if row.fire.as_ref().is_some_and(|f| f.id == id) {
                row.fire = None;
                row.read = true;
                found = true;
            }
        }
        found
    }

    /// Marks row `i` read and returns the workflow folder and block it points at.
    pub fn open(&mut self, i: usize) -> Option<(PathBuf, String)> {
        let row = self.rows.get_mut(i)?;
        row.read = true;
        let (dir, _) = row.workflow.as_ref()?;
        Some((dir.clone(), row.block.clone()))
    }

    /// The person of row `i` was put on the list: the button goes.
    pub fn added(&mut self, i: usize) -> Option<(String, String)> {
        let row = self.rows.get_mut(i)?;
        let person = row.add.take()?;
        row.read = true;
        row.reason = t("donai.bell_added").to_owned();
        Some(person)
    }

    pub fn read_all(&mut self) {
        for r in &mut self.rows {
            r.read = true;
        }
    }
}

/// The folder among `dirs` whose job log holds `ev`: engine events do not name their workflow,
/// but each one is logged to its workflow's folder before it is sent.
/// Only `BlockPaused` and `AwaitingApproval` make a row, so any other event returns `None`
/// without reading a log.
pub fn workflow_of(dirs: &[PathBuf], ev: &Event) -> Option<PathBuf> {
    if !matches!(
        ev.kind,
        EventKind::BlockPaused { .. }
            | EventKind::AwaitingApproval { .. }
            | EventKind::PluginNotify { .. }
    ) {
        return None;
    }
    dirs.iter()
        .find(|d| events::read(d, &ev.job).is_ok_and(|log| log.iter().rev().any(|e| e == ev)))
        .cloned()
}

/// A block of a workflow to select once its canvas is shown, set by a bell row.
#[derive(Clone, Copy)]
pub struct Focus(pub Signal<Option<(PathBuf, String)>>);

/// Takes the block waiting in `focus` when it belongs to the workflow in `dir`.
pub fn focus_for(focus: &mut Option<(PathBuf, String)>, dir: &Path) -> Option<String> {
    if focus.as_ref()?.0 != dir {
        return None;
    }
    focus.take().map(|(_, block)| block)
}

// Lucian UX/UI Prompt #074 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#074
/// Escapes XML special characters for Windows toast templates.
pub fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Shows a native Windows corner toast notification (non-blocking, best-effort).
#[cfg(target_os = "windows")]
pub fn show_os_toast(title: &str, body: &str) {
    let title = xml_escape(title);
    let body = xml_escape(body);
    let script = format!(
        "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null; \
         [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] > $null; \
         $xml = New-Object Windows.Data.Xml.Dom.XmlDocument; \
         $xml.LoadXml('<toast><visual><binding template=\"ToastText02\"><text id=\"1\">{title}</text><text id=\"2\">{body}</text></binding></visual></toast>'); \
         $toast = [Windows.UI.Notifications.ToastNotification]::new($xml); \
         [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('AHWorkflow').Show($toast)"
    );
    let _ = std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &script,
            ])
            .creation_flags(0x0800_0000)
            .status();
    });
}

#[cfg(not(target_os = "windows"))]
pub fn show_os_toast(_title: &str, _body: &str) {}

/// One popup card in the bottom-right corner toast stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastItem {
    pub id: u64,
    pub row: Row,
}

/// Bottom-right corner push notification stack.
#[component]
pub fn BellToasts(
    items: Vec<ToastItem>,
    on_open: EventHandler<ToastItem>,
    on_dismiss: EventHandler<u64>,
) -> Element {
    if items.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { class: "ahw-toasts", role: "status", "aria-live": "polite", "data-role": "bell-toasts",
            for item in items {
                {
                    let dot_cls = if item.row.is_tag() {
                        "ahw-toast-dot is-tag"
                    } else if item.row.title.is_none() && !item.row.awaiting {
                        "ahw-toast-dot is-err"
                    } else {
                        "ahw-toast-dot"
                    };
                    let id = item.id;
                    let open_item = item.clone();
                    let heading = item.row.heading();
                    let is_tag = item.row.is_tag();
                    let reason = item.row.reason.clone();
                    rsx! {
                        div { key: "{id}", class: "ahw-toast", "data-role": "bell-toast",
                            if is_tag {
                                svg {
                                    width: "15",
                                    height: "15",
                                    view_box: "0 0 24 24",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "2",
                                    stroke_linecap: "round",
                                    stroke_linejoin: "round",
                                    style: "flex-shrink: 0; margin-top: 2px; color: #f59e0b;",
                                    "aria-hidden": "true",
                                    "data-role": "toast-icon-tag",
                                    circle { cx: "12", cy: "12", r: "4" }
                                    path { d: "M16 8v5a3 3 0 0 0 6 0v-1a10 10 0 1 0-4 8" }
                                }
                            } else {
                                span { class: dot_cls, "aria-hidden": "true" }
                            }
                            button {
                                class: "ahw-toast-body",
                                r#type: "button",
                                onclick: move |_| on_open.call(open_item.clone()),
                                div { class: "ahw-toast-title",
                                    span { class: "truncate", "{heading}" }
                                    if is_tag {
                                        span { class: "ahw-toast-tag", "Tag" }
                                    }
                                }
                                div { class: "ahw-toast-msg", "{reason}" }
                            }
                            button {
                                class: "ahw-toast-x",
                                r#type: "button",
                                title: "Đóng thông báo",
                                "aria-label": "Đóng thông báo",
                                onclick: move |_| on_dismiss.call(id),
                                "×"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A chat of the assistant that waits for the user (G19): a line on top of the bell's list
/// while the panel is hidden. Never saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssistantWaiting {
    pub chat: String,
    pub what: String,
}

/// The bell button in the title bar, its unread count and the list it opens.
#[component]
pub fn BellMenu(
    #[props(default)] bell: Bell,
    on_open: Option<EventHandler<usize>>,
    on_read_all: Option<EventHandler<()>>,
    /// The "add to the list" button of row `i`.
    on_add: Option<EventHandler<usize>>,
    /// The "stop the session" button of row `i`.
    on_stop: Option<EventHandler<usize>>,
    #[props(default)] waiting: Vec<AssistantWaiting>,
    /// The chat of the clicked waiting line.
    on_waiting: Option<EventHandler<String>>,
    /// Whether the list starts open.
    #[props(default)]
    expanded: bool,
) -> Element {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum BellFilter {
        All,
        Unread,
        Tag,
    }
    let zone = crate::display::use_display();
    let mut shown = use_signal(|| expanded);
    let mut filter = use_signal(|| BellFilter::All);
    let waits = waiting.len();
    let mut prev_unread = use_signal(|| bell.unread() + waits);
    let mut ringing = use_signal(|| false);
    let mut popping = use_signal(|| false);
    close_on_escape(shown);
    let unread = bell.unread() + waits;
    if unread > *prev_unread.peek() {
        ringing.set(true);
        popping.set(true);
    }
    if unread != *prev_unread.peek() {
        prev_unread.set(unread);
    }
    let visible: Vec<(usize, &Row)> = bell
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| match filter() {
            BellFilter::All => true,
            BellFilter::Unread => !r.read,
            BellFilter::Tag => r.is_tag(),
        })
        .collect();
    rsx! {
        div { class: "relative",
            button {
                class: if ringing() { "u074-bell ring" } else { "u074-bell" },
                r#type: "button",
                title: t("bell.label"),
                "aria-label": if unread > 0 { format!("{}, {unread} {}", t("bell.label"), t("bell.unread")) } else { t("bell.label").to_owned() },
                "aria-expanded": "{shown}",
                "data-role": "bell",
                onclick: move |_| shown.toggle(),
                onanimationend: move |_| ringing.set(false),
                svg {
                    width: "18",
                    height: "18",
                    view_box: "0 0 24 24",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "2",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    "aria-hidden": "true",
                    path { d: "M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9" }
                    path { d: "M10.3 21a1.94 1.94 0 0 0 3.4 0" }
                }
                if unread > 0 {
                    span {
                        class: if popping() { "u074-badge pop" } else { "u074-badge" },
                        "data-role": "bell-unread",
                        "aria-label": "{unread} {t(\"bell.unread\")}",
                        onanimationend: move |_| popping.set(false),
                        "{unread}"
                    }
                }
            }
            if shown() {
                div {
                    class: "u074-pan",
                    role: "dialog",
                    "aria-label": t("bell.label"),
                    "data-role": "bell-list",
                    div { class: "u074-ph",
                        div { class: "flex items-center gap-1", role: "tablist", "aria-label": t("bell.tabs_label"),
                            button {
                                class: "u074-tab",
                                r#type: "button",
                                role: "tab",
                                "aria-selected": "{filter() == BellFilter::All}",
                                "data-role": "bell-tab-all",
                                onclick: move |_| filter.set(BellFilter::All),
                                {t("bell.tab_all")}
                            }
                            button {
                                class: "u074-tab",
                                r#type: "button",
                                role: "tab",
                                "aria-selected": "{filter() == BellFilter::Unread}",
                                "data-role": "bell-tab-unread",
                                onclick: move |_| filter.set(BellFilter::Unread),
                                {t("bell.tab_unread")}
                            }
                            button {
                                class: "u074-tab",
                                r#type: "button",
                                role: "tab",
                                "aria-selected": "{filter() == BellFilter::Tag}",
                                "data-role": "bell-tab-tag",
                                onclick: move |_| filter.set(BellFilter::Tag),
                                "Tag"
                            }
                        }
                        button {
                            class: "u074-all",
                            r#type: "button",
                            "data-role": "bell-read-all",
                            disabled: bell.unread() == 0,
                            onclick: move |_| if let Some(h) = on_read_all { h.call(()) },
                            {t("bell.read_all")}
                        }
                    }
                    if filter() != BellFilter::Tag {
                        for w in waiting.iter().cloned() {
                            button {
                                key: "{w.chat}",
                                class: "block w-full px-3 py-2 text-left hover:bg-[var(--hover-bg)]",
                                r#type: "button",
                                "data-role": "bell-assistant",
                                onclick: move |_| {
                                    shown.set(false);
                                    if let Some(h) = on_waiting {
                                        h.call(w.chat.clone());
                                    }
                                },
                                strong { class: "block text-sm", {t("assistant.wait_title")} }
                                span { class: "block break-words text-xs text-[var(--text-muted)]", {w.what.clone()} }
                            }
                        }
                    }
                    if visible.is_empty() && (waits == 0 || filter() == BellFilter::Tag) {
                        p { class: "px-3 py-4 text-center text-xs text-[var(--text-muted)]", "data-role": "bell-empty", {t("bell.empty")} }
                    }
                    ul { class: "u074-list", "aria-live": "polite",
                        for (i, r) in visible {
                            li { key: "{i}",
                                button {
                                    class: if r.read { "u074-row read" } else { "u074-row" },
                                    r#type: "button",
                                    "data-role": "bell-row",
                                    "data-read": "{r.read}",
                                    onclick: move |_| {
                                        shown.set(false);
                                        if let Some(h) = on_open {
                                            h.call(i);
                                        }
                                    },
                                    span {
                                        class: "u074-av",
                                        style: if r.awaiting {
                                            "--u074-tone: var(--warn)"
                                        } else if r.is_tag() {
                                            "--u074-tone: #f59e0b"
                                        } else if r.title.is_some() {
                                            "--u074-tone: var(--accent-c)"
                                        } else {
                                            "--u074-tone: var(--err)"
                                        },
                                        "aria-hidden": "true",
                                        if r.awaiting {
                                            svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", stroke_linejoin: "round",
                                                circle { cx: "12", cy: "12", r: "9" }
                                                path { d: "M12 7v5l3 2" }
                                            }
                                            em { "?" }
                                        } else if r.is_tag() {
                                            svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", stroke_linejoin: "round", "data-role": "bell-icon-tag",
                                                circle { cx: "12", cy: "12", r: "4" }
                                                path { d: "M16 8v5a3 3 0 0 0 6 0v-1a10 10 0 1 0-4 8" }
                                            }
                                        } else if r.title.is_some() {
                                            svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", stroke_linejoin: "round",
                                                path { d: "M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" }
                                            }
                                        } else {
                                            svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", stroke_linejoin: "round",
                                                circle { cx: "12", cy: "12", r: "9" }
                                                path { d: "M12 8v5" }
                                                path { d: "M12 16h.01" }
                                            }
                                            em { "!" }
                                        }
                                    }
                                    span { class: "u074-tx",
                                        b {
                                            match (&r.title, &r.workflow) {
                                                (Some(heading), _) => rsx! { "{heading}" },
                                                (None, Some((_, name))) => rsx! { "{name} · {r.block}" },
                                                (None, None) => rsx! { {t("bell.plugin")} },
                                            }
                                        }
                                        small { "{clock_in(r.time_ms, &zone)} · {r.reason}" }
                                    }
                                    span { class: "u074-dot", "aria-hidden": "true" }
                                }
                                if r.add.is_some() {
                                    button {
                                        class: "mb-2 ml-12 rounded-md border border-[var(--border-c)] px-2 py-1 text-xs hover:bg-[var(--hover-bg)]",
                                        r#type: "button",
                                        "data-role": "bell-add",
                                        onclick: move |_| if let Some(h) = on_add { h.call(i) },
                                        {t("donai.bell_add")}
                                    }
                                }
                                if let Some((_, turn)) = &r.watch {
                                    div { class: "mb-2 ml-12 flex flex-wrap gap-2",
                                        button {
                                            class: "rounded-md border border-[var(--border-c)] px-2 py-1 text-xs hover:bg-[var(--hover-bg)]",
                                            r#type: "button",
                                            "data-role": "bell-watch-open",
                                            onclick: move |_| {
                                                shown.set(false);
                                                if let Some(h) = on_open {
                                                    h.call(i);
                                                }
                                            },
                                            {t("watch.open")}
                                        }
                                        if turn.is_some() {
                                            button {
                                                class: "rounded-md border border-[var(--border-c)] px-2 py-1 text-xs hover:bg-[var(--hover-bg)]",
                                                r#type: "button",
                                                "data-role": "bell-watch-stop",
                                                onclick: move |_| if let Some(h) = on_stop { h.call(i) },
                                                {t("watch.stop")}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::context::Context;
    use ahw_core::engine::BlockState;

    use crate::state::Bridge;

    fn paused(block: &str, error: &str, time_ms: u64) -> Event {
        Event {
            time_ms,
            job: "1".into(),
            block: block.into(),
            kind: EventKind::BlockPaused {
                error: error.into(),
            },
        }
    }

    fn row(i: u64) -> Row {
        Row::paused(
            &paused("b", &format!("e{i}"), i),
            Some(("wf".into(), "Luồng".into())),
        )
        .unwrap()
    }

    #[test]
    fn wf_96_a_row_of_a_process_opens_once_and_outlives_a_restart() {
        let ring = |process: &str| crate::quy_trinh::chay::Ring {
            title: process.into(),
            words: "Đơn 131 khớp".into(),
            fire: Some(Fire {
                id: process.into(),
                process: process.into(),
                skill: "ohta-lamdon".into(),
                auto: false,
                orders: vec![("teams|S|1".into(), "131".into())],
                per_order: true,
                why: Why::Both,
            }),
        };
        let mut bell = Bell::default();
        bell.push(Row::ring(ring("Làm đơn"), 1));
        bell.push(Row::ring(ring("Báo giá"), 2));
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("n.json");
        bell.save_file(&file, 3);
        let mut bell = Bell::load_file(&file, 3);
        let mut one = bell.clone();
        assert!(one.drop_fire("Làm đơn") && !one.drop_fire("Làm đơn"));
        // What the user took off the list is that match, not the other one of the order.
        assert_eq!((one.unread(), one.take_fire(1)), (1, None));
        assert_eq!(one.take_fire(0).unwrap().process, "Báo giá");
        assert_eq!(bell.take_fire(1).unwrap().process, "Làm đơn");
        // The order has its session: the other process does not open a second one.
        assert_eq!((bell.take_fire(0), bell.take_fire(1)), (None, None));
        assert_eq!(bell.unread(), 0);
    }

    /// E-06: a row shows its time in the display time zone.
    #[test]
    fn e06_bell_rows_show_the_display_time_zone() {
        let mut bell = Bell::default();
        bell.push(Row::paused(&paused("b", "hỏng", 3_723_000), None).unwrap());
        let at = |offset| {
            dioxus_ssr::render_element(rsx! {
                crate::display::At { offset_min: offset, BellMenu { bell: bell.clone(), expanded: true } }
            })
        };
        assert!(at(0).contains("01:02:03"), "{}", at(0));
        assert!(at(540).contains("10:02:03") && !at(540).contains("01:02:03"));
    }

    #[test]
    fn v33_01_a_block_paused_event_adds_a_row_with_workflow_block_reason_time() {
        let tmp = tempfile::tempdir().unwrap();
        let (one, two) = (tmp.path().join("one"), tmp.path().join("two"));
        let ctx = Context::new();
        let bridge = Bridge::new(&ctx);
        // Same job and block in both folders: only the event's own log names its workflow.
        events::record(&ctx, &one, &paused("b", "khác", 1_000)).unwrap();
        events::record(&ctx, &two, &paused("b", "hỏng", 3_723_000)).unwrap();
        drop(ctx);

        let dirs = [one.clone(), two.clone()];
        let mut bell = Bell::default();
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(bridge.each(|ev| {
                let dir = workflow_of(&dirs, &ev).unwrap();
                bell.push(Row::paused(&ev, Some((dir, "Luồng".into()))).unwrap());
            }));

        assert_eq!(bell.unread(), 2);
        let r = &bell.rows[0];
        assert_eq!(r.workflow, Some((two, "Luồng".into())));
        assert_eq!((r.block.as_str(), r.reason.as_str()), ("b", "hỏng"));
        assert_eq!(r.time_ms, 3_723_000);
        assert_eq!(bell.rows[1].workflow.as_ref().unwrap().0, one);

        let h = dioxus_ssr::render_element(rsx! { BellMenu { bell: bell.clone() } });
        assert!(h.contains("data-role=\"bell-unread\""), "{h}");
        assert!(h.contains(">2<"), "unread count on the bell: {h}");
        assert_eq!(
            Row::paused(
                &Event {
                    kind: EventKind::Queued,
                    ..paused("b", "", 0)
                },
                None
            ),
            None
        );
    }

    #[component]
    fn OpenBell() -> Element {
        use_context_provider(|| crate::state::EscapePress(Signal::new(0)));
        rsx! { BellMenu { expanded: true } }
    }

    /// G2c-7: Esc shuts the open bell list, as pressing the bell again does.
    #[test]
    fn g2c7_esc_closes_the_bell_list() {
        let mut dom = VirtualDom::new(OpenBell);
        dom.rebuild_in_place();
        assert!(dioxus_ssr::render(&dom).contains("bell-list"));
        dom.in_scope(ScopeId::APP, || {
            consume_context::<crate::state::EscapePress>().press()
        });
        dom.render_immediate(&mut dioxus_core::NoOpMutations);
        assert!(!dioxus_ssr::render(&dom).contains("bell-list"));
    }

    #[test]
    fn workflow_of_skips_events_other_than_block_paused() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("one");
        let ctx = Context::new();
        let queued = Event {
            kind: EventKind::Queued,
            ..paused("b", "", 1)
        };
        events::record(&ctx, &dir, &queued).unwrap();
        // The event is in the log, so only the kind check keeps it from being found.
        assert_eq!(workflow_of(&[dir], &queued), None);
    }

    #[test]
    fn v33_01_a_row_shows_workflow_block_reason_and_time() {
        let mut bell = Bell::default();
        bell.push(row(3_723_000));
        bell.push(Row::plugin_error("bad: hỏng".into(), 0));
        let h = dioxus_ssr::render_element(rsx! { BellMenu { bell, expanded: true } });
        let rows: Vec<_> = h.split("data-role=\"bell-row\"").skip(1).collect();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].contains(t("bell.plugin")) && rows[0].contains("bad: hỏng"));
        assert!(rows[1].contains("Luồng · b"), "{}", rows[1]);
        assert!(rows[1].contains("01:02:03 · e3723000"), "{}", rows[1]);
    }

    #[test]
    fn v39_01_every_control_of_the_open_bell_has_a_name() {
        let mut bell = Bell::default();
        bell.push(row(3_723_000));
        bell.push(Row::plugin_error("bad: hỏng".into(), 0));
        let h = dioxus_ssr::render_element(rsx! { BellMenu { bell, expanded: true } });
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn v33_02_a_plugin_that_fails_to_load_adds_a_row() {
        let tmp = tempfile::tempdir().unwrap();
        let bad = tmp.path().join("bad");
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(bad.join("plugin.toml"), "[[block]\nkind = \"broken\"\n").unwrap();
        let (_regs, errors) = crate::palette::load_plugins(&Context::new(), tmp.path());

        let mut bell = Bell::default();
        for e in errors {
            bell.push(Row::plugin_error(e, 0));
        }
        assert_eq!(bell.rows.len(), 1);
        assert_eq!(bell.unread(), 1);
        assert!(bell.rows[0].workflow.is_none());
        assert!(bell.rows[0].reason.contains("bad"));
    }

    #[test]
    fn v33_03_pressing_a_row_targets_its_workflow_and_block_and_marks_it_read() {
        let mut bell = Bell::default();
        bell.push(Row::paused(&paused("x", "e", 0), Some(("one".into(), "Một".into()))).unwrap());
        bell.push(Row::paused(&paused("y", "e", 0), Some(("two".into(), "Hai".into()))).unwrap());

        let target = bell.open(1);
        assert_eq!(target, Some(("one".into(), "x".into())));
        assert!(bell.rows[1].read && !bell.rows[0].read);
        assert_eq!(bell.unread(), 1);

        // The canvas of another workflow leaves the target; its own canvas selects the block.
        let mut focus = target;
        assert_eq!(focus_for(&mut focus, Path::new("two")), None);
        assert!(focus.is_some());
        assert_eq!(focus_for(&mut focus, Path::new("one")), Some("x".into()));
        assert!(focus.is_none());

        // A plugin row points at nothing but is read once pressed.
        bell.push(Row::plugin_error("p".into(), 0));
        assert_eq!(bell.open(0), None);
        assert!(bell.rows[0].read);
    }

    #[test]
    fn v33_04_mark_all_read_brings_unread_to_zero() {
        let mut bell = Bell::default();
        for i in 0..5 {
            bell.push(row(i));
        }
        assert_eq!(bell.unread(), 5);
        bell.read_all();
        assert_eq!(bell.unread(), 0);
        let h = dioxus_ssr::render_element(rsx! { BellMenu { bell } });
        assert!(!h.contains("bell-unread"));
    }

    #[test]
    fn v33_05_the_101st_row_pushes_out_the_oldest() {
        let mut bell = Bell::default();
        for i in 0..=100 {
            bell.push(row(i));
        }
        assert_eq!(bell.rows.len(), ROWS);
        assert_eq!(bell.rows.front().unwrap().time_ms, 100);
        assert_eq!(bell.rows.back().unwrap().time_ms, 1, "row 0 was pushed out");
    }

    #[test]
    fn v33_06_after_a_restart_the_list_is_empty_but_the_failed_block_is_still_red() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::write(
            dir.join("workflow.json"),
            r#"{"schema_version":1,"blocks":[{"id":"a","kind":"process","title":"","position":{"x":0,"y":0},"inputs":[],"outputs":[]}],"wires":[]}"#,
        )
        .unwrap();
        std::fs::create_dir_all(dir.join("state/blocks")).unwrap();
        let state = BlockState::PausedError {
            error: "hỏng".into(),
        };
        std::fs::write(
            dir.join("state/blocks/a.json"),
            serde_json::to_vec(&state).unwrap(),
        )
        .unwrap();

        // A fresh app starts with an empty bell.
        assert_eq!(Bell::default().unread(), 0);
        let dir = dir.to_path_buf();
        let h = dioxus_ssr::render_element(rsx! {
            crate::canvas::draw::WorkflowCanvas { dir, grid: false }
        });
        assert!(h.contains("data-failed=\"true\""), "{h}");
    }
}

#[cfg(test)]
mod g3_tests {
    use super::*;

    /// W-23: a job reaching an approval block is a bell row; a plain `Started` is not.
    #[test]
    fn w23_01_a_job_awaiting_approval_makes_an_unread_row_that_points_at_the_block() {
        let awaiting = Event::now(
            "j1",
            "ap",
            EventKind::AwaitingApproval {
                prompt: "check it".to_owned(),
            },
        );
        let wf = Some((PathBuf::from("wf"), "Flow".to_owned()));
        let row = Row::paused(&awaiting, wf).expect("a row");
        assert_eq!(row.block, "ap");
        assert!(row.reason.contains("check it"));
        let mut bell = Bell::default();
        bell.push(row);
        assert_eq!(bell.unread(), 1);
        assert_eq!(bell.open(0), Some((PathBuf::from("wf"), "ap".to_owned())));
        assert_eq!(bell.unread(), 0);
        assert!(Row::paused(&Event::now("j1", "ap", EventKind::Started), None).is_none());
        assert!(workflow_of(&[], &Event::now("j1", "ap", EventKind::Started)).is_none());
    }

    // G3 Q9: opening the app again reminds of the jobs still waiting for approval.

    /// `src` -> `ap` (approval), with three jobs parked at `ap` and the host dropped, as a
    /// killed app leaves it.
    fn parked(jobs: usize) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let wf = serde_json::json!({ "schema_version": 1, "blocks": [
            { "id": "src", "kind": "manual_input", "outputs": [{ "name": "text", "type": "json" }] },
            { "id": "ap", "kind": "approval", "config": { "prompt": "xem lại" },
              "inputs": [{ "name": "in", "type": "json" }],
              "outputs": [{ "name": "approved", "type": "json" }, { "name": "rejected", "type": "json" }] }
        ], "wires": [{ "from": "src.text", "to": "ap.in" }] });
        std::fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
        let host = ahw_core::host::Host::open(tmp.path()).unwrap();
        for n in 0..jobs {
            host.trigger("src", Some(&format!("job {n}")), &[]).unwrap();
        }
        while host.step().unwrap() > 0 {}
        assert_eq!(host.pending().unwrap().len(), jobs);
        tmp
    }

    fn reopened(dir: &Path) -> Bell {
        let mut bell = Bell::default();
        bell.remind_waiting(&[(dir.to_path_buf(), "Luồng".to_owned())]);
        bell
    }

    #[test]
    fn q9_01_reopening_gives_one_unread_row_per_waiting_job_pointing_at_the_block() {
        let tmp = parked(3);
        let mut bell = reopened(tmp.path());
        assert_eq!(bell.rows.len(), 3);
        assert_eq!(bell.unread(), 3, "the count includes these rows");
        let mut jobs: Vec<&str> = bell.rows.iter().map(|r| r.job.as_str()).collect();
        jobs.sort_unstable();
        jobs.dedup();
        assert_eq!(jobs.len(), 3, "one row for each job, none twice");
        for r in &bell.rows {
            assert_eq!(r.block, "ap");
            assert!(r.reason.contains(t("approval.label")) && r.reason.contains("xem lại"));
            assert_eq!(
                r.workflow,
                Some((tmp.path().to_path_buf(), "Luồng".to_owned()))
            );
            assert!(r.time_ms > 0, "the time the job began to wait");
        }
        // A press goes to the block and marks that row read; the rest stay unread.
        assert_eq!(
            bell.open(0),
            Some((tmp.path().to_path_buf(), "ap".to_owned()))
        );
        assert_eq!(bell.unread(), 2);
        bell.read_all();
        assert_eq!(bell.unread(), 0);
    }

    #[test]
    fn q9_02_a_job_still_waiting_reminds_again_next_time_and_a_decided_one_does_not() {
        let tmp = parked(2);
        let first = reopened(tmp.path());
        let mut first = first;
        first.read_all();
        // The next start has a new bell: what still waits is unread again.
        let second = reopened(tmp.path());
        assert_eq!(second.unread(), 2);
        let host = ahw_core::host::Host::open(tmp.path()).unwrap();
        let job = host.pending().unwrap()[0].job.clone();
        host.approve("ap", &job).unwrap();
        while host.step().unwrap() > 0 {}
        let third = reopened(tmp.path());
        assert_eq!(third.rows.len(), 1);
        assert!(third.rows.iter().all(|r| r.job != job));
    }

    #[test]
    fn q9_03_a_row_for_a_job_already_in_the_bell_is_not_added_twice() {
        let tmp = parked(1);
        let mut bell = Bell::default();
        // The row the running app made when the job parked...
        let p = ahw_core::engine::pending_in(tmp.path()).unwrap().remove(0);
        let ev = Event::now(
            &p.job,
            "ap",
            EventKind::AwaitingApproval {
                prompt: p.prompt.clone(),
            },
        );
        bell.push(Row::paused(&ev, Some((tmp.path().to_path_buf(), "Luồng".into()))).unwrap());
        // ...and the reminder of the same job are one row.
        bell.remind_waiting(&[(tmp.path().to_path_buf(), "Luồng".to_owned())]);
        assert_eq!(bell.rows.len(), 1);
    }

    #[test]
    fn q9_04_workflows_without_waiting_jobs_or_unreadable_ones_add_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let mut bell = Bell::default();
        bell.remind_waiting(&[
            (tmp.path().join("missing"), "Không có".to_owned()),
            (tmp.path().to_path_buf(), "Trống".to_owned()),
        ]);
        assert!(bell.rows.is_empty());
        assert_eq!(bell.unread(), 0);
    }

    #[test]
    fn u074_bell_dropdown_uses_u074_classes_tabs_and_dots() {
        let mut bell = Bell::default();
        bell.push(Row::plugin_error("e1".into(), 1_000));
        let mut read_row = Row::plugin_error("e2".into(), 2_000);
        read_row.read = true;
        bell.push(read_row);
        let h = dioxus_ssr::render_element(rsx! { BellMenu { bell, expanded: true } });
        for cls in [
            "u074-bell",
            "u074-badge",
            "u074-pan",
            "u074-tab",
            "u074-all",
            "u074-list",
            "u074-row",
            "u074-av",
            "u074-tx",
            "u074-dot",
        ] {
            assert!(h.contains(cls), "missing {cls}: {h}");
        }
        assert!(h.contains("data-role=\"bell-tab-all\""));
        assert!(h.contains("data-role=\"bell-tab-unread\""));
        assert!(h.contains("u074-row read"));
    }

    #[test]
    fn plugin_notify_creates_unread_bell_row() {
        let ev = Event::now(
            "j1",
            "c1",
            EventKind::PluginNotify {
                plugin: "teams".into(),
                message: "Đơn AB-7: tin nhắn mới".into(),
            },
        );
        let row = Row::paused(&ev, Some((PathBuf::from("wf"), "WF".into()))).expect("row");
        assert!(!row.read);
        assert!(!row.awaiting);
        assert_eq!(row.block, "c1");
        assert_eq!(row.job, "j1");
        assert_eq!(row.reason, "Đơn AB-7: tin nhắn mới");
    }

    #[test]
    fn bell_persists_and_prunes_after_seven_days() {
        let dir = std::env::temp_dir().join(format!("ahw-bell-test-{}", std::process::id()));
        let path = dir.join("notifications.json");
        let _ = std::fs::remove_dir_all(&dir);
        let now = 10 * 24 * 60 * 60 * 1000u64;
        let day = 24 * 60 * 60 * 1000u64;
        let mut bell = Bell::default();
        bell.push(Row::plugin_notify(
            "teams",
            "Đơn cũ 8 ngày".into(),
            None,
            now - 8 * day,
        ));
        let mut kept = Row::plugin_notify(
            "teams",
            "Đơn 6 ngày".into(),
            Some(("nguon".into(), "42".into(), "132379".into())),
            now - 6 * day,
        );
        kept.read = true;
        bell.push(kept);
        bell.push(Row::plugin_notify("teams", "Đơn mới".into(), None, now));
        bell.save_file(&path, now);

        let loaded = Bell::load_file(&path, now);
        assert_eq!(loaded.rows.len(), 2);
        assert_eq!(loaded.rows[0].reason, "Đơn mới");
        assert!(!loaded.rows[0].read);
        assert_eq!(loaded.rows[1].reason, "Đơn 6 ngày");
        assert!(loaded.rows[1].read);
        assert_eq!(
            loaded.rows[1].order,
            Some(("nguon".into(), "42".into(), "132379".into()))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bell_tag_tab_renders_and_detects_tag_rows() {
        let mut tagged = Row::plugin_notify("teams", "Đơn 132379: tin mới".into(), None, 100);
        tagged.tagged = true;
        let tagged_text = Row::plugin_notify(
            "teams",
            "岡田 đã tag Minh trong tin nhắn mới".into(),
            None,
            200,
        );
        let plain = Row::plugin_notify("teams", "Đơn 132380: tin mới".into(), None, 300);
        assert!(tagged.is_tag());
        assert!(tagged_text.is_tag());
        assert!(!plain.is_tag());

        let mut bell = Bell::default();
        bell.push(plain);
        bell.push(tagged_text);
        let h = dioxus_ssr::render_element(rsx! { BellMenu { bell, expanded: true } });
        assert!(
            h.contains("data-role=\"bell-tab-tag\"")
                && h.contains(">Tag<")
                && h.contains("data-role=\"bell-icon-tag\"")
                && h.contains("--u074-tone: #f59e0b")
                && h.contains("M21 15a2"),
            "{h}"
        );
    }

    #[test]
    fn bell_toasts_render_tag_badge_and_escape_xml() {
        assert_eq!(xml_escape("<a & 'b'>"), "&lt;a &amp; &apos;b&apos;&gt;");
        #[component]
        fn Host() -> Element {
            let row = Row::plugin_notify(
                "teams",
                "岡田 đã tag Minh trong đơn 132379".into(),
                None,
                500,
            );
            let items = vec![ToastItem { id: 1, row }];
            rsx! {
                BellToasts {
                    items,
                    on_open: |_| {},
                    on_dismiss: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(Host);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(
            h.contains("data-role=\"bell-toasts\"")
                && h.contains("data-role=\"toast-icon-tag\"")
                && h.contains("ahw-toast-tag")
                && h.contains("đã tag Minh"),
            "{h}"
        );
    }
}
