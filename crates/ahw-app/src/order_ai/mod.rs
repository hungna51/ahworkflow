//! The AI tab of the order window (G19 spec 31 to 33, 46 and 48): the chat of the order's one
//! session. The plugin only says where the tab goes (`doc.tab`); `hub.rs` runs the sessions.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ahw_core::assistant::app::AiAct;
use ahw_core::assistant::ask::{self, ASK_USER, Picture};
use ahw_core::assistant::confirm::{Card, Decision};
use ahw_core::assistant::session::{Line, SessionEvent};
use ahw_core::context::Context;
use ahw_core::donai::SendKind;
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::outbox::Status as Sent;
use ahw_core::donai::teams::{PluginRun, SystemPlugin};
use ahw_core::donai::watchdog::Found;
use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugins::PluginManager;
use dioxus::prelude::*;
use serde_json::{Value, json};

use crate::assistant::picture::Shown;
use crate::assistant::{
    Act, AskCard, ConfirmCard, Extra, Mark, Pop, Quota, Transcript, burst, cold_line, heat_button,
    heat_popup, orbit, quota_popup, quota_ring,
};
use crate::order_window::OrderOpen;
use crate::strings::t;

#[cfg(test)]
mod drop_tests;
#[cfg(test)]
mod fix_tests;
#[cfg(test)]
mod folder_tests;
#[cfg(test)]
mod heat_tests;
pub mod hub;
pub mod intake;
#[cfg(test)]
mod intake_tests;
mod now;
#[cfg(test)]
mod quiet_tests;
pub mod service;
pub mod table;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wait_tests;
pub mod watch;
#[cfg(test)]
mod watch_tests;

pub use ahw_core::donai::teams::teams_tab;
use hub::{OrderAi, Session};

/// The Teams plugin, ready to run.
pub fn teams_plugin(manager: &PluginManager) -> Option<(String, Arc<dyn PluginRun>)> {
    let (id, dir, tab) = teams_tab(manager)?;
    let env = manager.process_env(&id).ok()?;
    let program = tab.first().cloned()?;
    Some((id, Arc::new(SystemPlugin::new(dir, program, env))))
}

/// What the window needs to reach the order sessions; absent in tests.
#[derive(Clone)]
pub struct AiEnv {
    pub ctx: Context,
    pub data_dir: PathBuf,
}

#[derive(Clone)]
pub struct AiCtx(pub Option<AiEnv>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    None,
    /// A card waits for the PO.
    ForYou,
    Queued,
    Running,
    /// There is a chat and nothing runs.
    Idle,
}

/// A send that waits for the PO.
#[derive(Debug, Clone, PartialEq)]
pub struct SendCard {
    pub id: String,
    pub kind: SendKind,
    pub status: Sent,
    pub to: Vec<String>,
    pub text: String,
    pub files: Vec<String>,
    /// Those of the files that are pictures: (name, `data:` address).
    pub pictures: Vec<(String, Arc<str>)>,
    /// (role of the column, new value).
    pub columns: Vec<(String, String)>,
    /// An earlier send of this kind may have arrived.
    pub warn: bool,
}

/// The company an order is of, and those it may be given to (G30).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CompanyView {
    /// `None`: nobody's yet, and no turn starts.
    pub now: Option<String>,
    /// Id and name.
    pub all: Vec<(String, String)>,
    /// The chat was begun for another company.
    pub moved: bool,
}

/// What the tab shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PaneView {
    /// `None`: this app has no companies.
    pub company: Option<CompanyView>,
    pub lines: Vec<Line>,
    pub running: bool,
    pub status: Status,
    pub queued: Vec<String>,
    pub cards: Vec<Card>,
    pub sends: Vec<SendCard>,
    pub pictures: BTreeMap<String, Arc<str>>,
    /// The order has a session.
    pub started: bool,
    /// Why something did not happen.
    pub notice: Option<String>,
    /// What the watchdog found in the turn that runs (G32).
    pub watch: Vec<Found>,
    /// The chosen model of Claude Code; empty for its default.
    pub model: String,
    /// Hot or cold; `None` while the chat has no turn.
    pub mark: Option<Mark>,
    /// The chat had a turn since the app started, so a ping can repeat it.
    pub can_ping: bool,
    pub warm_hours: u32,
    /// The explanation of the mark is open.
    pub heat_open: bool,
    /// The usage limits of Claude Code, once known.
    pub quota: Option<Quota>,
    pub quota_open: bool,
}

/// What a control of the tab does.
#[derive(Debug, Clone)]
pub enum PaneAct {
    Start,
    Send(String),
    Input(String),
    Stop,
    Decide(String, Decision),
    AskOwner(String),
    Approve(String),
    Reject(String),
    DropQueued(usize),
    /// Opens or closes the explanation of the hot or cold mark.
    Explain,
    /// Opens or closes the usage limits.
    Quota,
    /// The "Giữ ấm chat này" switch.
    Keep(bool),
    /// Gives this order to a company.
    Company(String),
    /// The next message begins a new chat.
    NewChat,
}

const PRIMARY: &str = "rounded-md border border-[var(--accent-c)] bg-[var(--accent-c)] px-3 py-1 font-semibold text-[var(--accent-fg)] disabled:opacity-45";
const PLAIN: &str =
    "rounded-md border border-[var(--border-c)] px-3 py-1 hover:bg-[var(--hover-bg)]";

const SMALL: &str = "shrink-0 rounded-md border border-[var(--border-c)] px-2 py-0.5 text-xs hover:bg-[var(--hover-bg)]";

fn status_words(s: Status) -> &'static str {
    match s {
        Status::None => t("order.ai.none_status"),
        Status::ForYou => t("order.ai.for_you"),
        Status::Queued => t("order.ai.queued"),
        Status::Running => t("order.ai.running"),
        Status::Idle => t("order.ai.idle"),
    }
}

fn company_line(view: &CompanyView, on: EventHandler<PaneAct>) -> Element {
    let now = view.now.clone().unwrap_or_default();
    rsx! {
        div { class: "flex flex-wrap items-center gap-2 text-sm", "data-role": "ai-company",
            label { r#for: "ai-cong-ty", class: "text-[var(--text-muted)]", {t("order.ai.company")} }
            select {
                id: "ai-cong-ty",
                class: "min-w-0 max-w-full rounded-md border border-[var(--border-c)] bg-[var(--surface)] px-2 py-1",
                value: "{now}",
                onchange: move |e| {
                    let ma = e.value();
                    if !ma.is_empty() {
                        on.call(PaneAct::Company(ma));
                    }
                },
                if view.now.is_none() {
                    option { value: "", selected: true, {t("order.ai.company_none")} }
                }
                for (ma , ten) in view.all.iter() {
                    option { key: "{ma}", value: "{ma}", selected: *ma == now, "{ten}" }
                }
            }
            if view.moved {
                button {
                    r#type: "button",
                    class: SMALL,
                    onclick: move |_| on.call(PaneAct::NewChat),
                    {t("order.ai.new_chat")}
                }
            }
        }
    }
}

fn joined(list: &[String], none: &'static str) -> String {
    if list.is_empty() {
        t(none).to_owned()
    } else {
        list.join(", ")
    }
}

/// The columns a send changes, in words.
pub fn send_columns(card: &SendCard) -> Vec<String> {
    (card.columns.iter())
        .map(|(role, value)| {
            let name = if role == "trang_thai" && card.kind == SendKind::Question {
                t("order.ai.status_added")
            } else if role == "trang_thai" {
                t("order.ai.status_column")
            } else {
                role.as_str()
            };
            format!("{name}: {value}")
        })
        .collect()
}

fn send_card(card: &SendCard, on: EventHandler<PaneAct>) -> Element {
    let title = match card.kind {
        SendKind::Check => t("order.ai.send_check"),
        SendKind::Submit => t("order.ai.send_submit"),
        SendKind::Question => t("order.ai.send_question"),
        SendKind::Unable => t("order.ai.send_unable"),
    };
    let columns = send_columns(card);
    let rows = [
        (t("order.ai.to"), joined(&card.to, "order.ai.no_tag")),
        (t("order.ai.message"), card.text.clone()),
        (t("order.ai.files"), joined(&card.files, "order.ai.no_file")),
        (
            t("order.ai.columns"),
            joined(&columns, "order.ai.no_column"),
        ),
    ];
    let (ok, drop) = (card.id.clone(), card.id.clone());
    rsx! {
        section {
            key: "{card.id}",
            class: "shrink-0 rounded-xl border border-[var(--warn)] bg-[var(--surface)] p-3",
            "aria-label": t("order.ai.send_label"),
            "data-role": "send-card",
            h3 { class: "font-semibold", {title} }
            dl { class: "mt-2 grid grid-cols-[74px_1fr] gap-x-2.5 gap-y-1",
                for (name, value) in rows {
                    dt { class: "text-[var(--text-muted)]", {name} }
                    dd { class: "min-w-0 whitespace-pre-wrap break-words", {value} }
                }
            }
            if !card.pictures.is_empty() {
                div { class: "mt-2 flex flex-wrap gap-2",
                    for (i, (name, url)) in card.pictures.iter().enumerate() {
                        Shown {
                            key: "{i}",
                            picture: Picture { alt: name.clone(), source: Some(name.clone()), ..Picture::default() },
                            url: Some(Arc::clone(url)),
                        }
                    }
                }
            }
            if card.warn {
                p { class: "mt-2 text-[var(--err)]", role: "alert", {t("order.ai.warn_unknown")} }
            } else if card.status == Sent::Failed {
                p { class: "mt-2 text-[var(--err)]", {t("order.ai.warn_failed")} }
            }
            div { class: "mt-3 flex gap-2",
                button {
                    class: PRIMARY,
                    r#type: "button",
                    "data-role": "send-ok",
                    onclick: move |_| on.call(PaneAct::Approve(ok.clone())),
                    {t("order.ai.send")}
                }
                button {
                    class: PLAIN,
                    r#type: "button",
                    "data-role": "send-drop",
                    onclick: move |_| on.call(PaneAct::Reject(drop.clone())),
                    {t("order.ai.drop")}
                }
            }
        }
    }
}

/// The tab's content; `input` is what the composer holds. `wait`: the order is being read again, so
/// nothing new is given to the AI.
#[component]
pub fn AiPane(
    view: PaneView,
    input: String,
    #[props(default)] wait: bool,
    on: EventHandler<PaneAct>,
) -> Element {
    let empty = input.trim().is_empty();
    let footer = if view.model.is_empty() {
        t("order.ai.footer_default").to_owned()
    } else {
        t("order.ai.footer").replace("{model}", &view.model)
    };
    let typed = input.clone();
    let sent = input.clone();
    // The mark and its switch are those of the main panel.
    let heat = Extra {
        mark: view.mark,
        pop: view.heat_open.then_some(Pop::Heat),
        can_ping: view.can_ping,
        warm_hours: view.warm_hours,
        ..Extra::default()
    };
    let claude = use_callback(move |act: Act| match act {
        Act::Toggle(_) => on.call(PaneAct::Explain),
        Act::Keep(keep) => on.call(PaneAct::Keep(keep)),
        _ => {}
    });
    let (open, quota_open) = (view.heat_open, view.quota_open);
    let mut bursts = use_signal(|| 0u32);
    let mut send = move |text: String| {
        if !empty {
            bursts += 1;
        }
        on.call(PaneAct::Send(text));
    };
    let strip = !view.cards.is_empty() || !view.sends.is_empty() || !view.queued.is_empty();
    rsx! {
        section {
            class: "relative flex min-h-0 flex-1 flex-col gap-2 text-[13px] leading-normal",
            "aria-label": t("order.ai.label"),
            "data-role": "ai-tab",
            // Esc closes a card or a picture here, never the window.
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    if open {
                        on.call(PaneAct::Explain);
                    }
                    if quota_open {
                        on.call(PaneAct::Quota);
                    }
                }
            },
            div { class: "flex shrink-0 items-center gap-2",
                {heat_button(&heat, claude)}
                p { class: "min-w-0 flex-1 text-right text-xs text-[var(--text-muted)]", role: "status", "data-role": "ai-status", {status_words(view.status)} }
            }
            {heat_popup(&heat, claude)}
            if let Some(company) = &view.company {
                {company_line(company, on)}
            }
            if let Some(why) = view.notice.clone() {
                p { class: "max-h-20 shrink-0 overflow-y-auto break-words text-[var(--err)]", role: "alert", "data-role": "ai-note", {why} }
            }
            for (i, f) in view.watch.iter().enumerate() {
                div { key: "watch{i}", class: "max-h-28 shrink-0 overflow-y-auto break-words rounded-xl border border-[var(--warn)] bg-[var(--surface)] px-3 py-2", role: "status", "data-role": "ai-watch",
                    p { strong { {t("watch.title")} } ": " {f.words.clone()} }
                    p { class: "text-xs text-[var(--text-muted)]", {t("watch.quote")} " " q { {f.quote.clone()} } }
                }
            }
            if view.started {
                Transcript { lines: view.lines.clone(), running: view.running, pictures: view.pictures.clone() }
            } else {
                div { class: "flex flex-1 flex-col items-start gap-1", "data-role": "ai-empty",
                    p { class: "font-semibold", {t("order.ai.empty")} }
                    p { class: "mb-2 text-[var(--text-muted)]", {t("order.ai.empty_hint")} }
                    button {
                        class: PRIMARY,
                        r#type: "button",
                        "data-role": "ai-start",
                        disabled: wait,
                        onclick: move |_| on.call(PaneAct::Start),
                        {t("order.ai.start")}
                    }
                }
            }
            if strip {
                div { class: "flex min-h-0 flex-col gap-2 overflow-y-auto",
                    for card in view.cards.clone() {
                        if card.tool != ASK_USER {
                            ConfirmCard {
                                key: "{card.id}",
                                card: card.clone(),
                                chat_name: None,
                                on_decide: {
                                    let id = card.id.clone();
                                    move |d| on.call(PaneAct::Decide(id.clone(), d))
                                },
                            }
                        } else if let Ok(questions) = ask::parse(&card.args) {
                            div { key: "{card.id}", class: "flex shrink-0 flex-col items-start gap-1.5",
                                div { class: "w-full",
                                    AskCard {
                                        id: "order-{card.id}",
                                        questions,
                                        pictures: view.pictures.clone(),
                                        on_decide: {
                                            let id = card.id.clone();
                                            move |d| on.call(PaneAct::Decide(id.clone(), d))
                                        },
                                    }
                                }
                                button {
                                    class: PLAIN,
                                    r#type: "button",
                                    "data-role": "ask-owner",
                                    onclick: {
                                        let id = card.id.clone();
                                        move |_| on.call(PaneAct::AskOwner(id.clone()))
                                    },
                                    {t("order.ai.ask_owner")}
                                }
                            }
                        }
                    }
                    for card in view.sends.iter() {
                        {send_card(card, on)}
                    }
                    for (i, text) in view.queued.iter().enumerate() {
                        div { key: "q{i}", class: "flex shrink-0 items-center gap-2 rounded-[10px] border border-dashed border-[var(--border-c)] py-1 pl-3 pr-1.5", "data-role": "queued",
                            span { class: "min-w-0 flex-1 break-words",
                                span { class: "text-xs text-[var(--text-muted)]", {t("assistant.queue_label")} " " }
                                {text.clone()}
                            }
                            button {
                                class: SMALL,
                                r#type: "button",
                                "data-role": "queued-drop",
                                onclick: move |_| on.call(PaneAct::DropQueued(i)),
                                {t("order.ai.drop")}
                            }
                        }
                    }
                }
            }
            {cold_line(&heat)}
            div { class: "relative flex shrink-0 items-end gap-2 rounded-xl border border-[var(--border-c)] bg-[var(--surface-2)] p-2 focus-within:border-[var(--accent-c)]",
                if view.running {
                    {orbit()}
                }
                if let Some(q) = view.quota.as_ref().filter(|_| quota_open) {
                    {quota_popup(q)}
                }
                {burst(bursts(), "right:32px;bottom:24px")}
                textarea {
                    class: "block min-w-0 flex-1 resize-none border-0 bg-transparent px-1.5 py-1 focus-visible:outline-none",
                    rows: "2",
                    spellcheck: "false",
                    "aria-label": t("order.ai.input"),
                    placeholder: t("order.ai.placeholder"),
                    "data-role": "ai-input",
                    value: typed,
                    oninput: move |e| on.call(PaneAct::Input(e.value())),
                    onkeydown: move |e: KeyboardEvent| {
                        if e.key() == Key::Enter && !e.modifiers().shift() && !e.is_composing() {
                            e.prevent_default();
                            if !wait {
                                send(input.clone());
                            }
                        }
                    },
                }
                if view.running {
                    button {
                        class: PLAIN,
                        r#type: "button",
                        "data-role": "ai-stop",
                        onclick: move |_| on.call(PaneAct::Stop),
                        {t("order.ai.stop")}
                    }
                }
                button {
                    class: PRIMARY,
                    r#type: "button",
                    "data-role": "ai-send",
                    disabled: empty || wait,
                    onclick: move |_| send(sent.clone()),
                    {t("order.ai.send")}
                }
            }
            div { class: "flex shrink-0 items-center text-xs text-[var(--text-muted)]",
                p { class: "min-w-0 flex-1", "data-role": "ai-footer", {footer} }
                if let Some(q) = view.quota.as_ref() {
                    {quota_ring(q, quota_open, EventHandler::new(move |()| on.call(PaneAct::Quota)))}
                }
            }
        }
    }
}

/// The hub and the session of the order of window `o`.
fn open(env: &AiEnv, o: &OrderOpen) -> Result<(Arc<OrderAi>, Arc<Session>), String> {
    let hub = OrderAi::shared(&env.data_dir, env.ctx.clone())?;
    let process = match &o.manager {
        Some(m) => m.process_env(&o.plugin)?,
        None => ProcessEnv::default(),
    };
    let program = o.tab.first().cloned().unwrap_or_default();
    let plugin = SystemPlugin::new(o.dir.clone(), program, process);
    let order = OrderRef {
        plugin: o.plugin.clone(),
        source: o.source.clone(),
        id: o.id.clone(),
    };
    let session = hub.session(order, &o.code, Arc::new(plugin));
    Ok((hub, session))
}

/// What the assistant does to the session of an order (G22 item 28).
pub fn asked(
    manager: &PluginManager,
    env: &AiEnv,
    source: String,
    id: String,
    code: &str,
    act: AiAct,
) -> Result<Value, String> {
    let none = || t("assistant.no_orders").to_owned();
    let (plugin, run) = teams_plugin(manager).ok_or_else(none)?;
    let hub = OrderAi::shared(&env.data_dir, env.ctx.clone())?;
    let s = hub.session(OrderRef { plugin, source, id }, code, run);
    do_asked(&hub, &s, act)
}

fn do_asked(hub: &OrderAi, s: &Session, act: AiAct) -> Result<Value, String> {
    let started = hub.view(s).started;
    let act = match act {
        AiAct::Look => None,
        AiAct::Start if started => return Err(t("order.ai.has_session").into()),
        AiAct::Start => Some(PaneAct::Start),
        // Also one whose session did not open yet, but waits its turn.
        AiAct::Stop if started || !hub.work_of(&s.order().key()).is_empty() => {
            hub.clear_order(&s.order().key())?;
            None
        }
        _ if !started => return Err(t("order.ai.no_session").into()),
        AiAct::Send(text) => Some(PaneAct::Send(text)),
        AiAct::Keep(on) => Some(PaneAct::Keep(on)),
        AiAct::Stop => None,
    };
    if let Some(act) = act {
        hub.act(s, act)?;
    }
    let now = hub.view(s);
    let said = (now.lines.iter().rev()).find_map(|l| match &l.event {
        SessionEvent::Assistant { text, .. } if !text.trim().is_empty() => Some(text.as_str()),
        _ => None,
    });
    let status = match now.status {
        Status::None => "none",
        Status::ForYou => "waits_for_the_user",
        Status::Queued => "queued",
        Status::Running => "running",
        Status::Idle => "idle",
    };
    Ok(json!({
        "started": now.started,
        "status": status,
        "queued": now.queued,
        "waiting_cards": now.cards.iter().map(|c| &c.summary).collect::<Vec<_>>(),
        "sends": now.sends.len(),
        "keep_warm": now.mark.as_ref().map(|m| m.keep),
        "last_words": said,
        "notice": now.notice,
        "watch": now.watch.iter().map(|f| json!({ "problem": f.words, "quote": f.quote })).collect::<Vec<_>>(),
    }))
}

/// The AI tab of the window of order `o`. Draws nothing without [`AiCtx`].
#[component]
pub fn AiTab(
    o: OrderOpen,
    code: String,
    #[props(default)] wait: bool,
    on_wait: EventHandler<bool>,
) -> Element {
    let Some(AiCtx(Some(env))) = try_use_context::<AiCtx>() else {
        return rsx! {};
    };
    let mut view = use_signal(PaneView::default);
    let mut input = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut explain = use_signal(|| false);
    let mut limits = use_signal(|| false);
    let session = use_hook(|| {
        let mut o = o.clone();
        o.code = code.clone();
        open(&env, &o)
    });
    let (hub, s) = match session {
        Ok(both) => both,
        Err(why) => {
            return rsx! {
                p { class: "break-words text-[var(--err)]", role: "alert", "data-role": "ai-note", {why} }
            };
        }
    };
    let refresh = {
        let (hub, s) = (hub.clone(), s.clone());
        move || {
            let (hub, s) = (hub.clone(), s.clone());
            async move {
                let looking = *limits.peek();
                let got = tokio::task::spawn_blocking(move || {
                    let view = hub.view(&s);
                    hub.ask_limits(view.running, looking);
                    view
                })
                .await;
                if let Ok(now) = got
                    && *view.peek() != now
                {
                    let waits = now.status == Status::ForYou;
                    view.set(now);
                    on_wait.call(waits);
                }
            }
        }
    };
    // While the window lives.
    let poll = refresh.clone();
    use_future(move || {
        let poll = poll.clone();
        async move {
            loop {
                poll().await;
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
        }
    });
    let on = move |act: PaneAct| {
        if let PaneAct::Input(text) = act {
            input.set(text);
            return;
        }
        if matches!(act, PaneAct::Explain) {
            let open = *explain.peek();
            explain.set(!open);
            return;
        }
        if matches!(act, PaneAct::Quota) {
            let open = *limits.peek();
            limits.set(!open);
            return;
        }
        // Two quick clicks must not run two actions.
        if *busy.peek() {
            return;
        }
        busy.set(true);
        let (hub, s, refresh) = (hub.clone(), s.clone(), refresh.clone());
        spawn(async move {
            let typed = matches!(act, PaneAct::Send(_));
            let done = tokio::task::spawn_blocking(move || hub.act(&s, act)).await;
            match done.map_err(|e| e.to_string()).and_then(|r| r) {
                Ok(()) => {
                    error.set(None);
                    if typed {
                        input.set(String::new());
                    }
                }
                // The text stays when nothing was taken.
                Err(e) => error.set(Some(e)),
            }
            refresh().await;
            busy.set(false);
        });
    };
    let mut shown = view();
    shown.heat_open = explain();
    shown.quota_open = limits();
    if let Some(e) = error() {
        shown.notice = Some(e);
    }
    rsx! {
        AiPane { view: shown, input: input(), wait, on }
    }
}
