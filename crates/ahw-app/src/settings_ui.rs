//! What every page of Settings is drawn with (G29): a part, a row, a switch, the bar that says
//! "Đã lưu" with its undo, and the search over the rows. Styles: `assets/cai_dat.css`.

use std::rc::Rc;
use std::time::Duration;

use ahw_core::plugin::PluginInfo;
use ahw_core::plugin_kho::loose;
use dioxus::prelude::*;

use crate::plugins_page::Rev;
use crate::settings::Page;
use crate::strings::t;

pub const FIELD: &str = "cd-o";
pub const BUTTON: &str = "cd-btn";
pub const MAIN: &str = "cd-btn cd-go";
pub const DANGER: &str = "cd-btn cd-bad";

/// Puts back what a change took away.
pub type Undo = Rc<dyn Fn() -> Result<(), String>>;

#[derive(Clone)]
pub struct Said {
    text: String,
    undo: Option<Undo>,
    /// Which message this is, so an old timer does not hide a new one.
    no: u64,
}

/// The bar at the foot of Settings. A page without the context (a test) says nothing.
#[derive(Clone, Copy)]
pub struct Saved(pub Signal<Option<Said>>);

const SHOWN_FOR: Duration = Duration::from_secs(6);

/// Says `text`, with the button that runs `undo` when there is one.
pub fn say(saved: Option<Saved>, text: impl Into<String>, undo: Option<Undo>) {
    if let Some(Saved(mut bar)) = saved {
        let no = bar.peek().as_ref().map_or(0, |s| s.no) + 1;
        let text = text.into();
        bar.set(Some(Said { text, undo, no }));
    }
}

#[component]
pub fn SavedBar() -> Element {
    let saved = try_use_context::<Saved>();
    let rev = try_use_context::<Rev>();
    use_effect(move || {
        let Some(Saved(mut bar)) = saved else { return };
        let Some(no) = bar.read().as_ref().map(|s| s.no) else {
            return;
        };
        spawn(async move {
            tokio::time::sleep(SHOWN_FOR).await;
            if bar.peek().as_ref().is_some_and(|s| s.no == no) {
                bar.set(None);
            }
        });
    });
    let said = saved.and_then(|s| (s.0)());
    rsx! {
        div { role: "status", "data-role": "settings-said",
            if let Some(said) = said {
                div { class: "cd-said",
                    span { {said.text.clone()} }
                    if let Some(undo) = said.undo.clone() {
                        button {
                            class: BUTTON,
                            r#type: "button",
                            "data-role": "settings-take-back",
                            onclick: move |_| {
                                let text = match undo() {
                                    Ok(()) => t("settings.undone").to_owned(),
                                    Err(e) => format!("{}: {e}", t("asp.error")),
                                };
                                say(saved, text, None);
                                // The pages read their files again.
                                if let Some(r) = rev {
                                    r.bump();
                                }
                            },
                            {t("settings.undo")}
                        }
                    }
                }
            }
        }
    }
}

/// One part of a page: its name, what it is for, a button beside the name, and its rows.
#[component]
pub fn Part(
    #[props(into, default)] title: String,
    #[props(into, default)] note: String,
    action: Option<Element>,
    /// Two rows beside each other.
    #[props(default)]
    pair: bool,
    #[props(default)] role: Option<&'static str>,
    children: Element,
) -> Element {
    rsx! {
        section { class: if pair { "cd-pair" }, "data-role": role,
            if !title.is_empty() || action.is_some() {
                div { class: "cd-top",
                    h2 { {title.as_str()} }
                    {action}
                }
            }
            if !note.is_empty() {
                p { class: "cd-note", {note.as_str()} }
            }
            {children}
        }
    }
}

/// The id of the name of row `id`, for `aria-labelledby` of its control.
pub fn named(id: &str) -> String {
    format!("cd-n-{id}")
}

/// One setting: its name and note on the left, its control on the right. The search finds it by
/// `id`.
#[component]
pub fn Line(
    #[props(into)] id: String,
    #[props(into)] name: String,
    #[props(into, default)] note: String,
    /// The control takes a line of its own.
    #[props(default)]
    wide: bool,
    /// The control goes under the name in a narrow window (boxes and lists do, switches do not).
    #[props(default)]
    stack: bool,
    #[props(default)] error: Option<String>,
    children: Element,
) -> Element {
    let class = match (wide, stack) {
        (true, _) => "cd-line cd-wide",
        (_, true) => "cd-line cd-stack",
        _ => "cd-line",
    };
    rsx! {
        div { class, id: "cd-r-{id}", "data-row": "{id}",
            div {
                div { id: named(&id), {name.as_str()} }
                if !note.is_empty() {
                    p { class: "cd-note", {note.as_str()} }
                }
            }
            div { class: "cd-end", {children} }
            if let Some(e) = error {
                p { class: "cd-err", role: "alert", "data-role": "{id}-error", {e} }
            }
        }
    }
}

/// An on/off control. Named by `label`, or by the row `row` it stands in.
#[component]
pub fn Switch(
    on: bool,
    #[props(into, default)] row: String,
    #[props(into, default)] label: String,
    role: &'static str,
    on_change: EventHandler<bool>,
) -> Element {
    rsx! {
        button {
            class: "cd-switch",
            r#type: "button",
            role: "switch",
            "aria-checked": if on { "true" } else { "false" },
            "aria-label": (!label.is_empty()).then(|| label.clone()),
            "aria-labelledby": label.is_empty().then(|| named(&row)),
            "data-role": role,
            onclick: move |_| on_change.call(!on),
        }
    }
}

/// A whole number from `min` to `max`; what is not one is refused with a word on it.
#[component]
pub fn NumberLine(
    id: &'static str,
    #[props(into)] name: String,
    #[props(into, default)] note: String,
    value: u32,
    min: u32,
    max: Option<u32>,
    role: &'static str,
    on_change: EventHandler<u32>,
) -> Element {
    let mut bad = use_signal(|| false);
    let error = bad().then(|| match max {
        Some(max) => t("settings.between")
            .replace("{min}", &min.to_string())
            .replace("{max}", &max.to_string()),
        None => t("settings.at_least").replace("{min}", &min.to_string()),
    });
    rsx! {
        Line { id, name, note, error,
            input {
                class: FIELD,
                r#type: "number",
                min: "{min}",
                max: max.map(|m| m.to_string()),
                value: "{value}",
                "aria-labelledby": named(id),
                "aria-invalid": if bad() { "true" } else { "false" },
                "data-role": role,
                onchange: move |e| {
                    let n = number(&e.value(), min, max);
                    bad.set(n.is_none());
                    if let Some(n) = n {
                        on_change.call(n);
                    }
                },
            }
        }
    }
}

pub fn number(text: &str, min: u32, max: Option<u32>) -> Option<u32> {
    let n = text.trim().parse::<u32>().ok()?;
    (n >= min && max.is_none_or(|m| n <= m)).then_some(n)
}

/// `>` at the end of a row that opens.
pub fn chevron() -> Element {
    rsx! {
        svg {
            class: "cd-chev",
            width: "16",
            height: "16",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            path { d: "m9 18 6-6-6-6" }
        }
    }
}

// ---- The search ----------------------------------------------------------------------------

/// Where a found row is.
#[derive(Clone, PartialEq, Debug)]
pub enum Place {
    Page(Page),
    Plugin(String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Hit {
    pub place: Place,
    /// The row to show, by the id its [`Line`] has; empty for the page itself.
    pub row: String,
    pub name: String,
    pub note: String,
    /// The name of the page.
    pub on: String,
}

/// The rows of the pages of the app: (page, row, name, note), the last two as keys of `strings.rs`.
pub const ROWS: &[(Page, &str, &str, &str)] = &[
    (Page::General, "theme", "settings.theme", ""),
    (Page::General, "accent", "settings.accent", ""),
    (Page::General, "zone", "lang.zone", ""),
    (Page::General, "date", "lang.date", ""),
    (Page::General, "version", "update.version", ""),
    (
        Page::General,
        "auto-update",
        "update.auto",
        "update.auto_note",
    ),
    (Page::Storage, "data-dir", "storage.data_dir", ""),
    (
        Page::Storage,
        "retention",
        "storage.keep",
        "storage.keep_all",
    ),
    (
        Page::Storage,
        "rules",
        "files.rules_title",
        "files.rules_note",
    ),
    (Page::Actions, "actions", "settings.actions", "actions.note"),
    (Page::Phone, "phone-on", "phone.switch", "phone.switch_note"),
    (Page::Assistant, "language", "asp.language", ""),
    (Page::Assistant, "steps", "asp.steps", "asp.steps_note"),
    (
        Page::Assistant,
        "goal-turns",
        "asp.goal_turns",
        "asp.goal_turns_hint",
    ),
    (Page::Assistant, "learn", "asp.learn_on", "asp.learn_about"),
    (
        Page::Assistant,
        "learn-max",
        "asp.learn_max",
        "asp.learn_max_hint",
    ),
    (Page::Assistant, "lessons", "asp.learn_waiting", ""),
    (Page::Assistant, "claude", "asp.cc_here", "asp.cc_here_hint"),
    (
        Page::Assistant,
        "warm-max",
        "asp.warm_max",
        "asp.warm_about",
    ),
    (
        Page::Assistant,
        "warm-hours",
        "asp.warm_hours",
        "asp.warm_about",
    ),
    (
        Page::Assistant,
        "keepwarm",
        "settings.keepwarm_max",
        "settings.keepwarm_note",
    ),
    (
        Page::Models,
        "models",
        "models.list_heading",
        "models.key_words",
    ),
    (
        Page::Models,
        "clis",
        "models.cli_scan_title",
        "models.cli_note",
    ),
    (Page::Skills, "skills", "asp.skills", "asp.skills_hint"),
    (Page::Skills, "tools", "asp.tools", "asp.tools_note"),
    (
        Page::Companies,
        "companies",
        "companies.title",
        "companies.about",
    ),
    (Page::Orders, "auto", "donai.switch", "donai.title_about"),
    (
        Page::Orders,
        "keep-warm",
        "donai.keep_warm",
        "donai.keep_warm_note",
    ),
    (Page::Orders, "watch", "donai.watch", "donai.watch_about"),
    (Page::Orders, "watch-min", "donai.watch_min", ""),
    (Page::Orders, "rules", "donai.rules", "donai.rules_about"),
    (Page::Orders, "people", "donai.people", "donai.people_about"),
    (Page::Orders, "check-status", "donai.check_status", ""),
    (Page::Orders, "done-status", "donai.done_status", ""),
    (Page::Orders, "owner", "donai.owner", "donai.owner_note"),
    (
        Page::Orders,
        "owner-names",
        "donai.owner_names",
        "donai.owner_names_note",
    ),
    (
        Page::Orders,
        "folders",
        "donai.folders",
        "donai.folders_about",
    ),
    (
        Page::Orders,
        "commands",
        "donai.commands",
        "donai.commands_about",
    ),
    (
        Page::Plugins,
        "plugins",
        "plugins.installed_list",
        "plugins.trust",
    ),
];

/// The rows that `text` names, without regard to case and marks. `plugins` are those with a page.
pub fn find(text: &str, plugins: &[PluginInfo]) -> Vec<Hit> {
    let want = loose(text);
    if want.is_empty() {
        return Vec::new();
    }
    let word = |key: &&'static str| if key.is_empty() { "" } else { t(key) }.to_owned();
    let app = ROWS.iter().map(|(page, row, name, note)| Hit {
        place: Place::Page(*page),
        row: (*row).to_owned(),
        name: word(name),
        note: word(note),
        on: page.label().to_owned(),
    });
    let of_plugins = plugins.iter().flat_map(|p| {
        p.settings.iter().map(|d| Hit {
            place: Place::Plugin(p.id.clone()),
            row: d.key.clone(),
            name: d.label.clone(),
            note: d.description.clone(),
            on: p.title.clone(),
        })
    });
    app.chain(of_plugins)
        .filter(|h| loose(&format!("{} {} {}", h.name, h.note, h.on)).contains(&want))
        .collect()
}

/// Shows row `row` of the page just opened: opens the parts it is folded in, brings it to the
/// middle and lights it up for a moment. The page may take a few frames to draw.
pub fn show_row(row: &str) {
    let id = serde_json::Value::from(format!("cd-r-{row}"));
    document::eval(&format!(
        r#"for (let i = 0; i < 40; i++) {{
  const e = document.getElementById({id});
  if (e) {{
    for (let d = e.closest('details'); d; d = d.parentElement.closest('details')) d.open = true;
    e.scrollIntoView({{ block: 'center' }});
    e.classList.add('cd-lit');
    setTimeout(() => e.classList.remove('cd-lit'), 1800);
    return;
  }}
  await new Promise(r => setTimeout(r, 25));
}}"#
    ));
}
