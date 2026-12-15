//! The assistant in the window (G5d1 D7): a floating bubble, the chat box, the confirmation
//! cards and the list of chats. The agent runs on its own thread; this file starts it, shows
//! its chat log and answers its cards. See `docs/specs/G5-khung-plugin-tro-ly/g5d1-plan.md`.
// shortcut: the assistant keeps its own `Editor` per workflow, because the canvas editors live
// in signals that other threads cannot reach (plan H3 wants them shared). A merge of a draft
// goes through that editor; the canvas reads the file again after it, the Undo of the chat box
// undoes the merge, and the canvas's own Undo starts a fresh history.
// shortcut: the redactor of the log files and of the notice bar is the one made when the app
// started; each turn masks with the keys of that moment.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use ahw_core::ai::models::{ModelDef, Models};
use ahw_core::ai::provider::Provider;
use ahw_core::assistant::agent::Agent;
use ahw_core::assistant::confirm::{Card, Decision};
use ahw_core::assistant::draft::Summary;
use ahw_core::assistant::hub::FlowHub;
use ahw_core::assistant::pool::{ChatCard, ChatInfo, ChatPool, ChatState, MakeAgent, PoolError};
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
            Err(t("assistant.no_workflow").replace("{workflow}", workflow))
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

/// The most chats the list shows; older ones are found with `ahw assistant chats`.
const LIST_MAX: usize = 50;
/// Characters of the first message that name a chat.
const NAME_MAX: usize = 40;

fn load_settings(data_dir: &Path) -> AssistantSettings {
    AssistantSettings::load(data_dir).unwrap_or_default()
}

fn models_of(ctx: &Context) -> Vec<ModelDef> {
    let models = ctx.service::<Models>("ai.models");
    models.and_then(|m| m.list().ok()).unwrap_or_default()
}

/// Every key that exists now, to be masked in what the chat shows and keeps.
fn redactor_of(ctx: &Context) -> Arc<Redactor> {
    let store = secrets::store(ctx);
    Arc::new(Redactor::collect(
        &models_of(ctx),
        |n| std::env::var(n).ok(),
        store.as_deref(),
        &[],
    ))
}

/// The name a chat gets from its first message; keys are masked before the cut, so no half key stays.
fn name_of(r: &Redactor, text: &str) -> String {
    let one_line = r
        .redact(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    one_line.chars().take(NAME_MAX).collect()
}

fn names_path(data_dir: &Path) -> PathBuf {
    data_dir.join("assistant").join("chat-names.json")
}

/// The names the user gave to chats; a missing or broken file means no names.
fn load_names(data_dir: &Path) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(names_path(data_dir)).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

fn save_names(data_dir: &Path, names: &BTreeMap<String, String>) -> Result<(), String> {
    let path = names_path(data_dir);
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(names).map_err(|e| e.to_string())?;
    ahw_core::store::write_atomic(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Makes the agent of one turn of one chat: the model, the key masks and the chat's own flow.
fn maker(data_dir: PathBuf, ctx: Context, tools: Arc<Tools>, provider: MakeProvider) -> MakeAgent {
    Arc::new(move |parts| {
        let settings = load_settings(&data_dir);
        let model = settings.model.clone().filter(|m| !m.is_empty());
        let def = (models_of(&ctx).into_iter())
            .find(|m| Some(&m.id) == model.as_ref())
            .ok_or_else(|| t("assistant.no_model").to_owned())?;
        let provider = provider(&def)?;
        let redactor = redactor_of(&ctx);
        let tools = Arc::new(Tools::clone(&tools).with_flow(Arc::clone(&parts.flow)));
        let log = parts.log.with_redactor(Arc::clone(&redactor));
        Ok(
            Agent::new(ctx.clone(), &data_dir, tools, def, provider, settings, log)
                .with_flow(parts.flow)
                .with_redactor(redactor)
                .with_confirmer(parts.confirmer),
        )
    })
}

/// What a draft changed, for its card in the box.
#[derive(Debug, Clone, PartialEq)]
pub struct DraftView {
    pub chat: String,
    pub chat_name: String,
    /// The folder name of the workflow.
    pub workflow: String,
    pub changes: usize,
    pub summary: Summary,
    /// Why the last "Gộp" did nothing, ready to show.
    pub blocked: Option<String>,
}

/// Starts turns of the agent and answers for the window; no drawing in here.
pub struct Assistant {
    data_dir: PathBuf,
    ctx: Context,
    host: Arc<AppHost>,
    pool: ChatPool,
    /// The names the user gave, by chat id; kept in `assistant/chat-names.json`.
    names: Mutex<BTreeMap<String, String>>,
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
        let hub = FlowHub::new(ctx.clone(), PortTypes::default());
        // A merge goes through the editor of the host, the one the Undo of the box reaches.
        let (weak, merger) = (Arc::downgrade(&hub), Arc::clone(&host));
        hub.set_merge_hook(move |dir| {
            let name = dir.file_name().and_then(|n| n.to_str());
            if let (Some(hub), Some(name)) = (weak.upgrade(), name)
                && let Ok(editor) = merger.editor(name)
            {
                hub.attach(dir, editor);
            }
        });
        let redactor = redactor_of(&ctx);
        let sessions = Sessions::new(data_dir).with_redactor(Arc::clone(&redactor));
        let make = maker(data_dir.to_owned(), ctx.clone(), tools, provider);
        let pool = ChatPool::new(sessions, hub, make).with_redactor(redactor);
        // A turn the app was closed in gets its line; its draft stays (G5d2 J17).
        let _ = pool.recover();
        let me = Self {
            data_dir: data_dir.to_owned(),
            ctx,
            host,
            pool,
            names: Mutex::new(load_names(data_dir)),
        };
        me.name_all();
        me
    }

    /// Gives every chat its name: the one the user chose, else the start of its first message.
    fn name_all(&self) {
        let custom = lock(&self.names).clone();
        let r = self.redactor();
        for info in self.list() {
            let name = custom.get(&info.id).cloned();
            let name = name.unwrap_or_else(|| name_of(&r, &info.title));
            if !name.is_empty() {
                self.pool.rename(&info.id, &name);
            }
        }
    }

    /// The provider the app uses: the key comes from the variable or the key store.
    pub fn real_provider(ctx: Context, data_dir: PathBuf) -> MakeProvider {
        Arc::new(move |def| {
            ahw_core::ai::provider_for(Some(&ctx), def, &data_dir).map_err(|e| e.to_string())
        })
    }

    pub fn settings(&self) -> AssistantSettings {
        load_settings(&self.data_dir)
    }

    pub fn save_bubble_pos(&self, pos: (i32, i32)) {
        let mut s = self.settings();
        s.bubble_pos = Some(pos);
        // shortcut: printed only, like the other settings files, until the bell can show it.
        if let Err(e) = s.save(&self.data_dir) {
            eprintln!("assistant/settings.json: {e}");
        }
    }

    /// Every key that exists now, to be masked in what the chat shows and keeps.
    pub fn redactor(&self) -> Arc<Redactor> {
        redactor_of(&self.ctx)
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

    /// A chat that is running a turn (or waits for an answer), if any; the tests wait on it.
    #[cfg(test)]
    pub fn running(&self) -> Option<String> {
        self.pool.active().into_iter().next().map(|(id, _)| id)
    }

    /// The chats that run a turn now, each with its state (running, or waiting for the user).
    pub fn active(&self) -> Vec<(String, ChatState)> {
        self.pool.active()
    }

    /// The chats for the list, newest first, at most [`LIST_MAX`].
    pub fn chats(&self) -> Vec<ChatInfo> {
        let mut chats = self.pool.list().unwrap_or_default();
        chats.truncate(LIST_MAX);
        for c in &mut chats {
            if c.name == c.id {
                c.name = t("assistant.chat_untitled").to_owned();
            }
        }
        chats
    }

    /// Gives chat `id` the name the user typed; empty goes back to the start of its first message.
    pub fn rename(&self, id: &str, name: &str) -> Result<(), String> {
        let name = self.redactor().redact(name);
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut names = lock(&self.names);
        let shown = if name.is_empty() {
            names.remove(id);
            let title = self.list().into_iter().find(|c| c.id == id);
            title.map_or_else(String::new, |c| name_of(&self.redactor(), &c.title))
        } else {
            names.insert(id.to_owned(), name.clone());
            name
        };
        if !shown.is_empty() {
            self.pool.rename(id, &shown);
        }
        save_names(&self.data_dir, &names)
    }

    /// Every card that waits, each with the chat it belongs to.
    pub fn pending_cards(&self) -> Vec<ChatCard> {
        self.pool.pending_cards()
    }

    /// The waiting cards without their chats.
    #[cfg(test)]
    pub fn pending(&self) -> Vec<Card> {
        self.pool
            .pending_cards()
            .into_iter()
            .map(|c| c.card)
            .collect()
    }

    /// Answers the card `card` of chat `chat`: card ids are only unique inside one chat.
    pub fn decide_in(&self, chat: &str, card: &str, decision: Decision) -> bool {
        self.pool.decide(chat, card, decision)
    }

    /// Answers the first waiting card with this id, whatever chat it is in.
    pub fn decide(&self, card: &str, decision: Decision) -> bool {
        let waiting = (self.pool.pending_cards().into_iter()).find(|c| c.card.id == card);
        waiting.is_some_and(|c| self.pool.decide(&c.chat, card, decision))
    }

    /// Stops the turn of chat `id` and no other.
    pub fn stop(&self, id: &str) -> bool {
        self.pool.stop(id)
    }

    /// Starts one turn of chat `id` on its own thread. The error says why not, ready to show;
    /// the caller keeps the text in the box then.
    pub fn send(&self, id: &str, text: &str, screen: ScreenContext) -> Result<(), String> {
        let first = !self
            .lines(id)
            .iter()
            .any(|l| matches!(l.event, E::User { .. }));
        if first && !lock(&self.names).contains_key(id) {
            self.pool.rename(id, &name_of(&self.redactor(), text));
        }
        let screen = Some(screen);
        self.pool.start_turn(id, text, screen).map_err(|e| match e {
            PoolError::Full { max, .. } => t("assistant.full").replace("{max}", &max.to_string()),
            PoolError::Busy(_) => t("assistant.busy").to_owned(),
            other => other.to_string(),
        })
    }

    /// The name of chat `id`: the user's, else the start of its first message.
    fn chat_name(&self, id: &str) -> String {
        if let Some(n) = lock(&self.names).get(id) {
            return n.clone();
        }
        let r = self.redactor();
        let first = self.lines(id).into_iter().find_map(|l| match l.event {
            E::User { text } => Some(name_of(&r, &text)),
            _ => None,
        });
        first.unwrap_or_else(|| t("assistant.chat_untitled").to_owned())
    }

    /// The drafts of chat `id` that are not merged yet, one per workflow.
    pub fn drafts(&self, id: &str) -> Vec<DraftView> {
        let name = self.chat_name(id);
        (self.pool.drafts(id).into_iter())
            .map(|(dir, changes, summary)| DraftView {
                chat: id.to_owned(),
                chat_name: name.clone(),
                workflow: dir
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                changes,
                summary,
                blocked: None,
            })
            .collect()
    }

    fn flow_dir(&self, workflow: &str) -> PathBuf {
        self.data_dir.join("workflows").join(workflow)
    }

    /// The "Gộp" button: merges the draft of `workflow` of chat `chat`. The number of changes
    /// merged, or why nothing was (the draft stays then).
    pub fn merge_draft(&self, chat: &str, workflow: &str) -> Result<usize, String> {
        match self.pool.merge(chat, &self.flow_dir(workflow)) {
            Ok(Some(merged)) => Ok(merged.n_changes),
            Ok(None) => Err(t("assistant.draft_none").replace("{workflow}", workflow)),
            Err(blocked) => Err(blocked.reason),
        }
    }

    /// The "Bỏ nháp" button.
    pub fn discard_draft(&self, chat: &str, workflow: &str) -> bool {
        self.pool.discard(chat, &self.flow_dir(workflow))
    }

    /// The label of the step the Undo of the box takes back: a merge says so, an edit made
    /// straight on the workflow says what it did.
    pub fn undo_words(&self, id: &str) -> Option<(String, String)> {
        let (words, workflow) = self.last_edit(id)?;
        let editor = self.host.editor(&workflow).ok()?;
        let label = lock(&editor).history().undo_label().map(str::to_owned);
        let label = label.filter(|l| l.starts_with(ahw_core::assistant::hub::MERGE_LABEL));
        Some((label.unwrap_or(words), workflow))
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
    let words = match tool {
        "add_block" => t("assistant.edit_add_block"),
        "remove_block" => t("assistant.edit_remove_block"),
        "move_block" => t("assistant.edit_move_block"),
        "rename_block" => t("assistant.edit_rename_block"),
        "connect" => t("assistant.edit_connect"),
        "disconnect" => t("assistant.edit_disconnect"),
        "set_block_config" => t("assistant.edit_set_block_config"),
        "assign_model" => t("assistant.edit_assign_model"),
        other => return other.to_owned(),
    };
    ["kind", "block", "from", "to", "model"]
        .iter()
        .fold(words.to_owned(), |w, k| {
            w.replace(&format!("{{{k}}}"), arg(k))
        })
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
    /// Chats that run a turn now; the badge shows the number.
    #[props(default)]
    count: usize,
    on_down: EventHandler<PointerEvent>,
    on_up: EventHandler<()>,
    on_click: EventHandler<()>,
) -> Element {
    let label = match state {
        BubbleState::Idle => t("assistant.bubble").to_owned(),
        BubbleState::Running => t("assistant.bubble_busy").to_owned(),
        BubbleState::Waiting => t("assistant.bubble_wait").to_owned(),
    };
    let label = if count > 0 {
        format!(
            "{label}, {}",
            t("assistant.bubble_n").replace("{n}", &count.to_string())
        )
    } else {
        label
    };
    let name = match state {
        BubbleState::Idle => "idle",
        BubbleState::Running => "running",
        BubbleState::Waiting => "waiting",
    };
    rsx! {
        button {
            class: "fixed z-30 flex h-12 w-12 touch-none items-center justify-center rounded-full border border-[var(--border-c)] bg-[var(--accent)] text-lg text-[var(--on-accent)] shadow-lg",
            style: bubble_style(pos),
            r#type: "button",
            "data-role": "assistant-bubble",
            "data-state": name,
            "aria-label": label.clone(),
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
                    if count > 0 { "{count}" } else if state != BubbleState::Waiting { "…" }
                    if state == BubbleState::Waiting { "!" }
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
        // The bar is drawn by `Transcript`, after the last line it took the place of.
        E::Summary { .. } => rsx! {},
        E::SystemNote { text } => {
            rsx! { p { class: "text-xs text-[var(--text-muted)]", "data-role": "msg-note", {text.clone()} } }
        }
        E::Context { .. } => rsx! {},
    }
}

/// Where the bars "Đã tóm tắt N tin cũ" go: after the last line each summary took the place of,
/// with the number of messages up to there. The lines themselves all stay in the chat.
fn summary_bars(lines: &[Line]) -> BTreeMap<usize, usize> {
    let mut bars = BTreeMap::new();
    for l in lines {
        if let E::Summary { upto, .. } = l.event {
            let at = upto.min(lines.len().saturating_sub(1));
            let said = lines[..=at]
                .iter()
                .filter(|l| matches!(l.event, E::User { .. } | E::Assistant { .. }))
                .count();
            bars.insert(at, said);
        }
    }
    bars
}

#[component]
pub fn Transcript(lines: Vec<Line>) -> Element {
    let bars = summary_bars(&lines);
    rsx! {
        div {
            class: "flex min-h-[4rem] flex-1 flex-col gap-2 overflow-y-auto p-3",
            role: "log",
            "aria-live": "polite",
            "aria-label": t("assistant.messages"),
            "data-role": "assistant-messages",
            if lines.is_empty() {
                p { class: "text-sm text-[var(--text-muted)]", {t("assistant.empty")} }
            }
            for (i, line) in lines.iter().enumerate() {
                div { key: "{i}", {row(line)} }
                if let Some(n) = bars.get(&i) {
                    div {
                        class: "flex items-center gap-2 text-center text-xs text-[var(--text-muted)]",
                        role: "separator",
                        "aria-label": t("assistant.summarised").replace("{n}", &n.to_string()),
                        "data-role": "msg-summary",
                        span { class: "h-px flex-1 bg-[var(--border-c)]" }
                        {t("assistant.summarised").replace("{n}", &n.to_string())}
                        span { class: "h-px flex-1 bg-[var(--border-c)]" }
                    }
                }
            }
        }
    }
}

#[component]
pub fn ConfirmCard(
    card: Card,
    on_decide: EventHandler<Decision>,
    /// The chat that asks, when there are several.
    chat_name: Option<String>,
) -> Element {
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
            if let Some(name) = chat_name {
                p { class: "text-xs text-[var(--text-muted)]", "data-role": "confirm-chat", {t("assistant.confirm_chat").replace("{name}", &name)} }
            }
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

/// How a chat is doing, in words (the state is never only a colour).
fn state_words(c: &ChatInfo) -> String {
    let state = match c.state {
        ChatState::Idle => t("assistant.chat_idle"),
        ChatState::Running => t("assistant.chat_running"),
        ChatState::WaitingConfirm => t("assistant.chat_waiting"),
    };
    if c.has_draft {
        format!("{state} · {}", t("assistant.chat_draft"))
    } else {
        state.to_owned()
    }
}

/// The chats with their state, each one a button to open it and, while it runs, its own Stop.
#[component]
pub fn ChatRows(
    chats: Vec<ChatInfo>,
    current: Option<String>,
    on_open: EventHandler<String>,
    on_stop: EventHandler<String>,
) -> Element {
    rsx! {
        ul { class: "max-h-24 shrink-0 overflow-y-auto border-b border-[var(--border-c)] p-1 text-sm", "aria-label": t("assistant.chats_label"), "data-role": "chat-rows",
            if chats.is_empty() {
                li { class: "px-2 py-1 text-[var(--text-muted)]", {t("assistant.no_chats")} }
            }
            for c in chats {
                li { key: "{c.id}", class: "flex items-center gap-1",
                    button {
                        class: "flex min-w-0 flex-1 flex-col rounded px-2 py-1 text-left hover:bg-[var(--surface-2)]",
                        r#type: "button",
                        "data-role": "chat-item",
                        "data-state": match c.state {
                            ChatState::Idle => "idle",
                            ChatState::Running => "running",
                            ChatState::WaitingConfirm => "waiting",
                        },
                        "aria-current": if current.as_deref() == Some(c.id.as_str()) { "true" } else { "false" },
                        onclick: {
                            let id = c.id.clone();
                            move |_| on_open.call(id.clone())
                        },
                        span { class: "truncate", {c.name.clone()} }
                        span { class: "text-xs text-[var(--text-muted)]", "data-role": "chat-state", {state_words(&c)} }
                    }
                    if c.state != ChatState::Idle {
                        button {
                            class: "shrink-0 rounded border border-[var(--border-c)] px-2 py-1 text-xs",
                            r#type: "button",
                            "data-role": "chat-stop",
                            "aria-label": t("assistant.chat_stop").replace("{name}", &c.name),
                            onclick: {
                                let id = c.id.clone();
                                move |_| on_stop.call(id.clone())
                            },
                            {t("assistant.stop")}
                        }
                    }
                }
            }
        }
    }
}

/// "Đổi tên" of the chat on screen: a button that opens a small form.
#[component]
pub fn RenameChat(id: String, name: String, on_rename: EventHandler<(String, String)>) -> Element {
    let mut editing = use_signal(|| false);
    let mut text = use_signal(String::new);
    let start = name.clone();
    let save_id = id.clone();
    rsx! {
        div { class: "flex shrink-0 items-center gap-1 border-b border-[var(--border-c)] px-2 py-1 text-xs",
            if editing() {
                input {
                    class: "min-w-0 flex-1 rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1",
                    r#type: "text",
                    "aria-label": t("assistant.rename_label"),
                    "data-role": "chat-rename-input",
                    value: text(),
                    oninput: move |e| text.set(e.value()),
                    onkeydown: {
                        let id = id.clone();
                        move |e| match e.key() {
                            Key::Enter => {
                                on_rename.call((id.clone(), text.peek().clone()));
                                editing.set(false);
                            }
                            Key::Escape => {
                                // Closes the form only, not the box.
                                e.stop_propagation();
                                editing.set(false);
                            }
                            _ => {}
                        }
                    },
                }
                button {
                    class: "rounded bg-[var(--accent)] px-2 py-1 text-[var(--on-accent)]",
                    r#type: "button",
                    "data-role": "chat-rename-save",
                    onclick: move |_| {
                        on_rename.call((save_id.clone(), text.peek().clone()));
                        editing.set(false);
                    },
                    {t("assistant.rename_save")}
                }
                button {
                    class: "rounded border border-[var(--border-c)] px-2 py-1",
                    r#type: "button",
                    "data-role": "chat-rename-cancel",
                    onclick: move |_| editing.set(false),
                    {t("assistant.rename_cancel")}
                }
            } else {
                span { class: "min-w-0 flex-1 truncate text-[var(--text-muted)]", "data-role": "chat-current", {name} }
                button {
                    class: "rounded border border-[var(--border-c)] px-2 py-1",
                    r#type: "button",
                    "data-role": "chat-rename",
                    onclick: move |_| {
                        text.set(start.clone());
                        editing.set(true);
                    },
                    {t("assistant.rename")}
                }
            }
        }
    }
}

/// The draft of a chat that is not merged yet: what it changed, and the two ways out.
#[component]
pub fn DraftCard(
    draft: DraftView,
    on_merge: EventHandler<(String, String)>,
    on_discard: EventHandler<(String, String)>,
) -> Element {
    let s = &draft.summary;
    let groups = [
        ("assistant.draft_blocks_added", &s.blocks_added),
        ("assistant.draft_blocks_removed", &s.blocks_removed),
        ("assistant.draft_wires_added", &s.wires_added),
        ("assistant.draft_wires_removed", &s.wires_removed),
        ("assistant.draft_values", &s.values_changed),
    ];
    let title = t("assistant.draft_title")
        .replace("{chat}", &draft.chat_name)
        .replace("{workflow}", &draft.workflow)
        .replace("{n}", &draft.changes.to_string());
    let merge = (draft.chat.clone(), draft.workflow.clone());
    let discard = merge.clone();
    rsx! {
        section {
            class: "m-3 rounded-lg border border-[var(--accent)] p-3 text-sm",
            role: "group",
            "aria-label": t("assistant.draft_group"),
            "data-role": "draft-card",
            h3 { class: "font-medium", "data-role": "draft-title", {title} }
            ul { class: "mt-1 text-xs", "data-role": "draft-summary",
                for (key, items) in groups {
                    if !items.is_empty() {
                        li { key: "{key}", span { class: "font-medium", {t(key)} ": " } {items.join(", ")} }
                    }
                }
            }
            if let Some(why) = draft.blocked.clone() {
                p { class: "mt-2 text-xs text-[var(--err)]", role: "alert", "data-role": "draft-blocked", {why} }
            }
            div { class: "mt-3 flex gap-2",
                button {
                    class: "rounded bg-[var(--accent)] px-3 py-1 text-[var(--on-accent)]",
                    r#type: "button",
                    "data-role": "draft-merge",
                    "aria-label": t("assistant.draft_merge_label").replace("{workflow}", &draft.workflow),
                    onclick: move |_| on_merge.call(merge.clone()),
                    {t("assistant.draft_merge")}
                }
                button {
                    class: "rounded border border-[var(--border-c)] px-3 py-1",
                    r#type: "button",
                    "data-role": "draft-discard",
                    "aria-label": t("assistant.draft_discard_label").replace("{workflow}", &draft.workflow),
                    onclick: move |_| on_discard.call(discard.clone()),
                    {t("assistant.draft_discard")}
                }
            }
        }
    }
}

/// What the box shows besides [`BoxView`] when several chats can run (G5d2 M8).
#[derive(Clone, PartialEq)]
pub struct MultiView {
    pub chats: Vec<ChatInfo>,
    /// The drafts of the chat on screen.
    pub drafts: Vec<DraftView>,
    /// Every card that waits, with the chat that asks.
    pub cards: Vec<ChatCard>,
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
    /// Set when several chats can run: the list with states, the drafts, named cards.
    multi: Option<MultiView>,
    #[props(default)] on_stop_chat: EventHandler<String>,
    #[props(default)] on_rename: EventHandler<(String, String)>,
    #[props(default)] on_decide_chat: EventHandler<(String, String, Decision)>,
    #[props(default)] on_merge: EventHandler<(String, String)>,
    #[props(default)] on_discard: EventHandler<(String, String)>,
) -> Element {
    let current_name = multi.as_ref().and_then(|m| {
        let id = view.current.as_deref()?;
        m.chats
            .iter()
            .find(|c| c.id == id)
            .map(|c| (id.to_owned(), c.name.clone()))
    });
    rsx! {
        section {
            class: "fixed bottom-20 right-4 z-30 flex flex-col overflow-hidden rounded-xl border border-[var(--border-c)] bg-[var(--surface)] shadow-xl",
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
                    if multi.is_some() { {t("assistant.chats")} } else { {t("assistant.history")} }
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
                if let Some(m) = multi.clone() {
                    ChatRows {
                        chats: m.chats,
                        current: view.current.clone(),
                        on_open: move |id| on_open_chat.call(id),
                        on_stop: move |id| on_stop_chat.call(id),
                    }
                } else {
                    ChatList {
                        chats: view.chats.clone(),
                        current: view.current.clone(),
                        on_open: move |id| on_open_chat.call(id),
                    }
                }
            }
            if let Some((id, name)) = current_name {
                RenameChat { key: "{id}", id, name, on_rename }
            }
            Transcript { lines: view.lines.clone() }
            // Drafts and cards share one strip that takes its content height and only shrinks (and scrolls)
            // when the box runs out of room, so Gộp and Cho phép stay visible; the error (capped) and the
            // undo line are one line each, so the input row stays inside the box at 375 x 700.
            div { class: "flex min-h-0 flex-col overflow-y-auto",
                if let Some(m) = multi.clone() {
                    for d in m.drafts {
                        DraftCard { key: "{d.chat}/{d.workflow}", draft: d, on_merge, on_discard }
                    }
                    for c in m.cards {
                        ConfirmCard {
                            key: "{c.chat}/{c.card.id}",
                            card: c.card.clone(),
                            chat_name: Some(c.chat_name.clone()),
                            on_decide: {
                                let (chat, id) = (c.chat.clone(), c.card.id.clone());
                                move |d| on_decide_chat.call((chat.clone(), id.clone(), d))
                            },
                        }
                    }
                }
                for card in view.cards.clone() {
                    ConfirmCard {
                        key: "{card.id}",
                        card: card.clone(),
                        chat_name: None,
                        on_decide: {
                            let id = card.id.clone();
                            move |d| on_decide.call((id.clone(), d))
                        },
                    }
                }
            }
            if let Some(e) = view.error.clone() {
                p { class: "max-h-12 shrink-0 overflow-y-auto px-3 text-sm text-[var(--err)]", role: "alert", "data-role": "assistant-error", {e} }
            }
            if let Some(what) = view.undo.clone() {
                button {
                    class: "mx-3 mb-1 shrink-0 truncate rounded border border-[var(--border-c)] px-2 py-1 text-left text-xs",
                    r#type: "button",
                    "data-role": "assistant-undo",
                    onclick: move |_| on_undo.call(()),
                    {t("assistant.undo").replace("{what}", &what)}
                }
            }
            div { class: "flex shrink-0 items-end gap-2 border-t border-[var(--border-c)] p-2",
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
    // The canvases read their file again.
    let bump = move || {
        if let Some(r) = reload {
            let mut n = r.0;
            *n.write() += 1;
        }
    };
    let first = assistant.clone();
    let mut settings = use_signal(move || first.settings());
    let mut open = use_signal(|| false);
    close_on_escape(open);
    let mut chats = use_signal(Vec::<ChatInfo>::new);
    let mut current = use_signal(|| None::<String>);
    let mut lines = use_signal(Vec::<Line>::new);
    let mut cards = use_signal(Vec::<ChatCard>::new);
    let mut active = use_signal(Vec::<(String, ChatState)>::new);
    let mut drafts = use_signal(Vec::<DraftView>::new);
    // Why the last "Gộp" of a draft did nothing, by (chat, workflow).
    let mut blocked = use_signal(HashMap::<(String, String), String>::new);
    let mut undo = use_signal(|| None::<String>);
    let mut input = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut list_open = use_signal(|| true);
    // The list and the drafts are read from disk: slowly, or at once after a button changed them.
    let mut fresh = use_signal(|| true);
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
            let mut tick = 0u32;
            let mut was_busy = 0usize;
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
                        bump();
                    }
                    if *lines.peek() != got {
                        lines.set(got);
                    }
                    let u = a.undo_words(&id).map(|(what, _)| what);
                    if *undo.peek() != u {
                        undo.set(u);
                    }
                }
                let now = a.pending_cards();
                if *cards.peek() != now {
                    cards.set(now);
                }
                let busy = a.active();
                // A turn ended: it may have merged its draft into a workflow.
                if busy.len() < was_busy {
                    bump();
                    fresh.set(true);
                }
                was_busy = busy.len();
                if *active.peek() != busy {
                    active.set(busy);
                }
                if *open.peek() && (tick.is_multiple_of(4) || *fresh.peek()) {
                    fresh.set(false);
                    let list = a.chats();
                    if *chats.peek() != list {
                        chats.set(list);
                    }
                    let mut mine = a.drafts(&id);
                    for d in &mut mine {
                        let key = (d.chat.clone(), d.workflow.clone());
                        d.blocked = blocked.peek().get(&key).cloned();
                    }
                    if *drafts.peek() != mine {
                        drafts.set(mine);
                    }
                }
                tick = tick.wrapping_add(1);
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
    let busy_now = active.read().len();
    let state = if active
        .read()
        .iter()
        .any(|(_, s)| *s == ChatState::WaitingConfirm)
    {
        BubbleState::Waiting
    } else if busy_now > 0 {
        BubbleState::Running
    } else {
        BubbleState::Idle
    };
    let current_running = current
        .read()
        .as_ref()
        .is_some_and(|id| active.read().iter().any(|(c, _)| c == id));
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
                    fresh.set(true);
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
                error.set(None);
                fresh.set(true);
            }
            Err(e) => error.set(Some(e)),
        }
    };
    let stop = assistant.clone();
    let stop_one = assistant.clone();
    let decide = assistant.clone();
    let undo_it = assistant.clone();
    let save = assistant.clone();
    let rename = assistant.clone();
    let merge = assistant.clone();
    let discard = assistant.clone();
    rsx! {
        Bubble {
            pos: pos(),
            open: open(),
            state,
            count: busy_now,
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
                    running: current_running,
                    cards: Vec::new(),
                    chats: Vec::new(),
                    current: current(),
                    list_open: list_open(),
                    input: input(),
                    error: error(),
                    undo: undo(),
                },
                multi: MultiView { chats: chats(), drafts: drafts(), cards: cards() },
                on_input: move |v| input.set(v),
                on_send: send,
                on_stop: move |()| {
                    if let Some(id) = current() {
                        stop.stop(&id);
                    }
                },
                on_stop_chat: move |id: String| {
                    stop_one.stop(&id);
                    fresh.set(true);
                },
                on_new: new_chat,
                on_toggle_list: move |()| {
                    list_open.set(!list_open());
                    fresh.set(true);
                },
                on_open_chat: move |id| {
                    current.set(Some(id));
                    lines.set(Vec::new());
                    error.set(None);
                    fresh.set(true);
                },
                on_rename: move |(id, name): (String, String)| {
                    match rename.rename(&id, &name) {
                        Ok(()) => error.set(None),
                        Err(e) => error.set(Some(e)),
                    }
                    fresh.set(true);
                },
                on_decide: move |(id, d): (String, Decision)| {
                    decide.decide(&id, d);
                },
                on_decide_chat: {
                    let a = assistant.clone();
                    move |(chat, card, d): (String, String, Decision)| {
                        a.decide_in(&chat, &card, d);
                    }
                },
                on_merge: move |(chat, wf): (String, String)| {
                    match merge.merge_draft(&chat, &wf) {
                        Ok(_) => {
                            blocked.write().remove(&(chat, wf));
                            bump();
                        }
                        Err(why) => {
                            blocked.write().insert((chat, wf), why);
                        }
                    }
                    fresh.set(true);
                },
                on_discard: move |(chat, wf): (String, String)| {
                    discard.discard_draft(&chat, &wf);
                    blocked.write().remove(&(chat, wf));
                    fresh.set(true);
                },
                on_undo: move |()| {
                    let Some(id) = current() else { return };
                    if let Some((_, wf)) = undo_it.last_edit(&id) {
                        match undo_it.undo(&wf) {
                            Ok(_) => bump(),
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
        let script = Arc::new(Script(Mutex::new(script.into())));
        rig_with(Arc::new(move |_| Ok(script.clone() as Arc<dyn Provider>)))
    }

    fn rig_with(provider: MakeProvider) -> Rig {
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
        assert_eq!(what, "dời module a");
        assert!(r.assistant.undo("wf").unwrap());
        let back = ahw_core::model::Workflow::load(&wf).unwrap();
        assert_eq!(back.blocks[0].position.x, 0.0);
        assert!(r.opened.try_recv().is_err());
    }

    // ---- G5d2 M8: many chats, the draft card, the summary bar ----------------------------

    /// A model that answers only when the test lets it, so turns stay running.
    struct Gate(Arc<(Mutex<bool>, std::sync::Condvar)>);

    impl Gate {
        fn open(&self) {
            *lock(&self.0.0) = true;
            self.0.1.notify_all();
        }
    }

    impl Provider for Gate {
        fn complete(&self, req: &Request) -> Result<Response, ProviderError> {
            let mut open = lock(&self.0.0);
            while !*open {
                open = self.0.1.wait(open).unwrap_or_else(|e| e.into_inner());
            }
            // Asks for a tool first, so a stop is seen between the two steps of the turn.
            let answered = matches!(
                req.messages.last(),
                Some(ahw_core::ai::provider::Message::Tool { .. })
            );
            Ok(if answered {
                say("xong")
            } else {
                call("g", "get_workflow", json!({"workflow": "wf"}))
            })
        }
    }

    fn gated() -> (Rig, Arc<Gate>) {
        let gate = Arc::new(Gate(Arc::default()));
        let g = gate.clone();
        (
            rig_with(Arc::new(move |_| Ok(g.clone() as Arc<dyn Provider>))),
            gate,
        )
    }

    fn until(what: &str, mut ready: impl FnMut() -> bool) {
        let end = std::time::Instant::now() + Duration::from_secs(10);
        while !ready() {
            assert!(std::time::Instant::now() < end, "timed out: {what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn multi_box(view: BoxView, multi: MultiView) -> String {
        #[component]
        fn Frame(view: BoxView, multi: MultiView) -> Element {
            rsx! { ChatBox { view, multi, on_input: |_| {}, on_send: |_| {}, on_stop: |_| {}, on_new: |_| {}, on_toggle_list: |_| {}, on_open_chat: |_| {}, on_decide: |_| {}, on_undo: |_| {}, on_close: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { view, multi });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn ad35_the_list_names_each_chat_stops_one_and_turns_back_the_fourth() {
        let (r, gate) = gated();
        let a = &r.assistant;
        let long = "việc số một với một câu dài hơn bốn mươi ký tự để cắt bớt";
        let ids: Vec<String> = (0..4).map(|_| a.new_chat().unwrap()).collect();
        assert_eq!(
            a.chats()[0].name,
            "Chat mới",
            "an empty chat is named Chat mới"
        );
        for (i, id) in ids.iter().take(3).enumerate() {
            let text = if i == 0 {
                long.to_owned()
            } else {
                format!("việc số {i}")
            };
            a.send(id, &text, ScreenContext::default()).unwrap();
        }
        until("three turns running", || a.active().len() == 3);
        // The fourth is turned back, says so, and nothing of it is written.
        let err = a
            .send(&ids[3], "tin thứ tư", ScreenContext::default())
            .unwrap_err();
        assert!(err.contains("đủ 3 cuộc đang chạy"), "{err}");
        assert!(a.lines(&ids[3]).is_empty());
        let shown = multi_box(
            BoxView {
                input: "tin thứ tư".into(),
                error: Some(err),
                ..view(vec![], false, vec![])
            },
            MultiView {
                chats: a.chats(),
                drafts: vec![],
                cards: vec![],
            },
        );
        assert!(
            shown.contains("tin thứ tư") && shown.contains("đủ 3 cuộc đang chạy"),
            "{shown}"
        );
        // Names: the first 40 characters of the first message; states in words, not colour.
        let chats = a.chats();
        let name = |id: &str| chats.iter().find(|c| c.id == id).unwrap().name.clone();
        assert_eq!(name(&ids[0]), long.chars().take(40).collect::<String>());
        assert_eq!(name(&ids[1]), "việc số 1");
        assert!(
            chats
                .iter()
                .filter(|c| c.state == ChatState::Running)
                .count()
                == 3
        );
        let list = multi_box(
            BoxView {
                list_open: true,
                ..view(vec![], false, vec![])
            },
            MultiView {
                chats: chats.clone(),
                drafts: vec![],
                cards: vec![],
            },
        );
        assert_eq!(list.matches("data-role=\"chat-stop\"").count(), 3, "{list}");
        assert!(
            list.contains("Đang chạy") && list.contains("Nghỉ"),
            "{list}"
        );
        assert!(
            list.contains("aria-label=\"Dừng cuộc «việc số 1»\""),
            "{list}"
        );
        // The bubble counts the running chats and marks a chat that waits.
        #[component]
        fn Frame(state: BubbleState, count: usize) -> Element {
            rsx! { Bubble { pos: None, open: false, state, count, on_down: |_| {}, on_up: |_| {}, on_click: |_| {} } }
        }
        let bubble = |state, count| {
            let mut dom = VirtualDom::new_with_props(Frame, FrameProps { state, count });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let b = bubble(BubbleState::Running, 3);
        assert!(b.contains("3 cuộc đang chạy") && b.contains(">3<"), "{b}");
        let b = bubble(BubbleState::Waiting, 2);
        assert!(
            b.contains("2!") || (b.contains(">2") && b.contains("!")),
            "{b}"
        );
        assert!(!bubble(BubbleState::Idle, 0).contains("assistant-badge"));
        // Stop ends that chat only.
        assert!(a.stop(&ids[1]));
        assert!(!a.stop(&ids[3]), "an idle chat has nothing to stop");
        gate.open();
        until("every turn ended", || a.active().is_empty());
        let ended = |id: &str| a.lines(id).into_iter().map(|l| l.event).collect::<Vec<_>>();
        assert!(
            ended(&ids[1]).contains(&E::Cancelled),
            "{:?}",
            ended(&ids[1])
        );
        for id in [&ids[0], &ids[2]] {
            let lines = ended(id);
            assert!(!lines.contains(&E::Cancelled), "{lines:?}");
            assert!(
                lines.iter().any(|e| matches!(e, E::Assistant { .. })),
                "{lines:?}"
            );
        }
        // A free place: the fourth goes now.
        a.send(&ids[3], "tin thứ tư", ScreenContext::default())
            .unwrap();
        until("the fourth ended", || a.active().is_empty());
        // Rename: kept in a file; empty goes back to the first message.
        a.rename(&ids[0], "  Việc   A ").unwrap();
        assert_eq!(
            a.chats().iter().find(|c| c.id == ids[0]).unwrap().name,
            "Việc A"
        );
        assert_eq!(
            load_names(r.dir.path()).get(&ids[0]).map(String::as_str),
            Some("Việc A")
        );
        a.rename(&ids[0], "").unwrap();
        assert_eq!(
            a.chats().iter().find(|c| c.id == ids[0]).unwrap().name,
            name(&ids[0])
        );
        assert!(load_names(r.dir.path()).is_empty());
    }

    fn move_to(flow: &Arc<dyn ahw_core::assistant::hub::FlowAccess>, dir: &Path, x: f64) {
        let cmd = ahw_core::command::Command::MoveBlock {
            id: "a".into(),
            position: ahw_core::model::Position { x, y: 60.0 },
        };
        flow.apply(dir, cmd).unwrap();
    }

    fn x_of_a(dir: &Path) -> (f64, u64) {
        let wf = ahw_core::model::Workflow::load(dir).unwrap();
        (wf.blocks[0].position.x, wf.revision)
    }

    #[test]
    fn a_key_in_the_first_message_or_a_typed_name_never_reaches_a_chat_name() {
        let r = rig(vec![say("xong")]);
        let a = &r.assistant;
        let id = a.new_chat().unwrap();
        a.send(
            &id,
            &format!("khóa của tôi là {KEY} hãy dùng"),
            ScreenContext::default(),
        )
        .unwrap();
        wait(a);
        let name_of_chat = |a: &Assistant| a.chats().into_iter().find(|c| c.id == id).unwrap().name;
        assert!(
            !name_of_chat(a).contains(KEY),
            "the key is in the chat name"
        );
        assert!(
            !a.chat_name(&id).contains(KEY),
            "the key is in the draft title"
        );
        a.rename(&id, &format!("tên {KEY}")).unwrap();
        assert!(
            !name_of_chat(a).contains(KEY),
            "the key is in the typed name"
        );
        let saved = std::fs::read_to_string(names_path(r.dir.path())).unwrap();
        assert!(!saved.contains(KEY), "the key is in chat-names.json");
    }

    #[test]
    fn ad36_the_draft_card_merges_in_one_undoable_step_discards_and_shows_why_not() {
        let r = rig(vec![]);
        let a = &r.assistant;
        let dir = r.dir.path().join("workflows").join("wf");
        let id = a.new_chat().unwrap();
        a.rename(&id, "Sửa mẫu dịch").unwrap();
        let flow = a.pool.flow(&id).unwrap();
        move_to(&flow, &dir, 50.0);
        let title = ahw_core::command::Command::RenameBlock {
            id: "b".into(),
            title: "Hai".into(),
        };
        flow.apply(&dir, title).unwrap();
        let (x0, rev0) = x_of_a(&dir);
        assert_eq!(x0, 0.0, "a draft writes nothing");
        let drafts = a.drafts(&id);
        assert_eq!(drafts.len(), 1);
        assert_eq!((drafts[0].workflow.as_str(), drafts[0].changes), ("wf", 2));
        assert!(!drafts[0].summary.values_changed.is_empty());
        assert_eq!(
            a.chats().iter().find(|c| c.id == id).map(|c| c.has_draft),
            Some(true)
        );
        // The card: count, summary, two real buttons, and a card of a chat names the chat.
        let card = Card {
            id: "k1".into(),
            tool: "purge".into(),
            summary: "Dọn job cũ".into(),
            args: json!({}),
            wants_secret: false,
        };
        let multi = MultiView {
            chats: a.chats(),
            drafts: drafts.clone(),
            cards: vec![ChatCard {
                chat: id.clone(),
                chat_name: "Sửa mẫu dịch".into(),
                card,
            }],
        };
        let h = multi_box(
            BoxView {
                current: Some(id.clone()),
                ..view(vec![], false, vec![])
            },
            multi,
        );
        for part in [
            "draft-card",
            "draft-merge",
            "draft-discard",
            "2 thay đổi",
            "Cuộc «Sửa mẫu dịch»",
            "Dọn job cũ",
        ] {
            assert!(h.contains(part), "{part}: {h}");
        }
        assert!(
            h.contains("aria-label=\"Gộp bản nháp của `wf` vào luồng thật\""),
            "{h}"
        );
        assert!(
            crate::a11y::unnamed_controls(&h).is_empty(),
            "{:?}",
            crate::a11y::unnamed_controls(&h)
        );
        // "Gộp": the canvas file changes by one revision, and one Undo takes all of it back.
        assert_eq!(a.merge_draft(&id, "wf").unwrap(), 2);
        assert_eq!(x_of_a(&dir), (50.0, rev0 + 1));
        assert!(a.drafts(&id).is_empty());
        assert!(
            a.merge_draft(&id, "wf")
                .unwrap_err()
                .contains("không có bản nháp")
        );
        let editor = r.assistant.host.editor("wf").unwrap();
        let label = lock(&editor).history().undo_label().map(str::to_owned);
        assert_eq!(
            label.as_deref(),
            Some("Trợ lý (Sửa mẫu dịch): gộp 2 thay đổi")
        );
        assert!(a.undo("wf").unwrap());
        assert_eq!(x_of_a(&dir).0, 0.0);
        // "Bỏ nháp": the workflow stays as it is and the card goes.
        move_to(&flow, &dir, 70.0);
        assert!(a.discard_draft(&id, "wf"));
        assert!(a.drafts(&id).is_empty() && !a.discard_draft(&id, "wf"));
        assert_eq!(x_of_a(&dir).0, 0.0);
        // A merge that cannot go says why, and the draft stays for another try.
        move_to(&flow, &dir, 80.0);
        let mut live = Editor::open(&dir, r.assistant.ctx.clone(), PortTypes::default()).unwrap();
        live.apply(ahw_core::command::Command::RemoveBlock { id: "a".into() })
            .unwrap();
        let why = a.merge_draft(&id, "wf").unwrap_err();
        assert!(why.contains("`a`") && why.contains("đã bị xóa"), "{why}");
        let mut again = a.drafts(&id);
        assert_eq!(again.len(), 1);
        again[0].blocked = Some(why.clone());
        let h = multi_box(
            view(vec![], false, vec![]),
            MultiView {
                chats: vec![],
                drafts: again,
                cards: vec![],
            },
        );
        assert!(
            h.contains("draft-blocked") && h.contains("role=\"alert\"") && h.contains("đã bị xóa"),
            "{h}"
        );
    }

    #[test]
    fn ad36_a_turn_that_ends_well_merges_and_the_undo_button_says_so() {
        let r = rig(vec![
            call(
                "c1",
                "move_block",
                json!({"workflow": "wf", "block": "a", "x": 50.0, "y": 60.0}),
            ),
            say("đã dời"),
        ]);
        let id = r.assistant.new_chat().unwrap();
        r.assistant
            .send(&id, "dời khối a", ScreenContext::default())
            .unwrap();
        wait(&r.assistant);
        let dir = r.dir.path().join("workflows").join("wf");
        assert_eq!(x_of_a(&dir).0, 50.0);
        assert!(r.assistant.drafts(&id).is_empty());
        let (what, wf) = r.assistant.undo_words(&id).unwrap();
        assert_eq!(
            (what.as_str(), wf.as_str()),
            ("Trợ lý (dời khối a): gộp 1 thay đổi", "wf")
        );
    }

    #[test]
    fn ad37_the_summary_bar_sits_where_the_old_messages_end_and_every_line_stays() {
        let say_it = |text: &str| {
            line(E::Assistant {
                text: text.into(),
                tokens_in: 1,
                tokens_out: 1,
                cost: 0.0,
            })
        };
        let user = |text: &str| line(E::User { text: text.into() });
        let lines = vec![
            user("cũ một"),
            say_it("cũ hai"),
            user("cũ ba"),
            say_it("cũ bốn"),
            user("mới năm"),
            say_it("mới sáu"),
            line(E::Summary {
                upto: 3,
                text: "tóm".into(),
                tokens_in: 1,
                tokens_out: 1,
                cost: 0.0,
            }),
        ];
        #[component]
        fn Frame(lines: Vec<Line>) -> Element {
            rsx! { Transcript { lines } }
        }
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { lines });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        let at = |s: &str| h.find(s).unwrap_or_else(|| panic!("{s} missing: {h}"));
        assert!(
            at("cũ bốn") < at("msg-summary") && at("msg-summary") < at("mới năm"),
            "{h}"
        );
        for text in ["cũ một", "cũ hai", "cũ ba", "mới năm", "mới sáu"] {
            assert!(h.contains(text), "{text}");
        }
        assert_eq!(h.matches("msg-summary").count(), 1, "one bar, not two");
        assert!(
            h.contains("Đã tóm tắt 4 tin cũ") && h.contains("role=\"separator\""),
            "{h}"
        );
    }

    #[test]
    fn m8_drafts_and_cards_scroll_in_a_strip_and_the_input_stays_last() {
        let chats = vec![ChatInfo {
            id: "a".into(),
            name: "Chat mới".into(),
            state: ChatState::Idle,
            has_draft: true,
        }];
        let draft = DraftView {
            chat: "a".into(),
            chat_name: "Chat mới".into(),
            workflow: "wf".into(),
            changes: 1,
            summary: Summary::default(),
            blocked: None,
        };
        let h = multi_box(
            BoxView {
                list_open: true,
                error: Some("lỗi".into()),
                undo: Some("dời khối a".into()),
                current: Some("a".into()),
                ..view(vec![], false, vec![])
            },
            MultiView {
                chats,
                drafts: vec![draft],
                cards: vec![],
            },
        );
        let at = |needle: &str| h.find(needle).unwrap_or_else(|| panic!("{needle} in {h}"));
        // The strip scrolls on its own, so the input row never leaves the box (375 x 700
        // defect of QA v1).
        let order = [
            at("min-h-0 flex-col overflow-y-auto"),
            at("draft-card"),
            at("assistant-error"),
            at("assistant-undo"),
            at("assistant-input"),
        ];
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
        assert!(h.contains("overflow-hidden"), "{h}");
    }

    /// The text from `{` (already passed) to its matching `}`.
    fn braced(rest: &str) -> &str {
        let mut depth = 1;
        for (i, c) in rest.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return &rest[..i];
            }
        }
        rest
    }

    /// AD-40: no dead control, no string outside `strings.rs`, nothing fixed-wide at 375 px.
    /// `app.css` against `node tools/app-css/build.mjs` is V15-02 (`tests/v15_shell.rs`).
    #[test]
    fn ad40_every_control_acts_every_string_is_in_strings_and_nothing_is_fixed_wide() {
        let src = include_str!("assistant.rs");
        let code = &src[..src.find("#[cfg(test)]").unwrap()];
        for (i, part) in code.split("button {").enumerate().skip(1) {
            let body = braced(part);
            assert!(body.contains("onclick"), "button {i} does nothing: {body}");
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
        let summary = Summary {
            blocks_added: vec!["moi".into()],
            values_changed: vec!["a.title".into()],
            ..Summary::default()
        };
        let chats = vec![
            ChatInfo {
                id: "a".into(),
                name: "Một tên cuộc chat rất dài để thử cửa sổ hẹp 375 px".into(),
                state: ChatState::Running,
                has_draft: true,
            },
            ChatInfo {
                id: "b".into(),
                name: "b".into(),
                state: ChatState::WaitingConfirm,
                has_draft: false,
            },
        ];
        let draft = DraftView {
            chat: "a".into(),
            chat_name: "a".into(),
            workflow: "wf".into(),
            changes: 2,
            summary,
            blocked: Some("lỗi".into()),
        };
        let card = Card {
            id: "k".into(),
            tool: "purge".into(),
            summary: "Dọn".into(),
            args: json!({}),
            wants_secret: true,
        };
        let h = multi_box(
            BoxView {
                list_open: true,
                error: Some("lỗi".into()),
                undo: Some("dời khối a".into()),
                current: Some("a".into()),
                ..view(vec![], true, vec![])
            },
            MultiView {
                chats,
                drafts: vec![draft],
                cards: vec![ChatCard {
                    chat: "b".into(),
                    chat_name: "b".into(),
                    card,
                }],
            },
        );
        assert!(h.contains("draft-card") && h.contains("chat-stop"), "{h}");
        // Built from parts: a whole class name here would put its rule into `app.css`.
        let too_wide = |t: &str| {
            let rest = t.strip_prefix("min-w-").or_else(|| t.strip_prefix("w-"));
            rest.is_some_and(|r| r.starts_with('[') || r.parse::<u32>().is_ok_and(|n| n >= 64))
        };
        for token in h.split(['"', ' ']) {
            assert!(!too_wide(token), "{token} is wider than a 375 px window");
        }
        for width in h.split("width:").skip(1) {
            let value = width.split([';', '"']).next().unwrap_or_default();
            assert!(value.contains("100vw"), "width{value} ignores the window");
        }
        assert!(
            crate::a11y::unnamed_controls(&h).is_empty(),
            "{:?}",
            crate::a11y::unnamed_controls(&h)
        );
    }
}
