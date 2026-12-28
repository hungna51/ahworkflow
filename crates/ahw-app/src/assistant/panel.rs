//! The assistant's state in the window and its panel (G19). The state lives in `app()`, so the
//! title bar, the bell and the panel read the same chats; polling goes on while the panel is
//! hidden.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::ask::{self, ASK_USER};
use ahw_core::assistant::confirm::Decision;
use ahw_core::assistant::muc_tieu::Goal;
use ahw_core::assistant::pool::{ChatCard, ChatInfo, ChatState};
use ahw_core::assistant::search::{Found, Query};
use ahw_core::assistant::session::{Line, SessionEvent as E};
use dioxus::prelude::*;

use super::claude::{self, now_ms};
use super::claude_ui::{Act, Extra, Pop, Switch};
use super::composer::{Menu, MenuKind, chosen, menu_of};
use super::find::OpenAt;
use super::later::Later;
use super::picker;
use super::question::AskDraft;
use super::queue::{Attach, Picked, attach_pasted, attach_path};
use super::{
    Assistant, AssistantCtx, BoxView, ChatBox, DraftView, MultiView, Reload, coordinator_id, lock,
    words,
};
use crate::bell::AssistantWaiting;
use crate::strings::t;

/// The signals of the assistant. `app()` reads only `settings`, `active` and `waiting`.
#[derive(Clone, Copy, PartialEq)]
pub struct AssistantState {
    pub settings: Signal<AssistantSettings>,
    pub active: Signal<Vec<(String, ChatState)>>,
    pub waiting: Signal<Vec<AssistantWaiting>>,
    chats: Signal<Vec<ChatInfo>>,
    current: Signal<Option<String>>,
    lines: Signal<Vec<Line>>,
    cards: Signal<Vec<ChatCard>>,
    drafts: Signal<Vec<DraftView>>,
    /// Why the last "Gộp" of a draft did nothing, by (chat, workflow).
    blocked: Signal<HashMap<(String, String), String>>,
    undo: Signal<Option<String>>,
    input: Signal<String>,
    error: Signal<Option<String>>,
    list_open: Signal<bool>,
    /// The list and the drafts are read from disk: slowly, or at once after a button changed them.
    fresh: Signal<bool>,
    queued: Signal<Vec<(u64, String)>>,
    later: Signal<Later>,
    goal: Signal<Option<Goal>>,
    chips: Signal<Vec<Attach>>,
    menu: Signal<Option<Menu>>,
    model_open: Signal<bool>,
    models: Signal<Vec<(String, String)>>,
    /// Half-filled question cards, by "chat/card".
    asks: Signal<BTreeMap<String, AskDraft>>,
    /// The pictures of questions on screen, by "chat/file".
    pictures: Signal<BTreeMap<String, Arc<str>>>,
    /// Engines, Claude Code's controls, hot or cold.
    extra: Signal<Extra>,
    /// The folder name of the tab on screen.
    workflow: Signal<String>,
}

impl AssistantState {
    pub fn shown(&self) -> bool {
        let s = self.settings.read();
        s.bubble && s.panel_open
    }

    /// Shows or hides the panel, and keeps it that way.
    pub fn show(mut self, ctx: &AssistantCtx, open: bool) {
        match ctx.assistant.save_panel(Some(open), None) {
            Ok(s) => self.settings.set(s),
            Err(e) => self.error.set(Some(e)),
        }
        self.fresh.set(true);
    }

    pub fn set_width(mut self, ctx: &AssistantCtx, width: u32) {
        match ctx.assistant.save_panel(None, Some(width)) {
            Ok(s) => self.settings.set(s),
            Err(e) => self.error.set(Some(e)),
        }
    }

    /// The chat on screen.
    pub fn chat(&self) -> Option<String> {
        self.current.peek().clone()
    }

    /// The list of chats is read again at once.
    pub fn reread(mut self) {
        self.fresh.set(true);
    }

    /// Puts chat `id` on screen, at line `line` of it.
    pub fn open_at(mut self, id: String, line: usize) {
        let root = format!("[data-role=assistant-box][data-chat=\"{id}\"]");
        if self.current.peek().as_ref() == Some(&id) {
            self.list_open.set(false);
        } else {
            self.open_chat(id);
        }
        super::jump(&root, line);
    }

    /// Puts chat `id` on screen.
    pub fn open_chat(mut self, id: String) {
        self.current.set(Some(id));
        self.lines.set(Vec::new());
        self.queued.set(Vec::new());
        self.later.set(Later::default());
        self.goal.set(None);
        self.error.set(None);
        self.list_open.set(false);
        // A box that asked about another chat goes with it.
        let mut extra = self.extra.write();
        extra.switching = None;
        extra.pop = None;
        drop(extra);
        self.fresh.set(true);
    }
}

/// What the bell says about each chat that waits for an answer, one line per chat.
pub fn waiting_of(cards: &[ChatCard]) -> Vec<AssistantWaiting> {
    let mut out: Vec<AssistantWaiting> = Vec::new();
    for c in cards {
        if out.iter().any(|w| w.chat == c.chat) {
            continue;
        }
        let what = if c.card.tool == ASK_USER {
            let n = ask::parse(&c.card.args).map_or(1, |q| q.len());
            t("assistant.wait_ask")
                .replace("{n}", &n.to_string())
                .replace("{what}", &c.card.summary)
        } else {
            let said = words::readable(&c.card.tool, &c.card.args, &c.card.summary);
            let what = match said.full {
                Some(full) => format!("{}: {full}", said.title),
                None => said.title,
            };
            t("assistant.wait_allow").replace("{what}", &what)
        };
        out.push(AssistantWaiting {
            chat: c.chat.clone(),
            what,
        });
    }
    out
}

/// The pictures the chat on screen and the waiting cards show: (chat, file) by "chat/file".
fn wanted_pictures(
    chat: &str,
    lines: &[Line],
    cards: &[ChatCard],
) -> BTreeMap<String, (String, String)> {
    let shown = lines.iter().filter_map(|l| match &l.event {
        E::AskPictures { questions, .. } => {
            Some((chat, serde_json::json!({ "questions": questions })))
        }
        _ => None,
    });
    let asking = (cards.iter())
        .filter(|c| c.card.tool == ASK_USER)
        .map(|c| (c.chat.as_str(), c.card.args.clone()));
    let mut out = BTreeMap::new();
    for (chat, args) in shown.chain(asking) {
        let Ok(mut questions) = ask::parse(&args) else {
            continue;
        };
        for (_, picture) in ask::pictures_mut(&mut questions) {
            if let Some(file) = &picture.file {
                out.insert(format!("{chat}/{file}"), (chat.to_owned(), file.clone()));
            }
        }
    }
    out
}

/// Makes the state and runs the polling loop; `on_open` opens a tab when a tool asks for it.
pub fn use_assistant(on_open: Callback<PathBuf>) -> AssistantState {
    let ctx = try_use_context::<AssistantCtx>();
    let reload = try_use_context::<Reload>();
    let first = ctx.clone();
    let state = AssistantState {
        settings: use_signal(move || {
            first.map_or_else(AssistantSettings::default, |c| c.assistant.settings())
        }),
        active: use_signal(Vec::new),
        waiting: use_signal(Vec::new),
        chats: use_signal(Vec::new),
        current: use_signal(|| None),
        lines: use_signal(Vec::new),
        cards: use_signal(Vec::new),
        drafts: use_signal(Vec::new),
        blocked: use_signal(HashMap::new),
        undo: use_signal(|| None),
        input: use_signal(String::new),
        error: use_signal(|| None),
        list_open: use_signal(|| false),
        fresh: use_signal(|| true),
        queued: use_signal(Vec::new),
        later: use_signal(Later::default),
        goal: use_signal(|| None),
        chips: use_signal(Vec::new),
        menu: use_signal(|| None),
        model_open: use_signal(|| false),
        models: use_signal(Vec::new),
        asks: use_signal(BTreeMap::new),
        pictures: use_signal(BTreeMap::new),
        extra: use_signal(Extra::default),
        workflow: use_signal(String::new),
    };
    use_future(move || {
        let ctx = ctx.clone();
        async move {
            let Some(AssistantCtx {
                assistant: a,
                opened,
            }) = ctx
            else {
                return;
            };
            let AssistantState {
                mut settings,
                mut active,
                mut waiting,
                mut chats,
                mut current,
                mut lines,
                mut cards,
                mut drafts,
                blocked,
                mut undo,
                mut error,
                mut fresh,
                mut queued,
                mut later,
                mut goal,
                mut models,
                mut asks,
                mut pictures,
                mut extra,
                workflow,
                list_open,
                model_open,
                ..
            } = state;
            let mut tick = 0u32;
            let mut was_busy = 0usize;
            let mut edits_seen = 0usize;
            let mut stuck_seen = None;
            loop {
                let bump = || {
                    if let Some(r) = reload {
                        let mut n = r.0;
                        *n.write() += 1;
                    }
                };
                let s = a.settings();
                if *settings.peek() != s {
                    settings.set(s);
                }
                let id = match current.peek().clone() {
                    Some(id) => id,
                    None => {
                        // The last chat of the user, not the coordinator the app made.
                        let pinned = coordinator_id(a.data_dir());
                        (a.list().into_iter())
                            .find(|c| pinned.as_ref() != Some(&c.id))
                            .map(|c| c.id)
                            .unwrap_or_default()
                    }
                };
                if !id.is_empty() {
                    if current.peek().is_none() {
                        current.set(Some(id.clone()));
                    }
                    let got = a.lines(&id);
                    let edits = (got.iter())
                        .filter(|l| matches!(l.event, E::ToolResult { ok: true, .. }))
                        .count();
                    if edits != edits_seen {
                        edits_seen = edits;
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
                let waits = a.queued(&id);
                if *queued.peek() != waits {
                    queued.set(waits);
                }
                if tick % 4 == 3
                    && let Err(e) = a.run_due(now_ms())
                {
                    error.set(Some(e));
                }
                let after = a.later(&id);
                if *later.peek() != after {
                    later.set(after);
                }
                let now = a.goal(&id);
                if *goal.peek() != now {
                    goal.set(now);
                }
                let stuck = a.stuck(&id);
                if stuck != stuck_seen {
                    if stuck.is_some() {
                        error.set(stuck.clone());
                    }
                    stuck_seen = stuck;
                }
                let now = a.pending_cards();
                if *cards.peek() != now {
                    let lines = waiting_of(&now);
                    if *waiting.peek() != lines {
                        waiting.set(lines);
                    }
                    // Answers of cards that are gone.
                    if !asks.peek().is_empty() {
                        asks.write().retain(|k, _| {
                            now.iter()
                                .any(|c| *k == format!("{}/{}", c.chat, c.card.id))
                        });
                    }
                    cards.set(now);
                }
                // Read once: a kept picture never changes.
                let wanted = wanted_pictures(&id, &lines.peek(), &cards.peek());
                if !pictures.peek().keys().eq(wanted.keys()) {
                    let loaded = wanted
                        .into_iter()
                        .filter_map(|(key, (chat, file))| {
                            let kept = pictures.peek().get(&key).cloned();
                            Some((key, kept.or_else(|| a.picture(&chat, &file))?))
                        })
                        .collect();
                    if *pictures.peek() != loaded {
                        pictures.set(loaded);
                    }
                }
                let busy = a.active();
                // A turn ended: it may have merged its draft into a workflow.
                if busy.len() < was_busy {
                    bump();
                    fresh.set(true);
                    let used = picker::tab_of(settings.peek().model.as_deref());
                    a.claude().ask(a.data_dir(), used, LOOKING_MS);
                }
                was_busy = busy.len();
                if *active.peek() != busy {
                    active.set(busy);
                }
                let shown = settings.peek().bubble && settings.peek().panel_open;
                if tick % UPDATE_TICKS == UPDATE_TICKS - 1 {
                    a.claude().update_daily(a.data_dir());
                }
                if shown && (tick.is_multiple_of(4) || *fresh.peek()) {
                    fresh.set(false);
                    a.preset();
                    let used = picker::tab_of(settings.peek().model.as_deref());
                    let tab = extra.peek().tab.filter(|_| *model_open.peek());
                    let open = *model_open.peek() || extra.peek().pop == Some(Pop::Limits);
                    let age = limits_age(open, was_busy > 0);
                    a.claude().ask(a.data_dir(), tab.unwrap_or(used), age);
                    let list = a.chats();
                    if *chats.peek() != list {
                        chats.set(list);
                    }
                    let list = a.model_list();
                    if *models.peek() != list {
                        models.set(list);
                    }
                    let mut now = extra.peek().clone();
                    let marked: Vec<String> = if *list_open.peek() {
                        chats.peek().iter().map(|c| c.id.clone()).collect()
                    } else {
                        Vec::new()
                    };
                    fill(&a, &mut now, &id, &workflow.peek(), &marked);
                    if *extra.peek() != now {
                        extra.set(now);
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
                // After the turns that ended are seen, so their merges reach the canvases.
                a.pump();
                if tick % 4 == 1 {
                    a.check_goals();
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
    state
}

/// What the panel shows about engines: the chosen one, the chat on screen and `listed`.
pub(super) fn fill(a: &Assistant, x: &mut Extra, chat: &str, workflow: &str, listed: &[String]) {
    let s = a.settings();
    x.claude = s
        .model
        .as_deref()
        .is_some_and(|m| claude::alias_of(m).is_some());
    x.status = a.claude().status();
    x.mode = s.claude_mode;
    x.effort = s.effort();
    x.folders = claude::folders(a.data_dir(), &s, workflow);
    x.warm_hours = s.warm_hours;
    x.engines = a.claude().engines();
    x.api = a.api_models();
    let now = now_ms();
    x.mark = a.heat_at(chat, now);
    x.can_ping = a.claude().can_ping(chat);
    x.marks = (listed.iter())
        .filter_map(|id| Some((id.clone(), a.heat_at(id, now)?)))
        .collect();
    // Looked up only when something of Claude Code is on screen.
    let wanted = x.claude || x.pop == Some(Pop::Guide);
    if wanted && x.status.is_none() {
        a.claude().refresh();
    }
}

/// How old the models and limits may be: something of them is open, a turn runs, or neither.
const LOOKING_MS: u64 = 60_000;
const BUSY_MS: u64 = 3 * 60_000;
const IDLE_MS: u64 = 15 * 60_000;
/// The age above for what is going on.
pub fn limits_age(open: bool, running: bool) -> u64 {
    match (open, running) {
        (true, _) => LOOKING_MS,
        (false, true) => BUSY_MS,
        (false, false) => IDLE_MS,
    }
}

/// Looks of the loop between two looks at the daily update: one minute.
const UPDATE_TICKS: u32 = 240;

/// Pasted pictures of the box reach Rust through this; a new one replaces the old listener.
const PASTE_JS: &str = r#"
if (window.__ahwPaste) document.removeEventListener('paste', window.__ahwPaste);
window.__ahwPaste = (e) => {
  if (!e.target || e.target.dataset.role !== 'assistant-input') return;
  const files = [...(e.clipboardData?.items || [])]
    .filter((i) => i.kind === 'file' && i.type.startsWith('image/'))
    .map((i) => i.getAsFile()).filter(Boolean);
  if (!files.length) return;
  e.preventDefault();
  for (const f of files) {
    const r = new FileReader();
    r.onload = () => dioxus.send([f.type, String(r.result).split(',')[1] || '']);
    r.readAsDataURL(f);
  }
};
document.addEventListener('paste', window.__ahwPaste);
await new Promise(() => {});
"#;

/// The panel's content; `workflow` is the folder name of the tab on screen.
#[component]
pub fn AssistantPanel(
    state: AssistantState,
    workflow: String,
    /// "Thêm model API": opens the Model page.
    on_add_model: EventHandler<()>,
) -> Element {
    let Some(ctx) = try_use_context::<AssistantCtx>() else {
        return rsx! {};
    };
    let reload = try_use_context::<Reload>();
    let bump = move || {
        if let Some(r) = reload {
            let mut n = r.0;
            *n.write() += 1;
        }
    };
    let AssistantState {
        settings,
        active,
        chats,
        mut current,
        mut lines,
        cards,
        drafts,
        mut blocked,
        undo,
        mut input,
        mut error,
        mut list_open,
        mut fresh,
        mut queued,
        mut later,
        mut goal,
        mut chips,
        mut menu,
        mut model_open,
        models,
        mut asks,
        pictures,
        mut extra,
        workflow: mut on_screen,
        ..
    } = state;
    if *on_screen.peek() != workflow {
        on_screen.set(workflow.clone());
        fresh.set(true);
    }
    // Redraws what depends on the settings at once, not at the next look of the loop.
    let refill = {
        let a = ctx.assistant.clone();
        move || {
            let mut x = extra.peek().clone();
            let chat = current.peek().clone().unwrap_or_default();
            let listed: Vec<String> = x.marks.keys().cloned().collect();
            fill(&a, &mut x, &chat, &on_screen.peek(), &listed);
            extra.set(x);
            fresh.set(true);
        }
    };
    use_future(move || async move {
        let mut pasted = document::eval(PASTE_JS);
        while let Ok((kind, data)) = pasted.recv::<(String, String)>().await {
            match attach_pasted(&kind, data) {
                Ok(one) => chips.write().push(one),
                Err(e) => error.set(Some(e)),
            }
        }
    });
    let mut found = use_signal(|| None::<Result<Found, String>>);
    // Only the newest question may change what is shown.
    let mut asked = use_signal(|| 0u64);
    let on_find = {
        let a = ctx.assistant.clone();
        move |q: Option<Query>| {
            let mine = *asked.peek() + 1;
            asked.set(mine);
            let Some(q) = q else {
                return found.set(None);
            };
            let a = a.clone();
            spawn(async move {
                tokio::time::sleep(Duration::from_millis(200)).await;
                if *asked.peek() != mine {
                    return;
                }
                let got = tokio::task::spawn_blocking(move || a.search(&q)).await;
                if *asked.peek() == mine {
                    found.set(Some(got.map_err(|e| e.to_string()).and_then(|r| r)));
                }
            });
        }
    };
    let open_at = try_use_context::<OpenAt>();
    let a = ctx.assistant.clone();
    let current_running = current
        .read()
        .as_ref()
        .is_some_and(|id| active.read().iter().any(|(c, _)| c == id));
    let send = {
        let a = a.clone();
        let workflow = workflow.clone();
        move |()| {
            let text = input.peek().trim().to_owned();
            let attached = chips.peek().clone();
            if text.is_empty() && attached.is_empty() {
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
            // Another engine than the chat's: never without asking.
            if let Some(model) = a.needs_switch(&id) {
                extra.write().switching = Some(Switch {
                    chat: id,
                    model,
                    send: true,
                });
                return;
            }
            match a.post(&id, &text, &attached, &workflow) {
                // The text and the attachments stay when nothing was taken.
                Err(e) => error.set(Some(e)),
                Ok(_) => {
                    input.set(String::new());
                    chips.set(Vec::new());
                    menu.set(None);
                    error.set(None);
                    queued.set(a.queued(&id));
                    fresh.set(true);
                }
            }
        }
    };
    // The list that goes with what is typed.
    let listed = {
        let a = a.clone();
        let workflow = workflow.clone();
        move |kind: MenuKind, query: &str| {
            let items = match kind {
                MenuKind::Slash => a
                    .slash_items()
                    .into_iter()
                    .filter(|(n, _)| n.contains(query))
                    .collect(),
                MenuKind::At => a
                    .mentions(&workflow, query)
                    .into_iter()
                    .map(|p| (p, String::new()))
                    .collect(),
            };
            Menu { kind, items }
        }
    };
    let on_input = {
        let listed = listed.clone();
        move |v: String| {
            menu.set(menu_of(&v).map(|(kind, q)| listed(kind, q)));
            model_open.set(false);
            input.set(v);
        }
    };
    let attach = move |()| {
        spawn(async move {
            let picked = rfd::AsyncFileDialog::new()
                .set_title(t("assistant.attach"))
                .pick_files()
                .await;
            for f in picked.unwrap_or_default() {
                match attach_path(f.path()) {
                    Ok(one) => chips.write().push(one),
                    Err(e) => error.set(Some(e)),
                }
            }
        });
    };
    let new_chat = {
        let a = a.clone();
        move |()| match a.new_chat() {
            Ok(id) => {
                state.open_chat(id);
                lines.set(Vec::new());
            }
            Err(e) => error.set(Some(e)),
        }
    };
    let stop = a.clone();
    let stop_one = a.clone();
    let decide = a.clone();
    let decide_chat = a.clone();
    let undo_it = a.clone();
    let rename = a.clone();
    let merge = a.clone();
    let discard = a.clone();
    let drop_queued = a.clone();
    let on_later = a.clone();
    let on_goal = a.clone();
    let pick_model = a.clone();
    let close = ctx.clone();
    let act = {
        let a = a.clone();
        let mut send = send.clone();
        let mut refill = refill.clone();
        move |act: Act| {
            let done = match act {
                Act::Toggle(pop) => {
                    let open = extra.peek().pop;
                    extra.write().pop = (open != Some(pop)).then_some(pop);
                    menu.set(None);
                    model_open.set(false);
                    list_open.set(false);
                    Ok(())
                }
                Act::Mode(m) => {
                    extra.write().pop = None;
                    a.set_mode(m)
                }
                Act::Effort(e) => a.set_effort(&e),
                Act::Tab(tab) => {
                    let mut x = extra.write();
                    x.tab = Some(tab);
                    x.more = false;
                    Ok(())
                }
                Act::More => {
                    let more = extra.peek().more;
                    extra.write().more = !more;
                    Ok(())
                }
                Act::AddModel => {
                    model_open.set(false);
                    on_add_model.call(());
                    Ok(())
                }
                Act::AddFolder => {
                    let a = a.clone();
                    let mut refill = refill.clone();
                    spawn(async move {
                        let picked = rfd::AsyncFileDialog::new()
                            .set_title(t("assistant.folder_add"))
                            .pick_folder()
                            .await;
                        if let Some(dir) = picked {
                            match a.add_folder(dir.path()) {
                                Ok(()) => refill(),
                                Err(e) => error.set(Some(e)),
                            }
                        }
                    });
                    Ok(())
                }
                Act::DropFolder(dir) => a.drop_folder(&dir),
                Act::Keep(on) => {
                    let chat = current.peek().clone().unwrap_or_default();
                    let done = a.set_keep(&chat, on);
                    if done.is_ok() && on {
                        a.start_warmer();
                    }
                    done
                }
                Act::Recheck => {
                    a.claude().refresh();
                    Ok(())
                }
                Act::SwitchNo => {
                    extra.write().switching = None;
                    Ok(())
                }
                Act::SwitchYes => {
                    let wanted = extra.write().switching.take();
                    match wanted {
                        Some(s) => {
                            let done = a.switch(&s.chat, &s.model);
                            if done.is_ok() && s.send {
                                send(());
                            }
                            done
                        }
                        None => Ok(()),
                    }
                }
            };
            match done {
                Ok(()) => refill(),
                Err(e) => error.set(Some(e)),
            }
        }
    };
    let mut refill_pick = refill.clone();
    let pinned = coordinator_id(ctx.assistant.data_dir());
    let coordinating = pinned.is_some() && current() == pinned;
    rsx! {
        ChatBox {
            pinned,
            top: coordinating.then(|| rsx! { crate::order_ai::service::CoordinatorTable {} }),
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
            queued: queued(),
            later: later(),
            goal: goal(),
            on_goal: move |act| {
                if let Some(id) = current() {
                    error.set(on_goal.act_goal(&id, act).err());
                    goal.set(on_goal.goal(&id));
                }
            },
            on_later: move |act| {
                if let Some(id) = current() {
                    if let Err(e) = on_later.act_later(&id, act) {
                        error.set(Some(e));
                    }
                    later.set(on_later.later(&id));
                }
            },
            chips: chips.read().iter().map(|c| c.name.clone()).collect::<Vec<_>>(),
            menu: menu(),
            models: models(),
            model: settings.read().model.clone(),
            model_open: model_open(),
            asks: asks.peek().clone(),
            pictures: pictures(),
            on_input,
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
            found: found(),
            on_find,
            on_open_at: move |(id, line): (String, usize)| match open_at {
                Some(OpenAt(open)) => open.call((id, line)),
                None => state.open_at(id, line),
            },
            on_toggle_list: move |()| {
                // The box starts empty each time.
                asked += 1;
                found.set(None);
                list_open.set(!list_open());
                model_open.set(false);
                menu.set(None);
                fresh.set(true);
            },
            on_open_chat: move |id| state.open_chat(id),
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
            on_decide_chat: move |(chat, card, d): (String, String, Decision)| {
                decide_chat.decide_in(&chat, &card, d);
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
            on_close: move |()| state.show(&close, false),
            on_drop_queued: move |key: u64| {
                if let Some(id) = current() {
                    drop_queued.drop_queued(&id, key);
                    queued.set(drop_queued.queued(&id));
                    error.set(None);
                }
            },
            on_attach: attach,
            on_remove_chip: move |i: usize| {
                if i < chips.peek().len() {
                    chips.write().remove(i);
                }
            },
            on_slash: move |()| {
                model_open.set(false);
                let open = menu.peek().as_ref().is_some_and(|m| m.kind == MenuKind::Slash);
                menu.set((!open).then(|| listed(MenuKind::Slash, "")));
            },
            on_menu_pick: move |value: String| {
                let kind = menu.peek().as_ref().map(|m| m.kind);
                if let Some(kind) = kind {
                    let text = chosen(&input.peek(), kind, &value);
                    input.set(text);
                    menu.set(None);
                }
            },
            on_model_toggle: move |()| {
                menu.set(None);
                list_open.set(false);
                let mut x = extra.write();
                (x.tab, x.more, x.pop) = (None, false, None);
                drop(x);
                model_open.set(!model_open());
                fresh.set(true);
            },
            on_model: move |id: String| {
                let chat = current.peek().clone().unwrap_or_default();
                let picked = pick_model.pick(&chat, &id);
                // The list stays for the effort of the new model.
                model_open.set(picked == Ok(Picked::Done));
                match picked {
                    Ok(Picked::Done) => {
                        error.set(None);
                        extra.write().pop = None;
                    }
                    Ok(Picked::Ask) => {
                        extra.write().switching = Some(Switch { chat, model: id, send: false });
                    }
                    Ok(Picked::Install) => extra.write().pop = Some(Pop::Guide),
                    Err(e) => error.set(Some(e)),
                }
                refill_pick();
            },
            on_dismiss: move |()| {
                menu.set(None);
                model_open.set(false);
                extra.write().pop = None;
            },
            extra: extra(),
            on_claude: act,
            on_ask: move |(key, draft): (String, AskDraft)| {
                asks.write().insert(key, draft);
            },
        }
    }
}
