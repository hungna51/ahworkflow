//! The assistant in the window (G5d1 D7, G19): the panel's chat box, the confirmation and
//! question cards and the list of chats. The agent runs on its own thread; this file starts it,
//! shows its chat log and answers its cards. See `docs/specs/G19-bang-tro-ly/`.
// shortcut: the assistant keeps its own `Editor` per workflow, because the canvas editors live
// in signals that other threads cannot reach (plan H3 wants them shared). A merge of a draft
// goes through that editor; the canvas reads the file again after it, the Undo of the chat box
// undoes the merge, and the canvas's own Undo starts a fresh history.
// shortcut: the redactor of the log files and of the notice bar is the one made when the app
// started; each turn masks with the keys of that moment.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};

use ahw_core::ai::models::{ModelDef, Models};
use ahw_core::ai::provider::Provider;
use ahw_core::assistant::agent::Agent;
use ahw_core::assistant::app::UiAsk;
use ahw_core::assistant::ask::{self, ASK_USER};
use ahw_core::assistant::confirm::{Card, Decision};
use ahw_core::assistant::draft::Summary;
use ahw_core::assistant::engines::{self, Engines};
use ahw_core::assistant::hub::FlowHub;
use ahw_core::assistant::muc_tieu::{self, Goal};
use ahw_core::assistant::pool::{ChatCard, ChatInfo, ChatPool, ChatState, MakeAgent};
use ahw_core::assistant::search;
use ahw_core::assistant::session::{Line, SessionEvent as E, SessionInfo, Sessions};
use ahw_core::assistant::tools::{Host as ToolHost, Tools};
use ahw_core::assistant::{AssistantSettings, Redactor};
use ahw_core::claude::Mode;
use ahw_core::command::Editor;
use ahw_core::context::Context;
use ahw_core::donai::coordinator::{self, PluginNow};
use ahw_core::donai::order::OrderRef;
use ahw_core::host::Host as Engine;
use ahw_core::plugins::PluginManager;
use ahw_core::secrets;
use ahw_core::types::PortTypes;
use dioxus::prelude::*;
use serde_json::Value;

use crate::canvas::draw::is_fresh;
use crate::run::Hosts;
use crate::strings::t;

mod claude;
mod claude_ui;
mod composer;
mod find;
mod goal;
mod later;
pub(crate) mod markdown;
mod panel;
mod picker;
pub(crate) mod picture;
mod question;
mod queue;
mod stars;
mod timeline;
mod words;

#[cfg(test)]
pub(crate) use tests::{Rig, rig};

pub use claude::Mark;
pub use claude::placeholder as claude_placeholder;
pub use claude::{Look as ClaudeLook, Open as ClaudeOpen, look as find_claude};
pub use claude::{MODELS as CLAUDE_MODELS, PREFIX as CLAUDE_PREFIX, Status as ClaudeStatus};

/// The name under which the chat of an order is kept warm, beside the chats of the panel.
pub fn order_chat_key(order: &OrderRef) -> String {
    format!("{ORDER_CHAT}{}", order.key())
}

const ORDER_CHAT: &str = "order:";

fn coordinator_file(data_dir: &Path) -> PathBuf {
    data_dir.join("donai").join("coordinator.json")
}

/// The chat "Điều phối", if it was made.
pub fn coordinator_id(data_dir: &Path) -> Option<String> {
    let bytes = std::fs::read(coordinator_file(data_dir)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// The alias of a chosen model that is one of Claude Code; empty for its default.
pub fn claude_alias(model: &str) -> Option<String> {
    claude::alias_of(model).map(str::to_owned)
}

/// The name of the model an order session runs on: the chosen one of Claude Code, else its own
/// default. Empty while that one is not known.
pub fn order_model_name(engines: &Engines, model: Option<&str>) -> String {
    let alias = model.and_then(claude::alias_of).unwrap_or_default();
    if alias.is_empty() && engines.claude.models.is_empty() {
        return String::new();
    }
    picker::claude_name(&engines.claude.models, alias)
}
pub use ahw_core::assistant::pool::MAX_RUNNING;
pub use claude_ui::{Act, Extra, Pop, cold_line, heat_button, heat_icon, heat_popup};
pub use composer::{Composer, Menu};
pub use find::{OpenAt, jump};
pub use goal::{GoalAct, GoalCard};
pub use panel::{AssistantPanel, AssistantState, limits_age, use_assistant};
pub use picker::{Quota, Tab, claude_quota, quota_popup, quota_ring};
pub use question::{AskCard, AskDraft};
pub use queue::{thousands, usage};
pub use stars::{burst, orbit};
pub use timeline::Transcript;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The tools that change a workflow, so the box can offer to undo the last of them.
/// The heat of a chat in words, and whether it is cold.
pub fn mark_words(mark: claude::Mark) -> Option<(String, bool)> {
    let cold = mark.heat == ahw_core::claude::warm::Heat::Cold;
    Some((claude_ui::mark_words(mark)?, cold))
}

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
    ui: Option<(crate::quy_trinh::nho::Asker, Arc<PluginManager>)>,
}

impl AppHost {
    pub fn new(workflows: &Path, ctx: Context, hosts: Hosts, open: Sender<PathBuf>) -> Self {
        Self {
            workflows: workflows.to_owned(),
            ctx,
            hosts,
            editors: Mutex::default(),
            open: Mutex::new(open),
            ui: None,
        }
    }

    /// Lets the tools ask the window (G22).
    pub fn with_ui(
        mut self,
        ui: crate::quy_trinh::nho::Asker,
        plugins: Arc<PluginManager>,
    ) -> Self {
        self.ui = Some((ui, plugins));
        self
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
    fn ui(&self, ask: UiAsk) -> Result<serde_json::Value, String> {
        let (ui, plugins) =
            (self.ui.as_ref()).ok_or_else(|| t("assistant.ui_silent").to_owned())?;
        // These need no window, and may wait for a disk or a process.
        let ask = match ask {
            UiAsk::OrdersChanged { source, ids } => {
                crate::order_beat::changed(&source, &ids);
                let one = ids.into_iter().next().unwrap_or_default();
                crate::order_window::changed(String::new(), source, one);
                return Ok(serde_json::Value::Null);
            }
            UiAsk::OrderAi {
                source,
                id,
                code,
                act,
            } => {
                let env = crate::order_ai::AiEnv {
                    ctx: self.ctx.clone(),
                    data_dir: crate::data_dir(),
                };
                return crate::order_ai::asked(plugins, &env, source, id, &code, act);
            }
            other => other,
        };
        ui.ask(ask)
    }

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
pub(crate) fn redactor_of(ctx: &Context) -> Arc<Redactor> {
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

/// The skill one turn of a chat asked for with "/name", by chat id.
type TurnSkills = Arc<Mutex<HashMap<String, String>>>;

/// How the coordinator reaches the installed Teams plugin.
type PluginSlot = Arc<Mutex<Option<PluginNow>>>;

/// Makes the agent of one turn of one chat: the model, the key masks and the chat's own flow.
fn maker(
    data_dir: PathBuf,
    ctx: Context,
    tools: Arc<Tools>,
    provider: MakeProvider,
    skills: TurnSkills,
    hub: Arc<claude::Hub>,
    plugin: PluginSlot,
) -> MakeAgent {
    Arc::new(move |parts| {
        let mut settings = load_settings(&data_dir);
        // The coordinator is always Claude Code, restricted, with its own tools.
        if coordinator_id(&data_dir).as_deref() == Some(parts.log.id()) {
            let id = parts.log.id().to_owned();
            let model = settings.model.clone().unwrap_or_default();
            let alias = claude::alias_of(&model).unwrap_or_default();
            let mut engine = hub.engine(&data_dir, &settings, &id, alias)?;
            engine.mode = Mode::Auto;
            engine.dirs = vec![coordinator::folder(&data_dir)];
            hub.record_engine(&id, engine.clone());
            let now = Arc::clone(&plugin);
            let tools_of = coordinator::session(
                &data_dir,
                Arc::new(move || lock(&now).clone().and_then(|f| f())),
            );
            let (def, provider) = claude::placeholder();
            let redactor = redactor_of(&ctx);
            let log = parts.log.with_redactor(Arc::clone(&redactor));
            let tools = Arc::new(Tools::clone(&tools).with_flow(Arc::clone(&parts.flow)));
            return Ok(
                Agent::new(ctx.clone(), &data_dir, tools, def, provider, settings, log)
                    .with_redactor(redactor)
                    .with_confirmer(parts.confirmer)
                    .with_claude(engine)
                    .with_coordinator(tools_of),
            );
        }
        // On for this turn even when Settings has it off.
        if let Some(name) = lock(&skills).remove(parts.log.id())
            && !settings.skills.contains(&name)
        {
            settings.skills.push(name);
        }
        let model = settings.model.clone().filter(|m| !m.is_empty());
        let engine = match model.as_deref().and_then(claude::alias_of) {
            Some(alias) => Some(hub.engine(&data_dir, &settings, parts.log.id(), alias)?),
            None => None,
        };
        let (def, provider) = if engine.is_some() {
            claude::placeholder()
        } else {
            let def = (model.as_deref().and_then(engines::agy_def))
                .or_else(|| (models_of(&ctx).into_iter()).find(|m| Some(&m.id) == model.as_ref()))
                .ok_or_else(|| t("assistant.no_model").to_owned())?;
            let provider = provider(&def)?;
            (def, provider)
        };
        let redactor = redactor_of(&ctx);
        let tools = Arc::new(
            (Tools::clone(&tools).with_flow(Arc::clone(&parts.flow))).with_chat(parts.log.id()),
        );
        let log = parts.log.with_redactor(Arc::clone(&redactor));
        let agent = Agent::new(ctx.clone(), &data_dir, tools, def, provider, settings, log)
            .with_flow(parts.flow)
            .with_redactor(redactor)
            .with_confirmer(parts.confirmer);
        // Claude Code keeps its own question tool; ours is the one with pictures.
        let agent = agent.with_questions();
        Ok(match engine {
            Some(engine) => agent.with_claude(engine),
            None => agent,
        })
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
    tools: Arc<Tools>,
    pool: ChatPool,
    /// The names the user gave, by chat id; kept in `assistant/chat-names.json`.
    names: Mutex<BTreeMap<String, String>>,
    /// The chats whose goal is being checked now (G31).
    checking: Mutex<HashSet<String>>,
    /// Messages that wait for their chat to be free (G19).
    queue: Mutex<queue::Queue>,
    turn_skill: TurnSkills,
    /// Claude Code: where it is, what each chat ran with, warm keeping (G19).
    hub: Arc<claude::Hub>,
    plugin: PluginSlot,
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
        let turn_skill = TurnSkills::default();
        let claude_hub = Arc::new(claude::Hub::default());
        claude_hub.load(data_dir);
        let plugin = PluginSlot::default();
        let make = maker(
            data_dir.to_owned(),
            ctx.clone(),
            Arc::clone(&tools),
            provider,
            Arc::clone(&turn_skill),
            Arc::clone(&claude_hub),
            Arc::clone(&plugin),
        );
        let pool = (ChatPool::new(sessions, hub, make).with_redactor(redactor)).with_rests();
        // A turn the app was closed in gets its line; its draft stays (G5d2 J17).
        let _ = pool.recover();
        // A goal that ran waits for the user; the file is read again when it is shown.
        if let Err(e) = muc_tieu::pause_all(data_dir) {
            eprintln!("{e}");
        }
        let me = Self {
            data_dir: data_dir.to_owned(),
            ctx,
            host,
            tools,
            pool,
            names: Mutex::new(load_names(data_dir)),
            checking: Mutex::default(),
            queue: Mutex::default(),
            turn_skill,
            hub: claude_hub,
            plugin,
        };
        me.name_all();
        me
    }

    /// The tools of the panel, for what the user does with them.
    pub fn tools(&self) -> Arc<Tools> {
        Arc::clone(&self.tools)
    }

    pub fn context(&self) -> Context {
        self.ctx.clone()
    }

    pub fn set_coordinator_plugin(&self, plugin: PluginNow) {
        *lock(&self.plugin) = Some(plugin);
    }

    /// The chat "Điều phối", made on first use (G19 spec 34).
    pub fn coordinator(&self) -> Result<String, String> {
        let id = coordinator_id(&self.data_dir).filter(|id| self.sessions().open(id).is_ok());
        let id = match id {
            Some(id) => id,
            None => {
                let id = self.new_chat()?;
                let path = coordinator_file(&self.data_dir);
                let bytes = serde_json::to_vec(&id).map_err(|e| e.to_string())?;
                std::fs::create_dir_all(self.data_dir.join("donai"))
                    .and_then(|()| ahw_core::store::write_atomic(&path, &bytes))
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                id
            }
        };
        self.pool.rename(&id, t("donai.coordinator"));
        Ok(id)
    }

    /// Gives every chat its name: the one the user chose, else the start of its first message.
    fn name_all(&self) {
        let custom = lock(&self.names).clone();
        let r = self.redactor();
        let pinned = coordinator_id(&self.data_dir);
        for info in self.list() {
            if pinned.as_ref() == Some(&info.id) {
                self.pool.rename(&info.id, t("donai.coordinator"));
                continue;
            }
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

    /// What was said in old chats, every key masked.
    pub fn search(&self, q: &search::Query) -> Result<search::Found, String> {
        let mut found = search::search(&self.data_dir, q)?;
        let r = self.redactor();
        for hit in &mut found.hits {
            hit.name = r.redact(&hit.name);
            hit.words = r.redact(&hit.words);
        }
        Ok(found)
    }

    /// The picture `file` kept with chat `id`, as a `data:` address.
    pub fn picture(&self, id: &str, file: &str) -> Option<Arc<str>> {
        let log = self.sessions().open(id).ok()?;
        log.picture_url(file).map(Arc::from)
    }

    /// The chats that run a turn now, each with its state (running, or waiting for the user).
    pub fn active(&self) -> Vec<(String, ChatState)> {
        self.pool.active()
    }

    /// The chats for the list, newest first, at most [`LIST_MAX`].
    pub fn chats(&self) -> Vec<ChatInfo> {
        let mut chats = self.pool.list().unwrap_or_default();
        // The coordinator stays on top, however old.
        if let Some(pinned) = coordinator_id(&self.data_dir) {
            chats.sort_by_key(|c| c.id != pinned);
        }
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
        if coordinator_id(&self.data_dir).as_deref() == Some(id) {
            return Ok(());
        }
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
                E::AskPictures { id, questions } => E::AskPictures {
                    id,
                    questions: r.redact_value(&questions),
                },
                E::SystemNote { text } => E::SystemNote { text: m(&text) },
                E::Diff { id, path, lines } => E::Diff {
                    id,
                    path,
                    lines: lines.iter().map(|l| m(l)).collect(),
                },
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
    let said = words::readable(&card.tool, &card.args, &card.summary);
    let exact = words::exact(&card.tool, &card.args);
    rsx! {
        section {
            class: "mx-2.5 mb-2 shrink-0 rounded-xl border border-[var(--warn)] bg-[var(--surface)] p-3",
            role: "alertdialog",
            "aria-label": t("assistant.confirm_title"),
            "data-role": "confirm-card",
            h3 { class: "font-semibold", {t("assistant.confirm_title")} }
            if let Some(name) = chat_name {
                p { class: "text-xs text-[var(--text-muted)]", "data-role": "confirm-chat", {t("assistant.confirm_chat").replace("{name}", &name)} }
            }
            p { class: "mt-1 break-words", "data-role": "confirm-what", {said.title} }
            if let Some(full) = said.full {
                pre { class: "mt-1 max-h-32 overflow-auto whitespace-pre-wrap break-all rounded bg-[var(--bg)] p-2 font-mono text-xs", "data-role": "confirm-full", {full} }
            }
            if let Some(why) = said.why {
                p { class: "mt-1 break-words text-[var(--text-muted)]", "data-role": "confirm-why", {why} }
            }
            if let Some(exact) = exact {
                details { class: "mt-1 text-xs text-[var(--text-muted)]", "data-role": "confirm-args",
                    summary { class: "cursor-pointer", {t("assistant.exact")} }
                    pre { class: "max-h-32 overflow-auto whitespace-pre-wrap break-all font-mono", {exact} }
                }
            }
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
                    class: "rounded-md border border-[var(--accent-c)] bg-[var(--accent-c)] px-3 py-1 font-semibold text-[var(--accent-fg)]",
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
                    class: "rounded-md border border-[var(--border-c)] px-3 py-1 hover:bg-[var(--hover-bg)]",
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
        ul { class: "max-h-72 overflow-y-auto", "aria-label": t("assistant.history_label"), "data-role": "chat-list",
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
    /// The engine and the heat of each chat.
    #[props(default)]
    marks: BTreeMap<String, claude::Mark>,
    /// The coordinator chat, on top of the list.
    #[props(default)]
    pinned: Option<String>,
) -> Element {
    rsx! {
        ul { class: "max-h-72 overflow-y-auto", "aria-label": t("assistant.chats_label"), "data-role": "chat-rows",
            if chats.is_empty() {
                li { class: "px-2 py-1 text-[var(--text-muted)]", {t("assistant.no_chats")} }
            }
            for c in chats {
                li { key: "{c.id}", class: "flex items-center gap-1",
                    button {
                        class: "flex min-w-0 flex-1 flex-col rounded-md px-2.5 py-1.5 text-left hover:bg-[var(--hover-bg)]",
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
                        span { class: "max-w-full truncate font-semibold", {c.name.clone()} }
                        if pinned.as_deref() == Some(c.id.as_str()) {
                            span { class: "text-xs text-[var(--text-muted)]", "data-role": "chat-pinned", {t("donai.pinned")} }
                        }
                        span { class: "text-xs text-[var(--text-muted)]", "data-role": "chat-state", {state_words(&c)} }
                        if let Some(mark) = marks.get(&c.id).copied() {
                            span { class: "inline-flex items-center gap-1.5 text-xs text-[var(--text-muted)]", "data-role": "chat-engine",
                                {claude::engine_name(mark.engine)}
                                if let Some(heat) = claude_ui::mark_words(mark) {
                                    {claude_ui::heat_icon(mark.heat)}
                                    {heat}
                                }
                            }
                        }
                    }
                    if c.state != ChatState::Idle {
                        button {
                            class: "shrink-0 rounded-md border border-[var(--border-c)] px-2 py-1 text-xs hover:bg-[var(--hover-bg)]",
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
        // First on screen, after the buttons for Tab: the history list opens above it in the page.
        div { class: "order-first flex min-w-0 flex-1 items-center gap-1",
            if editing() {
                input {
                    class: "min-w-0 flex-1 rounded-md border border-[var(--border-c)] bg-[var(--surface)] px-2 py-1",
                    r#type: "text",
                    "aria-label": t("assistant.rename_label"),
                    "data-role": "chat-rename-input",
                    // The old name is selected, so typing replaces it.
                    onmounted: move |_| {
                        document::eval("const i=document.querySelector('[data-role=chat-rename-input]');if(i){i.focus();i.select();}");
                    },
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
                                // Closes the form only, not the panel's lists.
                                e.stop_propagation();
                                editing.set(false);
                            }
                            _ => {}
                        }
                    },
                }
                button {
                    class: "shrink-0 rounded-md bg-[var(--accent-c)] px-2 py-1 text-[var(--accent-fg)]",
                    r#type: "button",
                    "data-role": "chat-rename-save",
                    onclick: move |_| {
                        on_rename.call((save_id.clone(), text.peek().clone()));
                        editing.set(false);
                    },
                    {t("assistant.rename_save")}
                }
                button {
                    class: "shrink-0 rounded-md border border-[var(--border-c)] px-2 py-1",
                    r#type: "button",
                    "data-role": "chat-rename-cancel",
                    onclick: move |_| editing.set(false),
                    {t("assistant.rename_cancel")}
                }
            } else {
                button {
                    class: "min-w-0 flex-1 truncate rounded-md py-1 text-left font-semibold hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    "data-role": "chat-rename",
                    title: t("assistant.rename_hint"),
                    onclick: move |_| {
                        text.set(start.clone());
                        editing.set(true);
                    },
                    span { "data-role": "chat-current", {name} }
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
            class: "mx-2.5 mb-2 shrink-0 rounded-xl border border-[var(--border-c)] bg-[var(--surface)] p-3",
            role: "group",
            "aria-label": t("assistant.draft_group"),
            "data-role": "draft-card",
            h3 { class: "font-semibold", "data-role": "draft-title", {title} }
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
                    class: "rounded-md border border-[var(--accent-c)] bg-[var(--accent-c)] px-3 py-1 font-semibold text-[var(--accent-fg)]",
                    r#type: "button",
                    "data-role": "draft-merge",
                    "aria-label": t("assistant.draft_merge_label").replace("{workflow}", &draft.workflow),
                    onclick: move |_| on_merge.call(merge.clone()),
                    {t("assistant.draft_merge")}
                }
                button {
                    class: "rounded-md border border-[var(--border-c)] px-3 py-1 hover:bg-[var(--hover-bg)]",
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
    /// Messages of the chat on screen that wait for their turn.
    #[props(default)]
    queued: Vec<(u64, String)>,
    #[props(default)] chips: Vec<String>,
    #[props(default)] menu: Option<Menu>,
    #[props(default)] models: Vec<(String, String)>,
    #[props(default)] model: Option<String>,
    #[props(default)] model_open: bool,
    /// Half-filled question cards, by "chat/card".
    #[props(default)]
    asks: BTreeMap<String, AskDraft>,
    #[props(default)] on_drop_queued: EventHandler<u64>,
    #[props(default)] later: later::Later,
    #[props(default)] on_later: EventHandler<later::LaterAct>,
    #[props(default)] on_attach: EventHandler<()>,
    #[props(default)] on_remove_chip: EventHandler<usize>,
    #[props(default)] on_slash: EventHandler<()>,
    #[props(default)] on_menu_pick: EventHandler<String>,
    #[props(default)] on_model_toggle: EventHandler<()>,
    #[props(default)] on_model: EventHandler<String>,
    #[props(default)] on_ask: EventHandler<(String, AskDraft)>,
    /// Esc: closes the lists above the box.
    #[props(default)]
    on_dismiss: EventHandler<()>,
    /// Engines, Claude Code's controls, hot or cold.
    #[props(default)]
    extra: Extra,
    #[props(default)] on_claude: EventHandler<Act>,
    /// The pictures of questions, by "chat/file".
    #[props(default)]
    pictures: BTreeMap<String, Arc<str>>,
    /// The coordinator chat: pinned in the list, its name is fixed.
    #[props(default)]
    pinned: Option<String>,
    /// The goal of the chat on screen (G31).
    #[props(default)]
    goal: Option<Goal>,
    #[props(default)] on_goal: EventHandler<GoalAct>,
    /// What the search box over the list of chats found.
    #[props(default)]
    found: Option<Result<search::Found, String>>,
    #[props(default)] on_find: EventHandler<Option<search::Query>>,
    #[props(default)] on_open_at: EventHandler<(String, usize)>,
    /// Stays above the messages: the status table of the coordinator chat.
    top: Option<Element>,
) -> Element {
    let of_chat = |chat: Option<&str>| -> BTreeMap<String, Arc<str>> {
        let prefix = format!("{}/", chat.unwrap_or_default());
        (pictures.iter())
            .filter_map(|(k, url)| Some((k.strip_prefix(&prefix)?.to_owned(), url.clone())))
            .collect()
    };
    let current_name = multi.as_ref().and_then(|m| {
        let id = view.current.as_deref()?;
        m.chats
            .iter()
            .find(|c| c.id == id)
            .map(|c| (id.to_owned(), c.name.clone()))
    });
    let history = if multi.is_some() {
        t("assistant.chats")
    } else {
        t("assistant.history")
    };
    let (tokens, cost) = usage(&view.lines);
    // Claude Code may not report a figure; none is guessed.
    let unknown = t("assistant.no_figure");
    let shown_cost = if extra.claude && cost <= 0.0 {
        unknown.to_owned()
    } else {
        money(cost)
    };
    let shown_tokens = if extra.claude && tokens == 0 {
        unknown.to_owned()
    } else {
        thousands(tokens)
    };
    let footer = t("assistant.usage")
        .replace("{cost}", &shown_cost)
        .replace("{tokens}", &shown_tokens);
    let engine = extra.mark.map(|m| claude::engine_name(m.engine));
    let list_open = view.list_open;
    rsx! {
        section {
            class: "relative flex min-h-0 flex-1 flex-col overflow-hidden bg-[var(--bg)] text-[13px] leading-normal",
            "aria-label": t("assistant.box"),
            "data-role": "assistant-box",
            "data-chat": view.current.clone(),
            // Esc closes the open lists.
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    if list_open {
                        on_toggle_list.call(());
                    }
                    on_dismiss.call(());
                }
            },
            header { class: "relative flex shrink-0 items-center gap-0.5 border-b border-[var(--border-c)] py-1.5 pl-3.5 pr-2",
                button {
                    class: HEAD_BUTTON,
                    r#type: "button",
                    "data-role": "chat-history",
                    "aria-label": history,
                    title: history,
                    "aria-expanded": if view.list_open { "true" } else { "false" },
                    onclick: move |_| on_toggle_list.call(()),
                    {head_icon(rsx! {
                        path { d: "M4 5v5h5" }
                        path { d: "M4.5 10a8 8 0 1 1-.4 4" }
                        path { d: "M12 8v4l3 2" }
                    })}
                }
                button {
                    class: HEAD_BUTTON,
                    r#type: "button",
                    "data-role": "chat-new",
                    "aria-label": t("assistant.new"),
                    title: t("assistant.new"),
                    onclick: move |_| on_new.call(()),
                    {head_icon(rsx! { path { d: "M12 5v14M5 12h14" } })}
                }
                button {
                    class: HEAD_BUTTON,
                    r#type: "button",
                    "data-role": "assistant-close",
                    "aria-label": t("assistant.close"),
                    title: t("assistant.close"),
                    onclick: move |_| on_close.call(()),
                    {head_icon(rsx! { path { d: "M6 6l12 12M18 6 6 18" } })}
                }
                if view.list_open {
                    div { class: "absolute left-2.5 right-2.5 top-11 z-20 rounded-[10px] border border-[var(--border-c)] bg-[var(--surface)] p-1.5 shadow-xl",
                        if let Some(m) = multi.clone() {
                            find::ChatFind { found, on_find, on_open: on_open_at,
                                ChatRows {
                                    chats: m.chats,
                                    current: view.current.clone(),
                                    on_open: move |id| on_open_chat.call(id),
                                    on_stop: move |id| on_stop_chat.call(id),
                                    marks: extra.marks.clone(),
                                    pinned: pinned.clone(),
                                }
                            }
                        } else {
                            ChatList {
                                chats: view.chats.clone(),
                                current: view.current.clone(),
                                on_open: move |id| on_open_chat.call(id),
                            }
                        }
                    }
                }
                if let Some((id, name)) = current_name.filter(|(id, _)| Some(id) != pinned.as_ref()) {
                    RenameChat { key: "{id}", id, name, on_rename }
                } else {
                    h2 { class: "order-first min-w-0 flex-1 truncate font-semibold",
                        if pinned.is_some() && view.current == pinned {
                            {t("donai.coordinator")}
                        } else {
                            {t("assistant.chat_untitled")}
                        }
                    }
                }
                // Between the name and the buttons.
                div { class: "-order-1 flex shrink-0 items-center",
                    if let Some(engine) = engine {
                        span { class: "whitespace-nowrap px-1 text-xs text-[var(--text-muted)]", "data-role": "head-engine", {engine} }
                    }
                    {claude_ui::heat_button(&extra, on_claude)}
                }
                {claude_ui::heat_popup(&extra, on_claude)}
            }
            {claude_ui::folder_bar(&extra, on_claude)}
            {top}
            Transcript { lines: view.lines.clone(), running: view.running, pictures: of_chat(view.current.as_deref()) }
            // Cards and the queue share one strip that takes its content height and only shrinks
            // (and scrolls) when the panel runs out of room, so Gộp and Cho phép stay visible; the
            // error (capped) and the undo line are one line each, so the input stays in the panel.
            div { class: "flex min-h-0 flex-col overflow-y-auto",
                if let Some(m) = multi.clone() {
                    for d in m.drafts {
                        DraftCard { key: "{d.chat}/{d.workflow}", draft: d, on_merge, on_discard }
                    }
                    for c in m.cards {
                        if c.card.tool != ASK_USER {
                            ConfirmCard {
                                key: "{c.chat}/{c.card.id}",
                                card: c.card.clone(),
                                chat_name: Some(c.chat_name.clone()),
                                on_decide: {
                                    let (chat, id) = (c.chat.clone(), c.card.id.clone());
                                    move |d| on_decide_chat.call((chat.clone(), id.clone(), d))
                                },
                            }
                        } else if view.current.as_ref().is_some_and(|id| *id != c.chat) {
                            // Its card waits in its own chat.
                            button {
                                key: "{c.chat}/{c.card.id}",
                                class: "mx-2.5 mb-2 shrink-0 rounded-[10px] border border-[var(--warn)] px-3 py-1.5 text-left hover:bg-[var(--hover-bg)]",
                                r#type: "button",
                                "data-role": "ask-elsewhere",
                                onclick: {
                                    let id = c.chat.clone();
                                    move |_| on_open_chat.call(id.clone())
                                },
                                {t("assistant.ask_elsewhere").replace("{name}", &c.chat_name)}
                            }
                        } else if let Ok(questions) = ask::parse(&c.card.args) {
                            AskCard {
                                key: "{c.chat}/{c.card.id}",
                                id: "{c.chat}/{c.card.id}",
                                questions,
                                start: asks.get(&format!("{}/{}", c.chat, c.card.id)).cloned().unwrap_or_default(),
                                pictures: of_chat(Some(&c.chat)),
                                on_change: {
                                    let key = format!("{}/{}", c.chat, c.card.id);
                                    move |d| on_ask.call((key.clone(), d))
                                },
                                on_decide: {
                                    let (chat, id) = (c.chat.clone(), c.card.id.clone());
                                    move |d| on_decide_chat.call((chat.clone(), id.clone(), d))
                                },
                            }
                        }
                    }
                }
                for card in view.cards.clone() {
                    if card.tool == ASK_USER {
                        if let Ok(questions) = ask::parse(&card.args) {
                            AskCard {
                                key: "{card.id}",
                                id: card.id.clone(),
                                questions,
                                pictures: of_chat(view.current.as_deref()),
                                on_decide: {
                                    let id = card.id.clone();
                                    move |d| on_decide.call((id.clone(), d))
                                },
                            }
                        }
                    } else {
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
                {claude_ui::guide(&extra, on_claude)}
                if let Some(goal) = goal {
                    GoalCard { goal, on: on_goal }
                }
                {later::rows(later, on_later)}
                for (key, text) in queued {
                    div { key: "q{key}", class: "mx-2.5 mb-2 flex shrink-0 items-center gap-2 rounded-[10px] border border-dashed border-[var(--border-c)] py-1 pl-3 pr-1.5", "data-role": "queued",
                        span { class: "min-w-0 flex-1 break-words",
                            span { class: "text-xs text-[var(--text-muted)]", {t("assistant.queue_label")} " " }
                            {text}
                        }
                        button {
                            class: "shrink-0 rounded-md border border-[var(--border-c)] px-2 py-0.5 text-xs hover:bg-[var(--hover-bg)]",
                            r#type: "button",
                            "data-role": "queued-drop",
                            onclick: move |_| on_drop_queued.call(key),
                            {t("assistant.queue_drop")}
                        }
                    }
                }
            }
            if let Some(e) = view.error.clone() {
                p { class: "max-h-12 shrink-0 overflow-y-auto px-3.5 pb-1 text-[var(--err)]", role: "alert", "data-role": "assistant-error", {e} }
            }
            if let Some(what) = view.undo.clone() {
                button {
                    class: "mx-2.5 mb-2 shrink-0 truncate rounded-md border border-[var(--border-c)] px-2 py-1 text-left text-xs hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    "data-role": "assistant-undo",
                    onclick: move |_| on_undo.call(()),
                    {t("assistant.undo").replace("{what}", &what)}
                }
            }
            {claude_ui::cold_line(&extra)}
            Composer {
                extra: extra.clone(),
                on_claude,
                input: view.input.clone(),
                running: view.running,
                chips,
                menu,
                models,
                model,
                model_open,
                on_input,
                on_send,
                on_stop,
                on_attach,
                on_remove: on_remove_chip,
                on_slash,
                on_menu_pick,
                on_model_toggle,
                on_model,
            }
            p { class: "shrink-0 px-3.5 pb-1.5 pt-0.5 text-xs text-[var(--text-muted)]", "data-role": "chat-usage", {footer} }
            if let Some(s) = extra.switching.clone() {
                claude_ui::SwitchBox { to: claude::engine_name(claude::kind_of(&s.model)).to_owned(), on: on_claude }
            }
        }
    }
}

const HEAD_BUTTON: &str = "inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-md hover:bg-[var(--hover-bg)]";

fn head_icon(paths: Element) -> Element {
    rsx! {
        svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", "aria-hidden": "true",
            {paths}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::ai::models::ModelKind;
    use ahw_core::ai::provider::{ProviderError, Request, Response, ToolCall};
    use ahw_core::assistant::pool::PoolError;
    use ahw_core::assistant::prompt::ScreenContext;
    use ahw_core::retention::Remover;
    use ahw_core::secrets::{MemStore, SecretStore};
    use serde_json::json;
    use std::collections::VecDeque;
    use std::time::Duration;

    impl Assistant {
        /// One turn of chat `id`, no queue.
        pub(super) fn send(
            &self,
            id: &str,
            text: &str,
            screen: ScreenContext,
        ) -> Result<(), String> {
            self.start(id, text, screen, Vec::new())
                .map_err(|e| match e {
                    PoolError::Full { max, .. } => {
                        t("assistant.full").replace("{max}", &max.to_string())
                    }
                    PoolError::Busy(_) => t("assistant.busy").to_owned(),
                    other => other.to_string(),
                })
        }

        /// A chat that is running a turn (or waits for an answer), if any.
        pub(super) fn running(&self) -> Option<String> {
            self.pool.active().into_iter().next().map(|(id, _)| id)
        }

        /// The waiting cards without their chats.
        pub(super) fn pending(&self) -> Vec<Card> {
            (self.pool.pending_cards().into_iter())
                .map(|c| c.card)
                .collect()
        }
    }

    pub(super) const KEY: &str = "sk-app-test-secret-4242";

    /// Answers from a script, one response per call; never the network.
    struct Script(Mutex<VecDeque<Response>>);

    impl Provider for Script {
        fn complete(&self, _: &Request) -> Result<Response, ProviderError> {
            Ok(lock(&self.0).pop_front().unwrap_or_default())
        }
    }

    pub(super) fn say(text: &str) -> Response {
        Response {
            text: text.into(),
            tool_calls: vec![],
            tokens_in: 100,
            tokens_out: 20,
        }
    }

    pub(super) fn call(id: &str, name: &str, input: Value) -> Response {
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

    pub(crate) struct Rig {
        pub(crate) dir: tempfile::TempDir,
        pub(crate) assistant: Arc<Assistant>,
        opened: Receiver<PathBuf>,
        _keep: Vec<ahw_core::context::Registration>,
    }

    pub(crate) fn rig(script: Vec<Response>) -> Rig {
        let script = Arc::new(Script(Mutex::new(script.into())));
        rig_with(Arc::new(move |_| Ok(script.clone() as Arc<dyn Provider>)))
    }

    pub(super) fn rig_with(provider: MakeProvider) -> Rig {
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

    pub(super) fn wait(a: &Assistant) {
        let until = std::time::Instant::now() + Duration::from_secs(10);
        while a.running().is_some() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(a.running().is_none(), "the turn did not end");
    }

    pub(super) fn view(lines: Vec<Line>, running: bool, cards: Vec<Card>) -> BoxView {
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

    pub(super) fn render_box(v: BoxView) -> String {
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

    pub(super) fn line(event: E) -> Line {
        Line { time_ms: 1, event }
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
    pub(super) struct Gate(Arc<(Mutex<bool>, std::sync::Condvar)>);

    impl Gate {
        pub(super) fn open(&self) {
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

    pub(super) fn gated() -> (Rig, Arc<Gate>) {
        let gate = Arc::new(Gate(Arc::default()));
        let g = gate.clone();
        (
            rig_with(Arc::new(move |_| Ok(g.clone() as Arc<dyn Provider>))),
            gate,
        )
    }

    pub(super) fn until(what: &str, mut ready: impl FnMut() -> bool) {
        let end = std::time::Instant::now() + Duration::from_secs(10);
        while !ready() {
            assert!(std::time::Instant::now() < end, "timed out: {what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    pub(super) fn multi_box(view: BoxView, multi: MultiView) -> String {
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
        // The title button counts the running chats and marks a chat that waits.
        let button = |running, waiting| {
            let assistant = crate::shell::AiButton {
                open: false,
                running,
                waiting,
            };
            dioxus_ssr::render_element(rsx! {
                crate::shell::Shell { theme: ahw_core::settings::Theme::Dark, assistant, "x" }
            })
        };
        let b = button(3, false);
        assert!(b.contains("Trợ lý, đang chạy") && b.contains(">3<"), "{b}");
        let b = button(2, true);
        assert!(
            b.contains("Trợ lý, đang chờ bạn") && b.contains(">!<"),
            "{b}"
        );
        assert!(!button(0, false).contains("assistant-badge"));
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
    pub(super) fn braced(rest: &str) -> &str {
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

#[cfg(test)]
mod g19_tests;

#[cfg(test)]
mod g19b_tests;

#[cfg(test)]
mod g19c_tests;

#[cfg(test)]
mod g19d_tests;

#[cfg(test)]
mod g19e_tests;

#[cfg(test)]
mod g31_tests;
