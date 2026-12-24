//! The model picker of the composer (G19 items 66 to 69): the tabs Claude Code, Antigravity and
//! API, the effort with Ultracode, and the ring with the usage limits. No disk or process here.

use ahw_core::ai::models::{ModelDef, ModelKind};
use ahw_core::assistant::engines::{AGY, Info, LEVELS, Limit, Model};
use ahw_core::claude::ULTRA;
use chrono::{DateTime, Local};
use dioxus::prelude::*;

use super::claude::{self, MODELS, PREFIX};
use super::claude_ui::{Act, Extra};
use super::stars;
use crate::models_page::{preset, provider_of};
use crate::strings::t;

/// The engine a tab of the picker is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Claude,
    Agy,
    Api,
}

const TABS: [(Tab, &str); 3] = [
    (Tab::Claude, "assistant.group_claude"),
    (Tab::Agy, "assistant.tab_agy"),
    (Tab::Api, "assistant.tab_api"),
];
/// The level of an Antigravity model chosen from another without levels.
const LEVEL_FIRST: &str = "medium";
/// Percent used from which the ring is yellow, then red.
const WARN: u8 = 75;
const CRITICAL: u8 = 90;
/// Limits older than this say of when they are.
const OLD_MS: u64 = 30 * 60_000;

const POPUP: &str = "absolute bottom-full left-2.5 right-2.5 z-20 mb-1.5 rounded-[10px] border border-[var(--border-c)] bg-[var(--surface)] shadow-xl";

/// The tab of a picker value; Claude Code while nothing is chosen.
pub fn tab_of(model: Option<&str>) -> Tab {
    match model {
        None | Some("") => Tab::Claude,
        Some(m) if m.starts_with(PREFIX) => Tab::Claude,
        Some(m) if m.starts_with(AGY) => Tab::Agy,
        Some(_) => Tab::Api,
    }
}

/// The API models of the Model page: (id, name, whose it is).
pub fn api_rows(models: &[ModelDef]) -> Vec<(String, String, String)> {
    (models.iter())
        .filter(|m| m.kind != ModelKind::Cli)
        .map(|m| {
            let provider = provider_of(m);
            let about = if provider == "ollama" {
                t("assistant.api_local").to_owned()
            } else {
                let name = preset(provider).label;
                t("assistant.api_paid").replace("{name}", name)
            };
            (m.id.clone(), m.name.clone(), about)
        })
        .collect()
}

/// The Claude Code model behind alias `alias`; its own default is empty.
fn claude_model<'a>(models: &'a [Model], alias: &str) -> Option<&'a Model> {
    if !alias.is_empty() {
        return models.iter().find(|m| m.id == alias);
    }
    let default = models.iter().find(|m| m.id == "default")?;
    (models.iter()).find(|m| m.id != default.id && m.resolved == default.resolved)
}

/// The name of a Claude Code model, with its version once Claude Code told it.
pub fn claude_name(models: &[Model], alias: &str) -> String {
    match claude_model(models, alias) {
        Some(m) => m.name.clone(),
        None if alias.is_empty() => t("assistant.cc_opus").to_owned(),
        None => claude::alias_name(alias),
    }
}

/// The Antigravity model of a picker value and its level, empty when it has none.
fn agy_model(models: &[Model], value: &str) -> Option<(Model, String)> {
    let id = value.strip_prefix(AGY)?;
    let found = models.iter().find_map(|m| {
        if m.id == id {
            return Some((m.clone(), String::new()));
        }
        let level = id.strip_prefix(&m.id)?.strip_prefix('-')?;
        (m.levels.iter().any(|l| l == level)).then(|| (m.clone(), level.to_owned()))
    });
    // Gone from the list, or the list is not known yet.
    Some(found.unwrap_or_else(|| {
        let m = Model {
            id: id.to_owned(),
            name: id.to_owned(),
            ..Model::default()
        };
        (m, String::new())
    }))
}

/// The highest of `levels` that is not above `want`, else the lowest.
fn clamp(levels: &[String], want: &str) -> String {
    let rank = |l: &str| LEVELS.iter().position(|x| *x == l).unwrap_or(0);
    (levels.iter().rev())
        .find(|l| rank(l) <= rank(want))
        .or(levels.first())
        .cloned()
        .unwrap_or_default()
}

fn level_name(level: &str) -> &'static str {
    match level {
        "low" => t("assistant.effort_low"),
        "medium" => t("assistant.effort_medium"),
        "high" => t("assistant.effort_high"),
        "xhigh" => t("assistant.effort_xhigh"),
        _ => t("assistant.effort_max"),
    }
}

/// The model in use: its name, its levels and the level it runs with.
#[derive(Debug, Clone, PartialEq)]
pub struct Now {
    pub tab: Tab,
    pub id: String,
    pub name: String,
    pub levels: Vec<String>,
    pub level: String,
}

pub fn now_of(x: &Extra, models: &[(String, String)], model: Option<&str>) -> Option<Now> {
    let model = model.filter(|m| !m.is_empty())?;
    let tab = tab_of(Some(model));
    Some(match tab {
        Tab::Claude => {
            let alias = claude::alias_of(model).unwrap_or_default();
            let known = &x.engines.claude.models;
            let levels = claude_model(known, alias)
                .map_or_else(|| LEVELS.map(str::to_owned).to_vec(), |m| m.levels.clone());
            let want = x.effort.strip_suffix(ULTRA).unwrap_or(&x.effort);
            let want = if want.is_empty() { LEVEL_FIRST } else { want };
            Now {
                tab,
                id: alias.to_owned(),
                name: claude_name(known, alias),
                level: clamp(&levels, want),
                levels,
            }
        }
        Tab::Agy => {
            let (m, level) = agy_model(&x.engines.agy.models, model)?;
            Now {
                tab,
                levels: if level.is_empty() {
                    Vec::new()
                } else {
                    m.levels
                },
                id: m.id,
                name: m.name,
                level,
            }
        }
        Tab::Api => Now {
            tab,
            id: model.to_owned(),
            name: (models.iter())
                .find(|(id, _)| id == model)
                .map(|(_, n)| n.clone())?,
            levels: Vec::new(),
            level: String::new(),
        },
    })
}

/// "Opus 5.6 · Tối đa".
pub fn label(now: Option<&Now>) -> String {
    match now {
        None => t("assistant.model_pick").to_owned(),
        Some(n) if n.level.is_empty() => n.name.clone(),
        Some(n) => format!("{} · {}", n.name, level_name(&n.level)),
    }
}

/// One line of a tab.
struct Row {
    value: String,
    name: String,
    about: String,
    on: bool,
    /// Behind "Model khác".
    other: bool,
}

/// The newest of each family goes by its alias, the ones before it by their full id.
fn older(m: &Model) -> bool {
    m.id.starts_with("claude-")
}

fn claude_about(m: &Model) -> String {
    let of = |family: &str| m.id.contains(family);
    let key = if of("opus") {
        "assistant.cc_opus_about"
    } else if of("fable") {
        "assistant.cc_fable_about"
    } else if of("sonnet") {
        "assistant.cc_sonnet_about"
    } else if of("haiku") {
        "assistant.cc_haiku_about"
    } else {
        return m.about.clone();
    };
    t(key).to_owned()
}

fn rows(x: &Extra, tab: Tab, now: Option<&Now>) -> Vec<Row> {
    let used = now.filter(|n| n.tab == tab);
    match tab {
        Tab::Claude => {
            let mut known: Vec<Model> = (x.engines.claude.models.iter())
                .filter(|m| m.id != "default")
                .cloned()
                .collect();
            if known.is_empty() {
                known = (MODELS.iter())
                    .map(|(alias, name)| Model {
                        id: (*alias).to_owned(),
                        name: t(name).to_owned(),
                        ..Model::default()
                    })
                    .collect();
            }
            let on = used.map(|n| match n.id.as_str() {
                "" => claude_model(&x.engines.claude.models, "")
                    .map_or_else(|| "opus".to_owned(), |m| m.id.clone()),
                id => id.to_owned(),
            });
            (known.iter())
                .map(|m| Row {
                    value: format!("{PREFIX}{}", m.id),
                    name: m.name.clone(),
                    about: if older(m) {
                        String::new()
                    } else {
                        claude_about(m)
                    },
                    on: on.as_ref() == Some(&m.id),
                    other: older(m),
                })
                .collect()
        }
        Tab::Agy => {
            // Another model keeps the level, as far as it has it.
            let want = match now {
                Some(n) if !n.level.is_empty() => n.level.as_str(),
                _ => LEVEL_FIRST,
            };
            (x.engines.agy.models.iter())
                .map(|m| {
                    let level = clamp(&m.levels, want);
                    let dash = if level.is_empty() { "" } else { "-" };
                    Row {
                        value: format!("{AGY}{}{dash}{level}", m.id),
                        name: m.name.clone(),
                        about: String::new(),
                        on: used.is_some_and(|n| n.id == m.id),
                        other: !m.name.starts_with("Gemini"),
                    }
                })
                .collect()
        }
        Tab::Api => (x.api.iter())
            .map(|(id, name, about)| Row {
                value: id.clone(),
                name: name.clone(),
                about: about.clone(),
                on: used.is_some_and(|n| n.id == *id),
                other: false,
            })
            .collect(),
    }
}

fn row(r: Row, tab: Tab, on_model: EventHandler<String>) -> Element {
    let Row {
        value,
        name,
        about,
        on,
        ..
    } = r;
    rsx! {
        button {
            key: "{value}",
            class: if on { "flex w-full items-center gap-2 break-words rounded-md border border-[var(--accent-c)] bg-[var(--hover-bg)] px-2.5 py-1 text-left" } else { "flex w-full items-center gap-2 break-words rounded-md border border-transparent px-2.5 py-1 text-left hover:bg-[var(--hover-bg)]" },
            r#type: "button",
            "data-role": match tab { Tab::Claude => "claude-model", Tab::Agy => "agy-model", Tab::Api => "model-item" },
            "aria-current": if on { "true" } else { "false" },
            onclick: move |_| on_model.call(value.clone()),
            span { class: "min-w-0 flex-1 leading-snug",
                {name}
                if !about.is_empty() {
                    br {}
                    span { class: "text-xs text-[var(--text-muted)]", {about} }
                }
            }
            if on {
                svg { class: "shrink-0", width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2.2", stroke_linecap: "round", stroke_linejoin: "round", "aria-hidden": "true",
                    path { d: "M5 12.5l4.5 4.5L19 7" }
                }
            }
        }
    }
}

/// The list the model button opens.
pub fn popup(
    x: &Extra,
    now: Option<&Now>,
    on: EventHandler<Act>,
    on_model: EventHandler<String>,
) -> Element {
    let tab = x.tab.unwrap_or(now.map_or(Tab::Claude, |n| n.tab));
    let (others, main): (Vec<Row>, Vec<Row>) = rows(x, tab, now).into_iter().partition(|r| r.other);
    let empty = main.is_empty() && others.is_empty();
    let effort = now
        .filter(|n| n.tab == tab && !n.levels.is_empty())
        .cloned();
    let failed = (x.engines.update_error.clone()).filter(|_| tab == Tab::Claude);
    let ultra = x.effort.ends_with(ULTRA);
    let more = x.more;
    rsx! {
        div { class: POPUP, role: "group", "aria-label": t("assistant.model_list"), "data-role": "model-list",
            div { class: "flex gap-4 border-b border-[var(--border-c)] px-4 pt-1.5", role: "group", "aria-label": t("assistant.tabs"),
                for (one, name) in TABS {
                    button {
                        key: "{name}",
                        class: if one == tab { "border-b-2 border-[var(--accent-c)] pb-1.5 pt-1 font-semibold" } else { "border-b-2 border-transparent pb-1.5 pt-1 text-[var(--text-muted)] hover:text-[var(--text)]" },
                        r#type: "button",
                        "data-role": "model-tab",
                        "aria-pressed": if one == tab { "true" } else { "false" },
                        onclick: move |_| on.call(Act::Tab(one)),
                        {t(name)}
                    }
                }
            }
            div { class: "max-h-[292px] overflow-y-auto p-1.5",
                for r in main {
                    {row(r, tab, on_model)}
                }
                if empty {
                    p { class: "mx-2.5 my-2 text-[var(--text-muted)]", "data-role": "model-none",
                        if tab == Tab::Api { {t("assistant.api_none")} } else { {t("assistant.agy_none")} }
                    }
                }
                if tab == Tab::Api {
                    button {
                        class: "block w-full rounded-md px-2.5 py-1 text-left text-[var(--accent-c)] hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "model-add",
                        onclick: move |_| on.call(Act::AddModel),
                        {t("assistant.api_add")}
                    }
                }
                if !others.is_empty() {
                    button {
                        class: "flex w-full items-center gap-1.5 rounded-md px-2.5 py-1 text-left text-[var(--text-muted)] hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "model-more",
                        "aria-expanded": if more { "true" } else { "false" },
                        onclick: move |_| on.call(Act::More),
                        {t("assistant.model_more")}
                        svg { width: "13", height: "13", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", stroke_linejoin: "round", "aria-hidden": "true",
                            path { d: if more { "M6 15l6-6 6 6" } else { "M6 9l6 6 6-6" } }
                        }
                    }
                }
                if more {
                    for r in others {
                        {row(r, tab, on_model)}
                    }
                }
                if let Some(why) = failed {
                    p { class: "mx-2.5 my-1 break-words text-xs text-[var(--text-muted)]", "data-role": "update-failed",
                        {t("assistant.update_failed").replace("{why}", &why)}
                    }
                }
            }
            if let Some(n) = effort {
                Effort {
                    // Another model starts without an old burst.
                    key: "{n.id}",
                    levels: n.levels.clone(),
                    level: n.level.clone(),
                    ultra: (n.tab == Tab::Claude).then_some(ultra),
                    on_level: move |level: String| match n.tab {
                        Tab::Claude => on.call(Act::Effort(if ultra { level + ULTRA } else { level })),
                        _ => on_model.call(format!("{AGY}{}-{level}", n.id)),
                    },
                    on_ultra: {
                        let level = n.level.clone();
                        move |yes: bool| on.call(Act::Effort(if yes { format!("{level}{ULTRA}") } else { level.clone() }))
                    },
                }
            }
        }
    }
}

/// The effort slider and the Ultracode switch.
#[component]
fn Effort(
    levels: Vec<String>,
    level: String,
    ultra: Option<bool>,
    on_level: EventHandler<String>,
    on_ultra: EventHandler<bool>,
) -> Element {
    let mut bursts = use_signal(|| 0u32);
    let top = levels.len();
    let at = levels.iter().position(|l| *l == level).unwrap_or(0) + 1;
    let place = |k: usize| 10.0 + 64.0 / (top.max(2) - 1) as f64 * (k - 1) as f64;
    let full = at == top;
    let name = level_name(&level);
    let fill = if full {
        "width:100%".to_owned()
    } else {
        format!("width:{:.1}px", place(at))
    };
    rsx! {
        div { class: "grid gap-2 border-t border-[var(--border-c)] px-3.5 pb-2.5 pt-2", "data-role": "effort",
            div { class: "flex items-center gap-2.5",
                span { class: "min-w-0 flex-1",
                    {t("assistant.effort")}
                    " "
                    span { class: "text-[var(--text-muted)]", "aria-live": "polite", "({name})" }
                }
                div { class: if full { "ahw-level is-full" } else { "ahw-level" },
                    div { class: "ahw-level-track",
                        div { class: "ahw-level-fill", style: fill }
                        if full {
                            {stars::twinkles()}
                        }
                    }
                    for k in 1..=top {
                        i { key: "{k}", class: if k < at { "ahw-level-stop is-past" } else { "ahw-level-stop" }, style: format!("left:{:.1}px", place(k)) }
                    }
                    span { class: "ahw-level-knob", style: format!("left:{:.1}px", place(at)),
                        if full {
                            {stars::burst(bursts(), "")}
                        }
                    }
                    input {
                        r#type: "range",
                        min: "1",
                        max: "{top}",
                        step: "1",
                        value: "{at}",
                        "data-role": "effort-level",
                        "aria-label": t("assistant.effort"),
                        "aria-valuetext": name,
                        oninput: move |e| {
                            let k = e.value().parse::<usize>().unwrap_or(at);
                            if k != at && let Some(l) = levels.get(k.wrapping_sub(1)) {
                                if k == top {
                                    bursts += 1;
                                }
                                on_level.call(l.clone());
                            }
                        },
                    }
                }
            }
            if let Some(ultra) = ultra {
                div { class: "flex items-center gap-2.5",
                    span { class: "min-w-0 flex-1", title: t("assistant.ultra_about"), {t("assistant.ultra")} }
                    button {
                        class: if ultra { "ahw-switch is-on" } else { "ahw-switch" },
                        r#type: "button",
                        role: "switch",
                        "data-role": "ultracode",
                        "aria-checked": if ultra { "true" } else { "false" },
                        "aria-label": t("assistant.ultra"),
                        title: t("assistant.ultra_about"),
                        onclick: move |_| on_ultra.call(!ultra),
                        i {}
                    }
                }
            }
        }
    }
}

// ---- the usage limits -----------------------------------------------------------------------

/// What the ring and its popup show for one engine.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Quota {
    pub title: &'static str,
    /// Percent used of the tightest limit that binds the model in use.
    pub used: u8,
    /// (name, percent used, when it starts over)
    pub rows: Vec<(String, u8, String)>,
    /// "Số liệu lúc …" for figures that are not fresh.
    pub old: Option<String>,
}

/// "Đặt lại lúc 21:40", with the day when it is not today.
fn reset_words(l: &Limit) -> String {
    let at = DateTime::parse_from_rfc3339(&l.resets).ok();
    let Some(at) = at.filter(|_| l.used > 0) else {
        return t("assistant.limit_unused").to_owned();
    };
    let at = at.with_timezone(&Local);
    if at.date_naive() == Local::now().date_naive() {
        t("assistant.limit_today").replace("{at}", &at.format("%H:%M").to_string())
    } else {
        t("assistant.limit_later")
            .replace("{at}", &at.format("%H:%M").to_string())
            .replace("{day}", &at.format("%d/%m").to_string())
    }
}

fn aged(info: &Info, now_ms: u64) -> Option<String> {
    (now_ms.saturating_sub(info.at_ms) > OLD_MS)
        .then(|| t("assistant.limit_old").replace("{at}", &crate::order_beat::clock(info.at_ms)))
}

/// The limits of Claude Code; `name` is the model in use.
pub fn claude_quota(info: &Info, name: &str, now_ms: u64) -> Option<Quota> {
    let binds = |l: &&Limit| l.of.is_empty() || name.starts_with(&l.of);
    let used = info.limits.iter().filter(binds).map(|l| l.used).max()?;
    let rows = (info.limits.iter())
        .map(|l| {
            let name = match (l.session, l.of.as_str()) {
                (true, _) => t("assistant.limit_session").to_owned(),
                (false, "") => t("assistant.limit_week").to_owned(),
                (false, of) => t("assistant.limit_week_of").replace("{of}", of),
            };
            (name, l.used, reset_words(l))
        })
        .collect();
    Some(Quota {
        title: t("assistant.limits_claude"),
        used,
        rows,
        old: aged(info, now_ms),
    })
}

fn agy_quota(info: &Info, id: &str, now_ms: u64) -> Option<Quota> {
    let (gemini, others): (Vec<&Limit>, Vec<&Limit>) =
        info.limits.iter().partition(|l| l.of == "Gemini");
    let mine = if id.starts_with("gemini") {
        &gemini
    } else {
        &others
    };
    let used = mine.iter().map(|l| l.used).max()?;
    let mut rows = Vec::new();
    for (session, name) in [(true, "assistant.limit_g5"), (false, "assistant.limit_gw")] {
        if let Some(l) = gemini.iter().find(|l| l.session == session) {
            rows.push((t(name).to_owned(), l.used, reset_words(l)));
        }
    }
    if let Some(l) = others.iter().max_by_key(|l| l.used) {
        rows.push((
            t("assistant.limit_other").to_owned(),
            l.used,
            reset_words(l),
        ));
    }
    Some(Quota {
        title: t("assistant.limits_agy"),
        used,
        rows,
        old: aged(info, now_ms),
    })
}

/// The limits of the model in use; an API model has none.
pub fn quota(x: &Extra, now: Option<&Now>) -> Option<Quota> {
    let now = now?;
    let at = claude::now_ms();
    match now.tab {
        Tab::Claude => claude_quota(&x.engines.claude, &now.name, at),
        Tab::Agy => agy_quota(&x.engines.agy, &now.id, at),
        Tab::Api => None,
    }
}

fn tone(used: u8) -> &'static str {
    match used {
        CRITICAL.. => "var(--err)",
        WARN.. => "var(--warn)",
        _ => "var(--accent-c)",
    }
}

/// The small ring with the percent used; a click opens [`quota_popup`].
pub fn quota_ring(q: &Quota, open: bool, on: EventHandler<()>) -> Element {
    let used = q.used;
    let words = t("assistant.limit_label")
        .replace("{name}", q.title)
        .replace("{n}", &used.to_string());
    rsx! {
        button {
            class: "inline-flex shrink-0 items-center gap-1.5 rounded-md px-1.5 py-1 text-xs text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]",
            r#type: "button",
            "data-role": "quota",
            "aria-label": words,
            title: q.title,
            "aria-expanded": if open { "true" } else { "false" },
            onclick: move |_| on.call(()),
            svg { class: "-rotate-90", width: "18", height: "18", view_box: "0 0 24 24", fill: "none", stroke_width: "3", "aria-hidden": "true",
                circle { cx: "12", cy: "12", r: "9", stroke: "var(--ahw-trk)" }
                circle { cx: "12", cy: "12", r: "9", "pathLength": "100", stroke: tone(used), stroke_linecap: "round", stroke_dasharray: "{used} 100" }
            }
            "{used}%"
        }
    }
}

/// The limits one by one, above the box.
pub fn quota_popup(q: &Quota) -> Element {
    rsx! {
        div { class: "absolute bottom-full left-2.5 right-2.5 z-20 mb-1.5 grid gap-3 rounded-[10px] border border-[var(--border-c)] bg-[var(--surface)] px-3.5 py-3 shadow-xl", role: "group", "aria-label": q.title, "data-role": "quota-popup",
            strong { {q.title} }
            for (name, used, reset) in q.rows.clone() {
                div { key: "{name}",
                    div { class: "flex gap-2",
                        span { class: "min-w-0 flex-1", {name} }
                        span { "{used}%" }
                    }
                    div { class: "mt-1 h-[5px] overflow-hidden rounded-[3px] bg-[var(--ahw-trk)]",
                        div { class: "h-full rounded-[3px]", style: format!("width:{used}%;background:{}", tone(used)) }
                    }
                    p { class: "mt-0.5 text-xs text-[var(--text-muted)]", {reset} }
                }
            }
            if let Some(old) = q.old.clone() {
                p { class: "text-xs text-[var(--text-muted)]", {old} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit(session: bool, of: &str, used: u8) -> Limit {
        Limit {
            session,
            of: of.into(),
            used,
            resets: "2020-01-02T03:04:05Z".into(),
        }
    }

    #[test]
    fn the_ring_shows_the_tightest_limit_that_binds_the_model_in_use() {
        let info = Info {
            limits: vec![
                limit(true, "", 20),
                limit(false, "", 39),
                limit(false, "Fable", 95),
            ],
            ..Info::default()
        };
        assert_eq!(claude_quota(&info, "Opus 5.6", 0).unwrap().used, 39);
        let q = claude_quota(&info, "Fable 5.2", 0).unwrap();
        assert_eq!((q.used, q.rows.len(), q.old), (95, 3, None));
        assert!(
            claude_quota(&info, "Opus", OLD_MS + 1)
                .unwrap()
                .old
                .is_some()
        );
        assert!(claude_quota(&Info::default(), "Opus", 0).is_none());
        let agy = Info {
            limits: vec![
                limit(false, "Gemini", 78),
                limit(true, "Gemini", 0),
                limit(false, "Claude and GPT", 3),
                limit(true, "Claude and GPT", 0),
            ],
            ..Info::default()
        };
        let q = agy_quota(&agy, "gemini-4-neon", 0).unwrap();
        assert_eq!(q.used, 78);
        assert_eq!(q.rows.iter().map(|r| r.1).collect::<Vec<_>>(), [0, 78, 3]);
        assert_eq!(agy_quota(&agy, "claude-opus-5-5", 0).unwrap().used, 3);
        assert_eq!(
            [tone(74), tone(75), tone(90)],
            ["var(--accent-c)", "var(--warn)", "var(--err)"]
        );
    }

    #[test]
    fn a_level_a_model_does_not_have_goes_to_the_next_lower_one() {
        let of = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(clamp(&of(&["low", "medium", "high"]), "max"), "high");
        assert_eq!(
            clamp(&of(&["low", "medium", "high", "max"]), "xhigh"),
            "high"
        );
        assert_eq!(clamp(&of(&["high"]), "low"), "high");
        assert_eq!(clamp(&[], "low"), "");
    }

    #[test]
    fn an_antigravity_value_is_its_model_and_its_level() {
        let neon = Model {
            id: "gemini-4-neon".into(),
            name: "Gemini Neon".into(),
            levels: vec!["low".into(), "xhigh".into()],
            ..Model::default()
        };
        let mut x = Extra::default();
        x.engines.agy.models = vec![neon];
        let now = now_of(&x, &[], Some("agy:gemini-4-neon-xhigh")).unwrap();
        assert_eq!(label(Some(&now)), "Gemini Neon · Rất cao");
        // Not in the list any more: its id, and no levels to choose.
        let gone = now_of(&x, &[], Some("agy:gemini-3-pro-high")).unwrap();
        assert_eq!(
            (label(Some(&gone)).as_str(), gone.levels.len()),
            ("gemini-3-pro-high", 0)
        );
    }
}
