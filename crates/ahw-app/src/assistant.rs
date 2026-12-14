//! The assistant in the window (G5d1 D7): a floating bubble, the chat box, the confirmation
//! cards and the list of chats. The agent runs on its own thread; this file starts it, shows
//! its chat log and answers its cards. See `docs/specs/G5-khung-plugin-tro-ly/g5d1-plan.md`.
// shortcut: one turn runs at a time; several chats in parallel come with the chat pool (d2).
// shortcut: the assistant keeps its own `Editor` per workflow, because the canvas editors live
// in signals that other threads cannot reach (plan H3 wants them shared). The canvas reads the
// file again after each edit; the Undo of the chat box undoes the assistant's edit, and the
// canvas's own Undo starts a fresh history.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use ahw_core::ai::models::{ModelDef, Models};
use ahw_core::ai::provider::Provider;
use ahw_core::assistant::agent::Agent;
use ahw_core::assistant::confirm::{Card, Confirmer, Decision};
use ahw_core::assistant::prompt::ScreenContext;
use ahw_core::assistant::session::{Line, SessionEvent as E, SessionInfo, Sessions};
use ahw_core::assistant::tools::{Host as ToolHost, Tools};
use ahw_core::assistant::{AssistantSettings, Redactor};
use ahw_core::command::Editor;
use ahw_core::context::Context;
use ahw_core::host::Host as Engine;
use ahw_core::secrets;
use ahw_core::types::PortTypes;
use dioxus::prelude::*;
use serde_json::Value;

use crate::canvas::draw::is_fresh;
use crate::run::Hosts;
use crate::state::close_on_escape;
use crate::strings::t;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Pixels the pointer must travel with the button down before a press becomes a drag.
const DRAG_MIN: f64 = 5.0;

/// The tools that change a workflow, so the box can offer to undo the last of them.
const EDIT_TOOLS: [&str; 8] = [
    "add_block",
    "remove_block",
    "move_block",
    "rename_block",
    "connect",
    "disconnect",
    "set_block_config",
    "assign_model",
];

/// What the tools reach in the window: the engines it runs, the editors, the tabs.
pub struct AppHost {
    workflows: PathBuf,
    ctx: Context,
    hosts: Hosts,
    editors: Mutex<HashMap<PathBuf, Arc<Mutex<Editor>>>>,
    open: Mutex<Sender<PathBuf>>,
}

impl AppHost {
    pub fn new(workflows: &Path, ctx: Context, hosts: Hosts, open: Sender<PathBuf>) -> Self {
        Self {
            workflows: workflows.to_owned(),
            ctx,
            hosts,
            editors: Mutex::default(),
            open: Mutex::new(open),
        }
    }

    fn dir(&self, workflow: &str) -> Result<PathBuf, String> {
        let plain = !workflow.is_empty()
            && !workflow.contains(['/', '\\'])
            && workflow != "."
            && workflow != "..";
        let dir = self.workflows.join(workflow);
        if plain && dir.join("workflow.json").is_file() {
            Ok(dir)
        } else {
            Err(format!("không có workflow `{workflow}`"))
        }
    }
}

impl ToolHost for AppHost {
    fn engine(&self, workflow: &str) -> Result<Arc<Engine>, String> {
        let dir = self.dir(workflow)?;
        Ok(self.hosts.get(&dir, self.ctx.clone()))
    }

    fn open_workflow(&self, workflow: &str) -> Result<(), String> {
        let dir = self.dir(workflow)?;
        lock(&self.open).send(dir).map_err(|e| e.to_string())
    }

    fn editor(&self, workflow: &str) -> Result<Arc<Mutex<Editor>>, String> {
        let dir = self.dir(workflow)?;
        let mut editors = lock(&self.editors);
        // The file changed under it (the canvas wrote it): start again from disk.
        if let Some(ed) = editors.get(&dir)
            && is_fresh(&lock(ed), &dir)
        {
            return Ok(Arc::clone(ed));
        }
        let ed = Editor::open(&dir, self.ctx.clone(), PortTypes::default())
            .map_err(|e| e.to_string())?;
        let ed = Arc::new(Mutex::new(ed));
        editors.insert(dir, Arc::clone(&ed));
        Ok(ed)
    }
}

/// Makes the provider of a model: the real one reads the key, a test gives a fake.
pub type MakeProvider = Arc<dyn Fn(&ModelDef) -> Result<Arc<dyn Provider>, String> + Send + Sync>;

struct Turn {
    cancel: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
    session: String,
}

/// Starts turns of the agent and answers for the window; no drawing in here.
pub struct Assistant {
    data_dir: PathBuf,
    ctx: Context,
    tools: Arc<Tools>,
    host: Arc<AppHost>,
    confirmer: Arc<Confirmer>,
    provider: MakeProvider,
    turn: Mutex<Option<Turn>>,
}

impl PartialEq for Assistant {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Assistant {
    pub fn new(
        data_dir: &Path,
        ctx: Context,
        host: Arc<AppHost>,
        tools: Arc<Tools>,
        provider: MakeProvider,
    ) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
            ctx,
            tools,
            host,
            confirmer: Arc::default(),
            provider,
            turn: Mutex::new(None),
        }
    }

    /// The provider the app uses: the key comes from the variable or the key store.
    pub fn real_provider(ctx: Context, data_dir: PathBuf) -> MakeProvider {
        Arc::new(move |def| {
            ahw_core::ai::provider_for(Some(&ctx), def, &data_dir).map_err(|e| e.to_string())
        })
    }

    pub fn settings(&self) -> AssistantSettings {
        AssistantSettings::load(&self.data_dir).unwrap_or_default()
    }

    pub fn save_bubble_pos(&self, pos: (i32, i32)) {
        let mut s = self.settings();
        s.bubble_pos = Some(pos);
        // shortcut: printed only, like the other settings files, until the bell can show it.
        if let Err(e) = s.save(&self.data_dir) {
            eprintln!("assistant/settings.json: {e}");
        }
    }

    fn models(&self) -> Vec<ModelDef> {
        let models = self.ctx.service::<Models>("ai.models");
        models.and_then(|m| m.list().ok()).unwrap_or_default()
    }

    /// Every key that exists now, to be masked in what the chat shows and keeps.
    pub fn redactor(&self) -> Arc<Redactor> {
        let store = secrets::store(&self.ctx);
        Arc::new(Redactor::collect(
            &self.models(),
            |n| std::env::var(n).ok(),
            store.as_deref(),
            &[],
        ))
    }

    fn sessions(&self) -> Sessions {
        Sessions::new(&self.data_dir).with_redactor(self.redactor())
    }

    pub fn list(&self) -> Vec<SessionInfo> {
        self.sessions().list().unwrap_or_default()
    }

    /// "Chat mới": the id of an empty chat.
    pub fn new_chat(&self) -> Result<String, String> {
        let log = self.sessions().create().map_err(|e| e.to_string())?;
        Ok(log.id().to_owned())
    }

    /// The lines of chat `id`, in order, with every key masked.
    pub fn lines(&self, id: &str) -> Vec<Line> {
        let r = self.redactor();
        let log = self.sessions().open(id);
        let lines = log.and_then(|l| l.events()).unwrap_or_default();
        mask_lines(&r, lines)
    }

    /// The chat that is running a turn.
    pub fn running(&self) -> Option<String> {
        let mut turn = lock(&self.turn);
        if turn.as_ref().is_some_and(|t| t.done.load(Ordering::SeqCst)) {
            *turn = None;
        }
        turn.as_ref().map(|t| t.session.clone())
    }

    pub fn pending(&self) -> Vec<Card> {
        self.confirmer.pending()
    }

    pub fn decide(&self, id: &str, decision: Decision) -> bool {
        self.confirmer.decide(id, decision)
    }

    pub fn stop(&self) {
        if let Some(t) = lock(&self.turn).as_ref() {
            t.cancel.store(true, Ordering::SeqCst);
        }
    }

    /// Starts one turn of chat `id` on its own thread. The error says why not, ready to show.
    pub fn send(&self, id: &str, text: &str, screen: ScreenContext) -> Result<(), String> {
        if self.running().is_some() {
            return Err(t("assistant.busy").to_owned());
        }
        let settings = self.settings();
        let model = settings.model.clone().filter(|m| !m.is_empty());
        let def = self
            .models()
            .into_iter()
            .find(|m| Some(&m.id) == model.as_ref())
            .ok_or_else(|| t("assistant.no_model").to_owned())?;
        let provider = (self.provider)(&def)?;
        let redactor = self.redactor();
        let log = self.sessions().open(id).map_err(|e| e.to_string())?;
        let agent = Agent::new(
            self.ctx.clone(),
            &self.data_dir,
            Arc::clone(&self.tools),
            def,
            provider,
            settings,
            log,
        )
        .with_redactor(redactor)
        .with_confirmer(Arc::clone(&self.confirmer));
        let cancel = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicBool::new(false));
        *lock(&self.turn) = Some(Turn {
            cancel: Arc::clone(&cancel),
            done: Arc::clone(&done),
            session: id.to_owned(),
        });
        let text = text.to_owned();
        std::thread::spawn(move || {
            // The outcome is in the chat log: the box reads it from there.
            let _ = agent.run_turn(&text, Some(&screen), &cancel);
            done.store(true, Ordering::SeqCst);
        });
        Ok(())
    }

    /// The last edit of the assistant that went through in chat `id`, in words, and the
    /// workflow it changed.
    pub fn last_edit(&self, id: &str) -> Option<(String, String)> {
        let events: Vec<E> = self.lines(id).into_iter().map(|l| l.event).collect();
        let mut calls = HashMap::new();
        let mut last = None;
        for e in &events {
            match e {
                E::ToolCall { id, tool, args, .. } if EDIT_TOOLS.contains(&tool.as_str()) => {
                    calls.insert(id.clone(), (tool.clone(), args.clone()));
                }
                E::ToolResult { id, ok: true, .. } => {
                    last = calls.remove(id).or(last);
                }
                _ => {}
            }
        }
        let (tool, args) = last?;
        let workflow = args.get("workflow")?.as_str()?.to_owned();
        Some((edit_words(&tool, &args), workflow))
    }

    /// Undoes the last step of the assistant's editor of `workflow`.
    pub fn undo(&self, workflow: &str) -> Result<bool, String> {
        let editor = self.host.editor(workflow)?;
        let mut ed = lock(&editor);
        ed.undo().map_err(|e| e.to_string())
    }
}

/// What an edit tool did, in a few words, for the Undo button.
fn edit_words(tool: &str, args: &Value) -> String {
    let arg = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or("?");
    match tool {
        "add_block" => format!("thêm khối {}", arg("kind")),
        "remove_block" => format!("xóa khối {}", arg("block")),
        "move_block" => format!("dời khối {}", arg("block")),
        "rename_block" => format!("đổi tên khối {}", arg("block")),
        "connect" => format!("nối {} đến {}", arg("from"), arg("to")),
        "disconnect" => format!("ngắt {} khỏi {}", arg("from"), arg("to")),
        "set_block_config" => format!("sửa cấu hình khối {}", arg("block")),
        "assign_model" => format!("gán model {} cho khối {}", arg("model"), arg("block")),
        other => other.to_owned(),
    }
}

/// `lines` with every key of `r` replaced by `***`, in the texts and the tool arguments.
pub fn mask_lines(r: &Redactor, lines: Vec<Line>) -> Vec<Line> {
    let m = |s: &str| r.redact(s);
    lines
        .into_iter()
        .map(|mut l| {
            l.event = match l.event {
                E::User { text } => E::User { text: m(&text) },
                E::Assistant {
                    text,
                    tokens_in,
                    tokens_out,
                    cost,
                } => E::Assistant {
                    text: m(&text),
                    tokens_in,
                    tokens_out,
                    cost,
                },
                E::ToolCall {
                    id,
                    tool,
                    args,
                    level,
                } => {
                    let masked = m(&args.to_string());
                    let args = serde_json::from_str(&masked).unwrap_or(Value::String(masked));
                    E::ToolCall {
                        id,
                        tool,
                        args,
                        level,
                    }
                }
                E::ToolResult { id, ok, summary } => E::ToolResult {
                    id,
                    ok,
                    summary: m(&summary),
                },
                E::Error { text } => E::Error { text: m(&text) },
                E::SystemNote { text } => E::SystemNote { text: m(&text) },
                E::Confirm {
                    id,
                    tool,
                    summary,
                    state,
                } => E::Confirm {
                    id,
                    tool,
                    summary: summary.map(|s| m(&s)),
                    state,
                },
                other => other,
            };
            l
        })
        .collect()
}

/// Counts up whenever the assistant changed a workflow, so a canvas reads its file again.
#[derive(Clone, Copy)]
pub struct Reload(pub Signal<u64>);

/// The window's handle on the assistant, and the receiver of "open this workflow".
#[derive(Clone)]
pub struct AssistantCtx {
    pub assistant: Arc<Assistant>,
    pub opened: Arc<Mutex<Receiver<PathBuf>>>,
}

// ---- drawing ------------------------------------------------------------------------------

fn money(cost: f64) -> String {
    format!("${cost:.4}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BubbleState {
    Idle,
    Running,
    Waiting,
}

/// Where the bubble sits: the corner by default, else where the user left it, kept inside the
/// window by CSS so a smaller window never hides it.
fn bubble_style(pos: Option<(i32, i32)>) -> String {
    match pos {
        None => "right: 16px; bottom: 16px;".to_owned(),
        Some((x, y)) => format!(
            "left: clamp(0px, {x}px, calc(100vw - 56px)); top: clamp(0px, {y}px, calc(100vh - 56px));"
        ),
    }
}

#[component]
pub fn Bubble(
    pos: Option<(i32, i32)>,
    open: bool,
    state: BubbleState,
    on_down: EventHandler<PointerEvent>,
    on_up: EventHandler<()>,
    on_click: EventHandler<()>,
) -> Element {
    let label = match state {
        BubbleState::Idle => t("assistant.bubble"),
        BubbleState::Running => t("assistant.bubble_busy"),
        BubbleState::Waiting => t("assistant.bubble_wait"),
    };
    let name = match state {
        BubbleState::Idle => "idle",
        BubbleState::Running => "running",
        BubbleState::Waiting => "waiting",
    };
    rsx! {
        button {
            class: "fixed z-40 flex h-12 w-12 touch-none items-center justify-center rounded-full border border-[var(--border-c)] bg-[var(--accent)] text-lg text-[var(--on-accent)] shadow-lg",
            style: bubble_style(pos),
            r#type: "button",
            "data-role": "assistant-bubble",
            "data-state": name,
            "aria-label": label,
            "aria-expanded": if open { "true" } else { "false" },
            title: label,
            onpointerdown: move |e| on_down.call(e),
            onpointerup: move |_| on_up.call(()),
            // Keyboard and assistive tools: the pointer path decides about mouse clicks.
            onclick: move |_| on_click.call(()),
            "✦"
            if state != BubbleState::Idle {
                span {
                    class: "absolute -right-1 -top-1 flex h-4 min-w-4 items-center justify-center rounded-full bg-[var(--warn)] px-1 text-[10px] text-[var(--bg)]",
                    "data-role": "assistant-badge",
                    // A mark as well as the colour.
                    if state == BubbleState::Waiting { "!" } else { "…" }
                }
            }
        }
    }
}

/// One line of the chat, drawn.
fn row(line: &Line) -> Element {
    match &line.event {
        E::User { text } => rsx! {
            div { class: "ml-8 rounded-lg bg-[var(--surface-2)] px-3 py-2 text-sm", "data-role": "msg-user",
                span { class: "sr-only", {t("assistant.you")} ": " }
                {text.clone()}
            }
        },
        E::Assistant {
            text,
            tokens_in,
            tokens_out,
            cost,
        } => rsx! {
            div { class: "mr-8 rounded-lg border border-[var(--border-c)] px-3 py-2 text-sm", "data-role": "msg-assistant",
                span { class: "sr-only", {t("assistant.name")} ": " }
                p { class: "whitespace-pre-wrap", {text.clone()} }
                p { class: "mt-1 text-xs text-[var(--text-muted)]", "data-role": "msg-usage",
                    {t("assistant.tokens").replace("{tin}", &tokens_in.to_string()).replace("{tout}", &tokens_out.to_string()).replace("{cost}", &money(*cost))}
                }
            }
        },
        E::ToolCall { tool, args, .. } => rsx! {
            details { class: "mr-8 text-xs text-[var(--text-muted)]", "data-role": "msg-tool",
                summary { {t("assistant.tool")} ": " {tool.clone()} }
                pre { class: "overflow-x-auto whitespace-pre-wrap", {args.to_string()} }
            }
        },
        E::ToolResult { ok, summary, .. } => rsx! {
            details { class: "mr-8 text-xs text-[var(--text-muted)]", "data-role": "msg-result",
                summary { if *ok { {t("assistant.result_ok")} } else { {t("assistant.result_err")} } }
                pre { class: "overflow-x-auto whitespace-pre-wrap", {summary.clone()} }
            }
        },
        E::Confirm {
            tool,
            summary,
            state,
            ..
        } => {
            let what = summary.clone().or_else(|| tool.clone()).unwrap_or_default();
            let word = match state.as_str() {
                "approved" => t("assistant.state_approved"),
                "denied" => t("assistant.state_denied"),
                "timeout" => t("assistant.state_timeout"),
                _ => t("assistant.state_asked"),
            };
            rsx! { p { class: "mr-8 text-xs text-[var(--text-muted)]", "data-role": "msg-confirm", {word} ": " {what} } }
        }
        E::Error { text } => rsx! {
            div { class: "rounded-lg border border-[var(--err)] px-3 py-2 text-sm text-[var(--err)]", role: "alert", "data-role": "msg-error",
                {t("assistant.error")} ": " {text.clone()}
            }
        },
        E::Cancelled => {
            rsx! { p { class: "text-xs text-[var(--text-muted)]", "data-role": "msg-cancelled", {t("assistant.cancelled")} } }
        }
        E::Summary { .. } => {
            rsx! { p { class: "text-center text-xs text-[var(--text-muted)]", "data-role": "msg-summary", {t("assistant.summarised")} } }
        }
        E::SystemNote { text } => {
            rsx! { p { class: "text-xs text-[var(--text-muted)]", "data-role": "msg-note", {text.clone()} } }
        }
        E::Context { .. } => rsx! {},
    }
}

#[component]
pub fn Transcript(lines: Vec<Line>) -> Element {
    rsx! {
        div {
            class: "flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto p-3",
            role: "log",
            "aria-live": "polite",
            "aria-label": t("assistant.messages"),
            "data-role": "assistant-messages",
            if lines.is_empty() {
                p { class: "text-sm text-[var(--text-muted)]", {t("assistant.empty")} }
            }
            for (i, line) in lines.iter().enumerate() {
                div { key: "{i}", {row(line)} }
            }
        }
    }
}

#[component]
pub fn ConfirmCard(card: Card, on_decide: EventHandler<Decision>) -> Element {
    // Typed into an uncontrolled box: the value is never written into the page.
    let mut secret = use_signal(String::new);
    let wants = card.wants_secret;
    rsx! {
        section {
            class: "m-3 rounded-lg border border-[var(--warn)] p-3 text-sm",
            role: "alertdialog",
            "aria-label": t("assistant.confirm_title"),
            "data-role": "confirm-card",
            h3 { class: "font-medium", {t("assistant.confirm_title")} }
            p { class: "mt-1", "data-role": "confirm-what", {card.summary.clone()} }
            if wants {
                label { class: "mt-2 block text-xs", {t("assistant.secret")}
                    input {
                        class: "mt-1 w-full rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1",
                        r#type: "password",
                        autocomplete: "off",
                        "data-role": "confirm-secret",
                        oninput: move |e| secret.set(e.value()),
                    }
                }
            }
            div { class: "mt-3 flex gap-2",
                button {
                    class: "rounded bg-[var(--accent)] px-3 py-1 text-[var(--on-accent)]",
                    r#type: "button",
                    "data-role": "confirm-allow",
                    "aria-label": t("assistant.allow"),
                    onclick: move |_| {
                        let value = secret.peek().clone();
                        secret.set(String::new());
                        on_decide.call(Decision::Allow { secret: wants.then_some(value) });
                    },
                    {t("assistant.allow")}
                }
                button {
                    class: "rounded border border-[var(--border-c)] px-3 py-1",
                    r#type: "button",
                    "data-role": "confirm-deny",
                    "aria-label": t("assistant.deny"),
                    onclick: move |_| on_decide.call(Decision::Deny),
                    {t("assistant.deny")}
                }
            }
        }
    }
}

#[component]
pub fn ChatList(
    chats: Vec<SessionInfo>,
    current: Option<String>,
    on_open: EventHandler<String>,
) -> Element {
    rsx! {
        ul { class: "max-h-40 overflow-y-auto border-b border-[var(--border-c)] p-1 text-sm", "aria-label": t("assistant.history_label"), "data-role": "chat-list",
            if chats.is_empty() {
                li { class: "px-2 py-1 text-[var(--text-muted)]", {t("assistant.no_chats")} }
            }
            for c in chats {
                li { key: "{c.id}",
                    button {
                        class: "w-full truncate rounded px-2 py-1 text-left hover:bg-[var(--surface-2)]",
                        r#type: "button",
                        "data-role": "chat-item",
                        "aria-current": if current.as_deref() == Some(c.id.as_str()) { "true" } else { "false" },
                        onclick: {
                            let id = c.id.clone();
                            move |_| on_open.call(id.clone())
                        },
                        if c.title.is_empty() { {c.id.clone()} } else { {c.title.clone()} }
                    }
                }
            }
        }
    }
}

/// What the box shows.
#[derive(Clone, PartialEq)]
pub struct BoxView {
    pub lines: Vec<Line>,
    pub running: bool,
    pub cards: Vec<Card>,
    pub chats: Vec<SessionInfo>,
    pub current: Option<String>,
    pub list_open: bool,
    pub input: String,
    pub error: Option<String>,
    /// "Hoàn tác: <what>" of the last edit the assistant made, if any.
    pub undo: Option<String>,
}

#[component]
pub fn ChatBox(
    view: BoxView,
    on_input: EventHandler<String>,
    on_send: EventHandler<()>,
    on_stop: EventHandler<()>,
    on_new: EventHandler<()>,
    on_toggle_list: EventHandler<()>,
    on_open_chat: EventHandler<String>,
    on_decide: EventHandler<(String, Decision)>,
    on_undo: EventHandler<()>,
    on_close: EventHandler<()>,
) -> Element {
    rsx! {
        section {
            class: "fixed bottom-20 right-4 z-30 flex flex-col rounded-xl border border-[var(--border-c)] bg-[var(--surface)] shadow-xl",
            // Never wider or taller than the window (375 px phones included).
            style: "height: min(34rem, calc(100vh - 6rem)); width: min(26rem, calc(100vw - 2rem));",
            role: "dialog",
            "aria-label": t("assistant.box"),
            "data-role": "assistant-box",
            header { class: "flex items-center gap-1 border-b border-[var(--border-c)] px-2 py-1 text-sm",
                h2 { class: "flex-1 font-medium", {t("assistant.title")} }
                if view.running {
                    span { class: "text-xs text-[var(--text-muted)]", role: "status", "data-role": "assistant-running", {t("assistant.running")} }
                }
                button {
                    class: "rounded px-2 py-1 hover:bg-[var(--surface-2)]",
                    r#type: "button",
                    "data-role": "chat-history",
                    "aria-expanded": if view.list_open { "true" } else { "false" },
                    onclick: move |_| on_toggle_list.call(()),
                    {t("assistant.history")}
                }
                button {
                    class: "rounded px-2 py-1 hover:bg-[var(--surface-2)]",
                    r#type: "button",
                    "data-role": "chat-new",
                    onclick: move |_| on_new.call(()),
                    {t("assistant.new")}
                }
                button {
                    class: "rounded px-2 py-1 hover:bg-[var(--surface-2)]",
                    r#type: "button",
                    "data-role": "assistant-close",
                    "aria-label": t("assistant.close"),
                    onclick: move |_| on_close.call(()),
                    "×"
                }
            }
            if view.list_open {
                ChatList {
                    chats: view.chats.clone(),
                    current: view.current.clone(),
                    on_open: move |id| on_open_chat.call(id),
                }
            }
            Transcript { lines: view.lines.clone() }
            for card in view.cards.clone() {
                ConfirmCard {
                    key: "{card.id}",
                    card: card.clone(),
                    on_decide: {
                        let id = card.id.clone();
                        move |d| on_decide.call((id.clone(), d))
                    },
                }
            }
            if let Some(e) = view.error.clone() {
                p { class: "px-3 text-sm text-[var(--err)]", role: "alert", "data-role": "assistant-error", {e} }
            }
            if let Some(what) = view.undo.clone() {
                button {
                    class: "mx-3 mb-1 truncate rounded border border-[var(--border-c)] px-2 py-1 text-left text-xs",
                    r#type: "button",
                    "data-role": "assistant-undo",
                    onclick: move |_| on_undo.call(()),
                    {t("assistant.undo").replace("{what}", &what)}
                }
            }
            div { class: "flex items-end gap-2 border-t border-[var(--border-c)] p-2",
                textarea {
                    class: "min-h-9 flex-1 resize-none rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1 text-sm",
                    rows: "2",
                    "aria-label": t("assistant.input"),
                    placeholder: t("assistant.placeholder"),
                    "data-role": "assistant-input",
                    value: view.input.clone(),
                    oninput: move |e| on_input.call(e.value()),
                    onkeydown: move |e| {
                        if e.key() == Key::Enter && !e.modifiers().shift() {
                            e.prevent_default();
                            on_send.call(());
                        }
                    },
                }
                if view.running {
                    button {
                        class: "rounded border border-[var(--border-c)] px-3 py-1 text-sm",
                        r#type: "button",
                        "data-role": "assistant-stop",
                        onclick: move |_| on_stop.call(()),
                        {t("assistant.stop")}
                    }
                } else {
                    button {
                        class: "rounded bg-[var(--accent)] px-3 py-1 text-sm text-[var(--on-accent)]",
                        r#type: "button",
                        "data-role": "assistant-send",
                        onclick: move |_| on_send.call(()),
                        {t("assistant.send")}
                    }
                }
            }
        }
    }
}

/// The bubble and the box of the window. `workflow` is the folder name of the tab on screen;
/// `on_open` opens a tab when a tool asks for it.
#[component]
pub fn AssistantLayer(workflow: String, on_open: EventHandler<PathBuf>) -> Element {
    let Some(AssistantCtx { assistant, opened }) = try_use_context::<AssistantCtx>() else {
        return rsx! {};
    };
    let reload = try_use_context::<Reload>();
    let first = assistant.clone();
    let mut settings = use_signal(move || first.settings());
    let mut open = use_signal(|| false);
    close_on_escape(open);
    let mut chats = use_signal(Vec::<SessionInfo>::new);
    let mut current = use_signal(|| None::<String>);
    let mut lines = use_signal(Vec::<Line>::new);
    let mut cards = use_signal(Vec::<Card>::new);
    let mut running = use_signal(|| false);
    let mut undo = use_signal(|| None::<String>);
    let mut input = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut list_open = use_signal(|| false);
    // Pointer press on the bubble: where inside it, and whether it moved (then it was a drag).
    // (where inside the bubble, where on the window, moved far enough to be a drag)
    let mut press = use_signal(|| None::<(f64, f64, f64, f64, bool)>);
    let saved_pos = settings.peek().bubble_pos;
    let mut pos = use_signal(move || saved_pos);
    let mut edits_seen = use_signal(|| 0usize);
    // When a mouse press toggled the box, so the click that follows it does not toggle again.
    let mut toggled = use_signal(|| None::<std::time::Instant>);

    let poll = assistant.clone();
    use_future(move || {
        let a = poll.clone();
        let opened = opened.clone();
        async move {
            loop {
                let s = a.settings();
                if *settings.peek() != s {
                    if pos.peek().is_none() {
                        pos.set(s.bubble_pos);
                    }
                    settings.set(s);
                }
                let id = match current.peek().clone() {
                    Some(id) => id,
                    None => a.list().first().map(|c| c.id.clone()).unwrap_or_default(),
                };
                if !id.is_empty() {
                    if current.peek().is_none() {
                        current.set(Some(id.clone()));
                    }
                    let got = a.lines(&id);
                    let edits = (got.iter())
                        .filter(|l| matches!(l.event, E::ToolResult { ok: true, .. }))
                        .count();
                    if edits != *edits_seen.peek() {
                        edits_seen.set(edits);
                        if let Some(r) = reload {
                            let mut n = r.0;
                            *n.write() += 1;
                        }
                    }
                    if *lines.peek() != got {
                        lines.set(got);
                    }
                    let u = a.last_edit(&id).map(|(what, _)| what);
                    if *undo.peek() != u {
                        undo.set(u);
                    }
                }
                let now = a.pending();
                if *cards.peek() != now {
                    cards.set(now);
                }
                let r = a.running().is_some();
                if *running.peek() != r {
                    running.set(r);
                }
                // Collected before waiting: the guard must not live across the sleep.
                let dirs: Vec<PathBuf> = {
                    let rx = lock(&opened);
                    std::iter::from_fn(|| rx.try_recv().ok()).collect()
                };
                for d in dirs {
                    on_open.call(d);
                }
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        }
    });

    if !settings.read().bubble {
        return rsx! {};
    }
    let state = if !cards.read().is_empty() {
        BubbleState::Waiting
    } else if running() {
        BubbleState::Running
    } else {
        BubbleState::Idle
    };
    let send = {
        let a = assistant.clone();
        let workflow = workflow.clone();
        move |()| {
            let text = input.peek().trim().to_owned();
            if text.is_empty() {
                return;
            }
            let known = current.peek().clone();
            let id = match known {
                Some(id) => id,
                None => match a.new_chat() {
                    Ok(id) => {
                        current.set(Some(id.clone()));
                        id
                    }
                    Err(e) => return error.set(Some(e)),
                },
            };
            let screen = ScreenContext {
                workflow: workflow.clone(),
                ..ScreenContext::default()
            };
            match a.send(&id, &text, screen) {
                // The text stays in the box when the turn did not start.
                Err(e) => error.set(Some(e)),
                Ok(()) => {
                    input.set(String::new());
                    error.set(None);
                }
            }
        }
    };
    let new_chat = {
        let a = assistant.clone();
        move |()| match a.new_chat() {
            Ok(id) => {
                current.set(Some(id));
                lines.set(Vec::new());
                list_open.set(false);
                error.set(None);
            }
            Err(e) => error.set(Some(e)),
        }
    };
    let stop = assistant.clone();
    let decide = assistant.clone();
    let undo_it = assistant.clone();
    let save = assistant.clone();
    let list = assistant.clone();
    rsx! {
        Bubble {
            pos: pos(),
            open: open(),
            state,
            on_down: move |e: PointerEvent| {
                let at = e.element_coordinates();
                let c = e.client_coordinates();
                press.set(Some((at.x, at.y, c.x, c.y, false)));
            },
            // Released on the bubble without moving: a click.
            on_up: move |()| {
                if press.peek().is_some() {
                    press.set(None);
                    toggled.set(Some(std::time::Instant::now()));
                    open.set(!open());
                }
            },
            on_click: move |()| {
                let recent = toggled.peek().is_some_and(|t| t.elapsed() < Duration::from_millis(500));
                if !recent {
                    open.set(!open());
                }
            },
        }
        if let Some((dx, dy, x0, y0, _)) = press() {
            // Covers the window while the button is down, so a drag follows the pointer anywhere.
            div {
                class: "fixed inset-0 z-50 touch-none",
                "data-role": "assistant-drag",
                onpointermove: move |e: PointerEvent| {
                    let c = e.client_coordinates();
                    let dragging = press.peek().is_some_and(|p| p.4);
                    // A click wobbles a pixel or two; only a real move is a drag.
                    if dragging || (c.x - x0).hypot(c.y - y0) >= DRAG_MIN {
                        press.set(Some((dx, dy, x0, y0, true)));
                        pos.set(Some(((c.x - dx).round() as i32, (c.y - dy).round() as i32)));
                    }
                },
                onpointerup: move |_| {
                    let dragged = press.peek().is_some_and(|p| p.4);
                    press.set(None);
                    if dragged {
                        if let Some(p) = *pos.peek() {
                            save.save_bubble_pos(p);
                        }
                    } else {
                        toggled.set(Some(std::time::Instant::now()));
                        open.set(!open());
                    }
                },
            }
        }
        if open() {
            ChatBox {
                view: BoxView {
                    lines: lines(),
                    running: running(),
                    cards: cards(),
                    chats: chats(),
                    current: current(),
                    list_open: list_open(),
                    input: input(),
                    error: error(),
                    undo: undo(),
                },
                on_input: move |v| input.set(v),
                on_send: send,
                on_stop: move |()| stop.stop(),
                on_new: new_chat,
                on_toggle_list: move |()| {
                    chats.set(list.list());
                    list_open.set(!list_open());
                },
                on_open_chat: move |id| {
                    current.set(Some(id));
                    list_open.set(false);
                },
                on_decide: move |(id, d): (String, Decision)| {
                    decide.decide(&id, d);
                },
                on_undo: move |()| {
                    let Some(id) = current() else { return };
                    if let Some((_, wf)) = undo_it.last_edit(&id) {
                        match undo_it.undo(&wf) {
                            Ok(_) => {
                                if let Some(r) = reload {
                                    let mut n = r.0;
                                    *n.write() += 1;
                                }
                            }
                            Err(e) => error.set(Some(e)),
                        }
                    }
                },
                on_close: move |()| open.set(false),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::ai::models::ModelKind;
    use ahw_core::ai::provider::{ProviderError, Request, Response, ToolCall};
    use ahw_core::retention::Remover;
    use ahw_core::secrets::{MemStore, SecretStore};
    use serde_json::json;
    use std::collections::VecDeque;

    const KEY: &str = "sk-app-test-secret-4242";

    /// Answers from a script, one response per call; never the network.
    struct Script(Mutex<VecDeque<Response>>);

    impl Provider for Script {
        fn complete(&self, _: &Request) -> Result<Response, ProviderError> {
            Ok(lock(&self.0).pop_front().unwrap_or_default())
        }
    }

    fn say(text: &str) -> Response {
        Response {
            text: text.into(),
            tool_calls: vec![],
            tokens_in: 100,
            tokens_out: 20,
        }
    }

    fn call(id: &str, name: &str, input: Value) -> Response {
        Response {
            text: String::new(),
            tool_calls: vec![ToolCall {
                id: id.into(),
                name: name.into(),
                input,
            }],
            tokens_in: 100,
            tokens_out: 20,
        }
    }

    struct NoRemove;
    impl Remover for NoRemove {
        fn remove(&self, _: &Path) -> std::io::Result<()> {
            Ok(())
        }
    }

    struct Rig {
        dir: tempfile::TempDir,
        assistant: Arc<Assistant>,
        opened: Receiver<PathBuf>,
        _keep: Vec<ahw_core::context::Registration>,
    }

    fn rig(script: Vec<Response>) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        let wf = data.join("workflows").join("wf");
        std::fs::create_dir_all(&wf).unwrap();
        std::fs::write(
            wf.join("workflow.json"),
            json!({"schema_version": 1, "blocks": [
                {"id": "a", "kind": "process", "position": {"x": 0.0, "y": 0.0}},
                {"id": "b", "kind": "process", "position": {"x": 300.0, "y": 0.0}}]})
            .to_string(),
        )
        .unwrap();
        let def = ModelDef {
            id: "m1".into(),
            name: "M1".into(),
            kind: ModelKind::OpenAi,
            model_id: "fake".into(),
            endpoint: "http://127.0.0.1:1/v1".into(),
            key_env: String::new(),
            price_in: 2.0,
            price_out: 8.0,
            context_tokens: 100_000,
            max_parallel: 2,
        };
        std::fs::write(
            data.join("models.json"),
            serde_json::to_string(&[def]).unwrap(),
        )
        .unwrap();
        let ctx = Context::new();
        let mut keep = ahw_core::registry::register_builtins(&ctx).unwrap();
        keep.push(ahw_core::ai::models::provide(
            &ctx,
            &data.join("models.json"),
        ));
        let store = MemStore::default();
        store.set(&ahw_core::secrets::key_name("m1"), KEY).unwrap();
        keep.push(ahw_core::secrets::provide(&ctx, Arc::new(store)));
        keep.push(ahw_core::ai::limits::provide(&ctx));
        let settings = AssistantSettings {
            model: Some("m1".into()),
            ..AssistantSettings::default()
        };
        settings.save(data).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let host = Arc::new(AppHost::new(
            &data.join("workflows"),
            ctx.clone(),
            Hosts::default(),
            tx,
        ));
        let tools =
            Arc::new(Tools::new(ctx.clone(), data, host.clone()).with_remover(Arc::new(NoRemove)));
        let script = Arc::new(Script(Mutex::new(script.into())));
        let provider: MakeProvider = Arc::new(move |_| Ok(script.clone() as Arc<dyn Provider>));
        let assistant = Arc::new(Assistant::new(data, ctx, host, tools, provider));
        Rig {
            dir,
            assistant,
            opened: rx,
            _keep: keep,
        }
    }

    fn wait(a: &Assistant) {
        let until = std::time::Instant::now() + Duration::from_secs(10);
        while a.running().is_some() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(a.running().is_none(), "the turn did not end");
    }

    fn view(lines: Vec<Line>, running: bool, cards: Vec<Card>) -> BoxView {
        BoxView {
            lines,
            running,
            cards,
            chats: vec![],
            current: None,
            list_open: false,
            input: String::new(),
            error: None,
            undo: None,
        }
    }

    fn render_box(v: BoxView) -> String {
        #[component]
        fn Frame(v: BoxView) -> Element {
            rsx! {
                ChatBox {
                    view: v,
                    on_input: |_| {},
                    on_send: |_| {},
                    on_stop: |_| {},
                    on_new: |_| {},
                    on_toggle_list: |_| {},
                    on_open_chat: |_| {},
                    on_decide: |_| {},
                    on_undo: |_| {},
                    on_close: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { v });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn line(event: E) -> Line {
        Line { time_ms: 1, event }
    }

    #[test]
    fn as25_the_bubble_has_a_name_marks_its_state_and_stays_inside_a_small_window() {
        fn bubble(state: BubbleState, pos: Option<(i32, i32)>) -> String {
            #[component]
            fn Frame(state: BubbleState, pos: Option<(i32, i32)>) -> Element {
                rsx! { Bubble { pos, open: false, state, on_down: |_| {}, on_up: |_| {}, on_click: |_| {} } }
            }
            let mut dom = VirtualDom::new_with_props(Frame, FrameProps { state, pos });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }
        let idle = bubble(BubbleState::Idle, None);
        assert!(
            idle.contains("aria-label=\"Mở hộp chat của Trợ lý AI\""),
            "{idle}"
        );
        assert!(idle.starts_with("<button") && !idle.contains("assistant-badge"));
        assert!(idle.contains("right: 16px; bottom: 16px;"));
        let waiting = bubble(BubbleState::Waiting, None);
        assert!(waiting.contains("assistant-badge") && waiting.contains("chờ bạn xác nhận"));
        assert!(bubble(BubbleState::Running, None).contains("đang chạy"));
        // Where it was dragged to, kept inside the window whatever its size (375 px).
        let moved = bubble(BubbleState::Idle, Some((900, 700)));
        assert!(
            moved.contains("calc(100vw - 56px)") && moved.contains("calc(100vh - 56px)"),
            "{moved}"
        );
        // The box never needs more than the window has.
        let b = render_box(view(vec![], false, vec![]));
        assert!(
            b.contains("calc(100vw - 2rem)") && b.contains("calc(100vh - 6rem)"),
            "{b}"
        );
        assert!(b.contains("role=\"dialog\"") && b.contains("assistant-close"));
    }

    #[test]
    fn as25_the_position_is_saved_and_the_bubble_hides_when_switched_off() {
        let r = rig(vec![]);
        assert_eq!(r.assistant.settings().bubble_pos, None);
        r.assistant.save_bubble_pos((120, 340));
        assert_eq!(r.assistant.settings().bubble_pos, Some((120, 340)));
        assert_eq!(
            r.assistant.settings().model.as_deref(),
            Some("m1"),
            "other settings stay"
        );
        // The layer draws nothing when the bubble is off.
        let mut s = r.assistant.settings();
        s.bubble = false;
        s.save(r.dir.path()).unwrap();
        #[component]
        fn Host(a: Arc<Assistant>) -> Element {
            let (_tx, rx) = std::sync::mpsc::channel::<PathBuf>();
            use_context_provider(|| AssistantCtx {
                assistant: a.clone(),
                opened: Arc::new(Mutex::new(rx)),
            });
            rsx! { AssistantLayer { workflow: String::new(), on_open: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(
            Host,
            HostProps {
                a: r.assistant.clone(),
            },
        );
        dom.rebuild_in_place();
        assert!(!dioxus_ssr::render(&dom).contains("assistant-bubble"));
        let mut s = r.assistant.settings();
        s.bubble = true;
        s.save(r.dir.path()).unwrap();
        let mut dom = VirtualDom::new_with_props(
            Host,
            HostProps {
                a: r.assistant.clone(),
            },
        );
        dom.rebuild_in_place();
        assert!(dioxus_ssr::render(&dom).contains("assistant-bubble"));
    }

    #[test]
    fn as26_the_box_shows_every_kind_of_line_masks_keys_and_has_a_live_region() {
        let lines = vec![
            line(E::User {
                text: format!("khóa của tôi là {KEY}"),
            }),
            line(E::ToolCall {
                id: "t1".into(),
                tool: "get_workflow".into(),
                args: json!({"workflow": "wf", "note": KEY}),
                level: "read".into(),
            }),
            line(E::ToolResult {
                id: "t1".into(),
                ok: true,
                summary: format!("kết quả {KEY}"),
            }),
            line(E::Assistant {
                text: "Xong rồi".into(),
                tokens_in: 120,
                tokens_out: 30,
                cost: 0.0012,
            }),
            line(E::Error {
                text: "model báo lỗi".into(),
            }),
            line(E::Cancelled),
        ];
        let r = rig(vec![]);
        let masked = mask_lines(&r.assistant.redactor(), lines);
        let h = render_box(view(masked, true, vec![]));
        assert!(!h.contains(KEY), "a key reached the page");
        assert!(h.contains("***"));
        for role in [
            "msg-user",
            "msg-tool",
            "msg-result",
            "msg-assistant",
            "msg-error",
            "msg-cancelled",
            "msg-usage",
        ] {
            assert!(h.contains(&format!("data-role=\"{role}\"")), "{role}");
        }
        assert!(
            h.contains("<details") && h.contains("Công cụ: get_workflow"),
            "tool calls are folded"
        );
        assert!(
            h.contains("120 token vào, 30 token ra, chi phí $0.0012"),
            "{h}"
        );
        assert!(h.contains("role=\"alert\"") && h.contains("aria-live=\"polite\""));
        assert!(
            h.contains("Đang chạy")
                && h.contains("assistant-stop")
                && !h.contains("assistant-send")
        );
        assert!(
            crate::a11y::unnamed_controls(&h).is_empty(),
            "{:?}",
            crate::a11y::unnamed_controls(&h)
        );
        let idle = render_box(view(vec![], false, vec![]));
        assert!(idle.contains("assistant-send") && !idle.contains("assistant-stop"));
        assert!(idle.contains("aria-label=\"Nhắn cho Trợ lý\""));
    }

    #[test]
    fn as26_a_turn_runs_in_the_background_and_its_lines_land_in_the_chat() {
        let r = rig(vec![
            call("c1", "get_workflow", json!({"workflow": "wf"})),
            say("Có hai khối"),
        ]);
        let id = r.assistant.new_chat().unwrap();
        r.assistant
            .send(&id, "xem workflow wf", ScreenContext::default())
            .unwrap();
        // One turn at a time.
        if r.assistant.running().is_some() {
            assert!(
                r.assistant
                    .send(&id, "nữa", ScreenContext::default())
                    .unwrap_err()
                    .contains("đang trả lời")
            );
        }
        wait(&r.assistant);
        let kinds: Vec<String> = r
            .assistant
            .lines(&id)
            .iter()
            .map(|l| {
                serde_json::to_value(&l.event).unwrap()["kind"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert!(
            kinds.contains(&"tool_call".into()) && kinds.contains(&"assistant".into()),
            "{kinds:?}"
        );
        // No model chosen: the reason is shown and nothing starts.
        let mut s = r.assistant.settings();
        s.model = None;
        s.save(r.dir.path()).unwrap();
        let e = r
            .assistant
            .send(&id, "x", ScreenContext::default())
            .unwrap_err();
        assert!(e.contains("Chưa chọn model"), "{e}");
    }

    #[test]
    fn as27_a_card_names_the_work_has_named_buttons_and_hides_the_secret() {
        fn card(wants_secret: bool) -> String {
            let c = Card {
                id: "k1".into(),
                tool: "set_key".into(),
                summary: "Đặt khóa cho model m1".into(),
                args: json!({}),
                wants_secret,
            };
            render_box(view(vec![], false, vec![c]))
        }
        let plain = card(false);
        assert!(plain.contains("Đặt khóa cho model m1") && plain.contains("role=\"alertdialog\""));
        assert!(
            plain.contains("aria-label=\"Cho phép\"") && plain.contains("aria-label=\"Từ chối\"")
        );
        assert!(!plain.contains("type=\"password\""));
        let secret = card(true);
        assert!(secret.contains("type=\"password\"") && secret.contains("autocomplete=\"off\""));
        let at = secret.find("confirm-secret").unwrap();
        let tag = &secret[secret[..at].rfind('<').unwrap()..at + secret[at..].find('>').unwrap()];
        assert!(
            !tag.contains("value="),
            "the box starts empty and never carries a value: {tag}"
        );
    }

    #[test]
    fn as27_an_answer_reaches_the_agent_and_a_refusal_runs_nothing() {
        let r = rig(vec![
            call("c1", "purge", json!({"days": 7})),
            say("đã hiểu"),
        ]);
        let id = r.assistant.new_chat().unwrap();
        r.assistant
            .send(&id, "dọn dẹp", ScreenContext::default())
            .unwrap();
        let until = std::time::Instant::now() + Duration::from_secs(10);
        while r.assistant.pending().is_empty() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        let card = r.assistant.pending().remove(0);
        assert_eq!(card.tool, "purge");
        assert!(
            r.assistant.running().is_some(),
            "the turn waits for the user"
        );
        assert!(r.assistant.decide(&card.id, Decision::Deny));
        wait(&r.assistant);
        let states: Vec<String> = r
            .assistant
            .lines(&id)
            .into_iter()
            .filter_map(|l| match l.event {
                E::Confirm { state, .. } => Some(state),
                _ => None,
            })
            .collect();
        assert!(states.contains(&"denied".to_owned()), "{states:?}");
        assert!(r.assistant.pending().is_empty());
        assert!(
            !r.assistant.decide("nope", Decision::Deny),
            "an answered card is gone"
        );
    }

    #[test]
    fn as28_old_chats_are_listed_and_the_latest_replays_after_a_restart() {
        let r = rig(vec![say("một"), say("hai")]);
        let first = r.assistant.new_chat().unwrap();
        r.assistant
            .send(&first, "câu hỏi đầu", ScreenContext::default())
            .unwrap();
        wait(&r.assistant);
        std::thread::sleep(Duration::from_millis(5));
        let second = r.assistant.new_chat().unwrap();
        r.assistant
            .send(&second, "câu hỏi hai", ScreenContext::default())
            .unwrap();
        wait(&r.assistant);
        // A new Assistant over the same folder is "the app opened again".
        let list = r.assistant.list();
        assert_eq!(
            list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            [second.as_str(), first.as_str()],
            "newest first"
        );
        assert_eq!(list[0].title, "câu hỏi hai");
        let replay = r.assistant.lines(&list[0].id);
        assert!(
            replay
                .iter()
                .any(|l| matches!(&l.event, E::User { text } if text == "câu hỏi hai"))
        );
        assert!(
            replay
                .iter()
                .any(|l| matches!(&l.event, E::Assistant { text, .. } if text == "hai"))
        );
        // Another chat can be opened and carried on.
        assert!(
            r.assistant
                .lines(&first)
                .iter()
                .any(|l| matches!(&l.event, E::User { text } if text == "câu hỏi đầu"))
        );
        let h = {
            #[component]
            fn Frame(chats: Vec<SessionInfo>) -> Element {
                rsx! { ChatList { chats, current: None, on_open: |_| {} } }
            }
            let mut dom = VirtualDom::new_with_props(Frame, FrameProps { chats: list });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        assert!(
            h.contains("câu hỏi hai")
                && h.contains("câu hỏi đầu")
                && h.contains("aria-label=\"Danh sách chat cũ\"")
        );
    }

    #[test]
    fn as28_an_edit_of_the_assistant_changes_the_file_and_the_box_can_undo_it() {
        let r = rig(vec![
            call(
                "c1",
                "move_block",
                json!({"workflow": "wf", "block": "a", "x": 50.0, "y": 60.0}),
            ),
            say("đã dời"),
        ]);
        let wf = r.dir.path().join("workflows").join("wf");
        let id = r.assistant.new_chat().unwrap();
        r.assistant
            .send(&id, "dời khối a", ScreenContext::default())
            .unwrap();
        wait(&r.assistant);
        let after = ahw_core::model::Workflow::load(&wf).unwrap();
        assert_eq!(
            (after.blocks[0].position.x, after.revision > 0),
            (50.0, true),
            "the canvas reads this file"
        );
        let (what, workflow) = r.assistant.last_edit(&id).expect("an edit to undo");
        assert_eq!(workflow, "wf");
        assert_eq!(what, "dời khối a");
        assert!(r.assistant.undo("wf").unwrap());
        let back = ahw_core::model::Workflow::load(&wf).unwrap();
        assert_eq!(back.blocks[0].position.x, 0.0);
        assert!(r.opened.try_recv().is_err());
    }
}
