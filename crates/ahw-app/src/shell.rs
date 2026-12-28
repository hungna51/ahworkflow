//! The main window frame: title bar, left bar, workspace. Fills the window height.

use ahw_core::assistant::PANEL_MIN_WIDTH;
use ahw_core::settings::{Settings, Theme};
use dioxus::prelude::*;
use tokio::sync::watch;

use crate::bell::{AssistantWaiting, Bell, BellMenu};
use crate::settings::accent_style;
use crate::state::View;
use crate::strings::t;

pub fn theme_name(theme: Theme) -> &'static str {
    match theme {
        Theme::Dark => "dark",
        Theme::Light => "light",
    }
}

pub fn theme_class(theme: Theme) -> &'static str {
    match theme {
        Theme::Dark => "theme-dark",
        Theme::Light => "theme-light",
    }
}

/// Calls `on` with the current settings, then again on every change,
/// until the settings store is gone.
pub async fn follow_settings(mut rx: watch::Receiver<Settings>, mut on: impl FnMut(&Settings)) {
    loop {
        // Cloned so `on` never runs while the channel is locked.
        let current = rx.borrow_and_update().clone();
        on(&current);
        if rx.changed().await.is_err() {
            return;
        }
    }
}

/// Keeps an icon from shrinking inside a button.
const ICON: &str = "shrink-0";

/// A thin line icon from 24 x 24 paths; `currentColor` so it follows the theme.
fn icon(paths: Element) -> Element {
    rsx! {
        svg {
            class: ICON,
            width: "16",
            height: "16",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            {paths}
        }
    }
}

/// One entry of the left bar. Folded, only the icon shows, and the name moves to
/// `aria-label` and `title`.
#[component]
fn NavButton(
    role: &'static str,
    #[props(into)] label: String,
    #[props(default)] current: bool,
    #[props(default)] collapsed: bool,
    expanded: Option<bool>,
    onclick: EventHandler<()>,
    children: Element,
) -> Element {
    let class = format!(
        "relative flex w-full items-center rounded-md border px-2.5 py-2 text-sm font-medium {} {}",
        if current {
            "border-[var(--border-c)] bg-[var(--surface)] text-[var(--text)]"
        } else {
            "border-transparent text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]"
        },
        if collapsed {
            "justify-center"
        } else {
            "gap-2.5 max-sm:justify-center max-sm:gap-0 max-sm:text-[0px]"
        },
    );
    rsx! {
        button {
            class,
            r#type: "button",
            "aria-label": label.clone(),
            title: collapsed.then(|| label.clone()),
            "aria-current": current.then_some("page"),
            "aria-expanded": expanded.map(|e| e.to_string()),
            "data-role": role,
            onclick: move |_| onclick.call(()),
            if current {
                span {
                    class: if collapsed {
                        "absolute left-1 top-1/2 h-4 w-1 -translate-y-1/2 rounded-full bg-[var(--accent-c)]"
                    } else {
                        "h-4 w-1 shrink-0 rounded-full bg-[var(--accent-c)]"
                    },
                    "data-role": "nav-mark",
                    "aria-hidden": "true",
                }
            }
            {children}
            if !collapsed {
                span { class: "truncate", {label.as_str()} }
            }
        }
    }
}

/// One left-bar item for a plugin's `[[tab]]` (G5b P7).
#[derive(Debug, Clone, PartialEq)]
pub struct PluginNav {
    pub plugin: String,
    pub tab: String,
    pub title: String,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TabIcon {
    Book,
    List,
    FolderCheck,
    Plugin,
}

impl TabIcon {
    fn resolve(declared: Option<&str>, tab: &str) -> Self {
        match declared.map(str::trim).filter(|s| !s.is_empty()) {
            Some("book" | "knowledge") => Self::Book,
            Some("list" | "orders") => Self::List,
            Some("folder-check" | "folder_check" | "archive") => Self::FolderCheck,
            Some(_) => Self::Plugin,
            None => match tab {
                "kho-tri-thuc" => Self::Book,
                "don" => Self::List,
                "kho-du-lieu" => Self::FolderCheck,
                _ => Self::Plugin,
            },
        }
    }
}

fn plugin_tab_icon(declared: Option<&str>, tab: &str) -> Element {
    match TabIcon::resolve(declared, tab) {
        TabIcon::Book => icon(rsx! {
            path { d: "M2 4h6a4 4 0 0 1 4 4v12a3 3 0 0 0-3-3H2z" }
            path { d: "M22 4h-6a4 4 0 0 0-4 4v12a3 3 0 0 1 3-3h7z" }
        }),
        TabIcon::List => icon(rsx! {
            rect { x: "3", y: "4", width: "4", height: "4", rx: "1" }
            path { d: "M11 6h10" }
            rect { x: "3", y: "10", width: "4", height: "4", rx: "1" }
            path { d: "M11 12h10" }
            rect { x: "3", y: "16", width: "4", height: "4", rx: "1" }
            path { d: "M11 18h7" }
        }),
        TabIcon::FolderCheck => icon(rsx! {
            path { d: "M3 6a2 2 0 0 1 2-2h4l2 3h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z" }
            path { d: "m9.5 13.5 2 2 3.5-4" }
        }),
        TabIcon::Plugin => icon(rsx! {
            path { d: "m7.5 4.27 9 5.15" }
            path { d: "M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z" }
            path { d: "m3.3 7 8.7 5 8.7-5" }
            path { d: "M12 22V12" }
        }),
    }
}

/// The narrowest the Files dock gets, and one step of its edge on the keyboard.
const FILES_MIN: u32 = crate::files_model::MIN_WIDTH;
const FILES_STEP: u32 = 16;

/// The dock's width while its left edge is dragged from `x0` (where it was `w0` wide) to `x`. The
/// dock is at the right of the window, so moving left widens it, up to the folded left bar.
// shortcut: the limit is the folded bar (56 px); with the bar unfolded the last 168 px of a drag do nothing.
fn dragged_width(x0: f64, w0: u32, x: f64) -> u32 {
    dragged_to(x0, w0, x, FILES_MIN)
}

/// Width of a column whose right edge stays put, dragged by its left edge, at least `min`.
fn dragged_to(x0: f64, w0: u32, x: f64, min: u32) -> u32 {
    let right = x0 + f64::from(w0);
    let widest = (right - 56.0).max(f64::from(min));
    (right - x).clamp(f64::from(min), widest).round() as u32
}

/// The width after an arrow key on a column's left edge: left widens, right narrows.
fn keyed_width(key: &Key, now: u32, min: u32) -> Option<u32> {
    match key {
        Key::ArrowLeft => Some(now + FILES_STEP),
        Key::ArrowRight => Some(now.saturating_sub(FILES_STEP).max(min)),
        _ => None,
    }
}

/// The assistant's button in the title bar (G19).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiButton {
    /// The panel is shown.
    pub open: bool,
    /// Chats that run a turn now.
    pub running: usize,
    /// A chat waits for the user.
    pub waiting: bool,
}

fn assistant_button(ai: AiButton, on_click: Option<EventHandler<()>>) -> Element {
    let label = if ai.waiting {
        t("assistant.button_wait")
    } else if ai.running > 0 {
        t("assistant.button_busy")
    } else {
        t("assistant.button")
    };
    let mark = if ai.waiting {
        Some("!".to_owned())
    } else {
        (ai.running > 0).then(|| ai.running.to_string())
    };
    rsx! {
        button {
            class: if ai.open { "relative inline-flex h-8 w-8 items-center justify-center rounded-md bg-[var(--hover-bg)] text-[var(--text)]" } else { "relative inline-flex h-8 w-8 items-center justify-center rounded-md text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]" },
            r#type: "button",
            "aria-label": label,
            title: label,
            "aria-pressed": "{ai.open}",
            "data-role": "assistant-toggle",
            onclick: move |_| {
                if let Some(h) = on_click {
                    h.call(());
                }
            },
            svg { class: ICON, width: "17", height: "17", view_box: "0 0 24 24", fill: "currentColor", "aria-hidden": "true",
                path { d: "M12 2c.9 5.8 4.2 9.1 10 10-5.8.9-9.1 4.2-10 10-.9-5.8-4.2-9.1-10-10 5.8-.9 9.1-4.2 10-10z" }
            }
            if let Some(mark) = mark {
                span {
                    class: "absolute -right-px -top-px h-[15px] min-w-[15px] rounded-lg bg-[var(--warn)] px-[3px] text-center text-[11px] font-bold leading-[15px] text-[var(--bg)]",
                    "data-role": "assistant-badge",
                    {mark}
                }
            }
        }
    }
}

#[component]
pub fn Shell(
    theme: Theme,
    #[props(default)] accent: String,
    #[props(default)] bell: Bell,
    on_bell: Option<EventHandler<usize>>,
    on_read_all: Option<EventHandler<()>>,
    on_bell_add: Option<EventHandler<usize>>,
    /// The bell's "stop the session" button of a row of the watchdog.
    on_bell_stop: Option<EventHandler<usize>>,
    /// Extra content under the Workflow item. The app passes none: the workflows are in the
    /// tab bar's + menu (G2c).
    sidebar: Option<Element>,
    #[props(default)] view: View,
    on_view: Option<EventHandler<View>>,
    /// True when the left bar is folded to its icon column; the app keeps it while it runs.
    #[props(default)]
    collapsed: bool,
    on_collapse: Option<EventHandler<()>>,
    on_drag: Option<EventHandler<()>>,
    on_minimize: Option<EventHandler<()>>,
    on_maximize: Option<EventHandler<()>>,
    on_close: Option<EventHandler<()>>,
    /// Whether the centered Settings modal is open over the window.
    #[props(default)]
    settings_open: bool,
    on_settings: Option<EventHandler<()>>,
    on_settings_close: Option<EventHandler<()>>,
    /// The Settings page, shown inside the centered modal when `settings_open` is true.
    settings: Option<Element>,
    /// One item per tab of the plugins that are on, between Workflow and Settings. None when no
    /// plugin has a tab, so the bar is as it was.
    #[props(default)]
    plugin_tabs: Vec<PluginNav>,
    /// The (plugin, tab) shown while `view` is Plugin.
    #[props(default)]
    plugin_current: Option<(String, String)>,
    on_plugin_tab: Option<EventHandler<(String, String)>>,
    /// The plugin tab's area, shown in the workspace when `view` is Plugin.
    plugin_view: Option<Element>,
    /// The Lịch page (G28), shown in the workspace when `view` is Calendar.
    calendar: Option<Element>,
    /// Dialogs and notices that cover the window whatever the page.
    overlay: Option<Element>,
    /// The Files dock of the app (G6b), at the right of every page while `files_open`.
    files: Option<Element>,
    #[props(default)] files_open: bool,
    on_files: Option<EventHandler<()>>,
    /// Width in px of the dock while it is not maximised.
    #[props(default = 360)]
    files_width: u32,
    /// The dock covers the page, up to the left bar (G6b điều 39).
    #[props(default)]
    files_max: bool,
    on_files_width: Option<EventHandler<u32>>,
    /// The assistant's button; `None` when it is switched off.
    assistant: Option<AiButton>,
    on_assistant: Option<EventHandler<()>>,
    /// Chats that wait, for the bell, while the panel is hidden.
    #[props(default)]
    waiting: Vec<AssistantWaiting>,
    on_waiting: Option<EventHandler<String>>,
    /// The assistant's panel (G19), the right-most column while `panel_open`.
    panel: Option<Element>,
    #[props(default)] panel_open: bool,
    #[props(default = 420)] panel_width: u32,
    on_panel_width: Option<EventHandler<u32>>,
    children: Element,
) -> Element {
    // The dock's edge (G6b điều 40): dragged like the Inspector's.
    let mut dock_width = use_signal(|| files_width.max(FILES_MIN));
    // Pointer x and width at the start of a drag.
    let mut dock_drag = use_signal(|| None::<(f64, u32)>);
    let dock_w = dock_width();
    let mut side_width = use_signal(|| panel_width.max(PANEL_MIN_WIDTH));
    // The assistant changed it in the settings.
    use_effect(use_reactive!(|panel_width| {
        side_width.set(panel_width.max(PANEL_MIN_WIDTH));
    }));
    let mut side_drag = use_signal(|| None::<(f64, u32)>);
    let side_w = side_width();
    let on_plugin = view == View::Plugin;
    let on_calendar = view == View::Calendar;
    let mut pressed_inside = use_signal(|| false);
    let go = move |to: View| {
        move |()| {
            if let Some(h) = on_view {
                h.call(to);
            }
        }
    };
    rsx! {
        // The theme class sits on its own element: the CSS check reads only literal class strings.
        div { "data-theme": theme_name(theme), class: theme_class(theme), style: accent_style(theme, &accent),
        div { class: "flex h-screen w-screen flex-col overflow-hidden bg-[var(--bg)] text-[var(--text)]",
            header {
                class: "relative z-50 flex h-12 shrink-0 select-none items-center justify-between gap-2 border-b border-[var(--border-c)] bg-[var(--surface)] px-3",
                "data-role": "title-bar",
                onmousedown: move |e: MouseEvent| {
                    if e.trigger_button() == Some(dioxus::html::input_data::MouseButton::Primary)
                        && let Some(h) = on_drag
                    {
                        h.call(());
                    }
                },
                ondoubleclick: move |_| {
                    if let Some(h) = on_maximize {
                        h.call(());
                    }
                },
                div {
                    class: "flex min-w-0 items-center gap-2",
                    role: "img",
                    "aria-label": t("app.title"),
                    "data-role": "logo",
                    svg {
                        class: "h-6 w-6 shrink-0",
                        view_box: "0 0 610 630",
                        fill: "currentColor",
                        stroke: "currentColor",
                        stroke_width: "32",
                        stroke_linecap: "butt",
                        stroke_linejoin: "round",
                        "aria-hidden": "true",
                        rect { x: "245", y: "40", width: "110", height: "110", rx: "20", stroke: "none" }
                        rect { x: "465", y: "40", width: "110", height: "110", rx: "20", stroke: "none" }
                        rect { x: "140", y: "260", width: "110", height: "110", rx: "20", stroke: "none" }
                        rect { x: "465", y: "260", width: "110", height: "110", rx: "20", stroke: "none" }
                        rect { x: "35", y: "480", width: "110", height: "110", rx: "20", stroke: "none" }
                        rect { x: "245", y: "480", width: "110", height: "110", rx: "20", stroke: "none" }
                        rect { x: "465", y: "480", width: "110", height: "110", rx: "20", stroke: "none" }
                        path { fill: "none", d: "M300 174V456M274 315H441M520 174V236M520 394V456M262 172L218 242M170 392L120 462" }
                    }
                    div { class: "flex min-w-0 items-center gap-2",
                        span { class: "truncate text-sm font-semibold", {t("app.title")} }
                        span { class: "hidden rounded border border-[var(--border-c)] bg-[var(--surface-2)] px-2 py-0.5 text-xs text-[var(--text-muted)] sm:inline-block", {t("app.subtitle")} }
                    }
                }
                div {
                    class: "ml-auto flex shrink-0 items-center gap-1",
                    onmousedown: |e: MouseEvent| e.stop_propagation(),
                    ondoubleclick: |e: MouseEvent| e.stop_propagation(),
                    button {
                        class: if files_open { "inline-flex h-8 w-8 items-center justify-center rounded-md text-[var(--text)] hover:bg-[var(--hover-bg)]" } else { "inline-flex h-8 w-8 items-center justify-center rounded-md text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]" },
                        r#type: "button",
                        "aria-label": t("files.toggle"),
                        "aria-pressed": "{files_open}",
                        title: t("files.toggle"),
                        "data-role": "files-toggle",
                        onclick: move |_| {
                            if let Some(h) = on_files {
                                h.call(());
                            }
                        },
                        {icon(rsx! {
                            rect { x: "3", y: "4", width: "18", height: "16", rx: "2" }
                            path { d: "M15 4v16" }
                            // The band at the right is filled while the dock is open.
                            if files_open {
                                path { d: "M15 4h4a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-4z", fill: "currentColor", stroke: "none" }
                            }
                        })}
                    }
                    if let Some(ai) = assistant {
                        {assistant_button(ai, on_assistant)}
                    }
                    BellMenu { bell, on_open: on_bell, on_read_all, on_add: on_bell_add, on_stop: on_bell_stop, waiting, on_waiting }
                    button {
                        class: "inline-flex h-8 w-8 items-center justify-center rounded-md text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]",
                        r#type: "button",
                        "aria-label": t("win.minimize"),
                        title: t("win.minimize"),
                        "data-role": "win-minimize",
                        onclick: move |_| {
                            if let Some(h) = on_minimize {
                                h.call(());
                            }
                        },
                        {icon(rsx! { line { x1: "5", y1: "12", x2: "19", y2: "12" } })}
                    }
                    button {
                        class: "inline-flex h-8 w-8 items-center justify-center rounded-md text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]",
                        r#type: "button",
                        "aria-label": t("win.maximize"),
                        title: t("win.maximize"),
                        "data-role": "win-maximize",
                        onclick: move |_| {
                            if let Some(h) = on_maximize {
                                h.call(());
                            }
                        },
                        {icon(rsx! { rect { x: "5", y: "5", width: "14", height: "14", rx: "2" } })}
                    }
                    button {
                        class: "inline-flex h-8 w-8 items-center justify-center rounded-md text-[var(--text-muted)] hover:bg-[var(--err)] hover:text-white",
                        r#type: "button",
                        "aria-label": t("win.close"),
                        title: t("win.close"),
                        "data-role": "win-close",
                        onclick: move |_| {
                            if let Some(h) = on_close {
                                h.call(());
                            }
                        },
                        {icon(rsx! { path { d: "M18 6 6 18M6 6l12 12" } })}
                    }
                }
            }
            div { class: "flex min-h-0 flex-1",
                nav {
                    class: if collapsed {
                        "flex w-14 shrink-0 flex-col border-r border-[var(--border-c)] bg-[var(--sidebar)] p-2 text-sm max-sm:data-[under=panel]:hidden"
                    } else {
                        "flex w-14 shrink-0 flex-col border-r border-[var(--border-c)] bg-[var(--sidebar)] p-2 text-sm sm:w-56 max-sm:data-[under=panel]:hidden"
                    },
                    "aria-label": t("nav.label"),
                    "data-under": panel_open.then_some("panel"),
                    ul { class: "flex min-h-0 flex-1 flex-col",
                        li {
                            class: "min-h-0 overflow-auto",
                            "data-role": "nav-item",
                            NavButton {
                                role: "nav-workflow",
                                label: t("nav.workflow"),
                                current: !settings_open && view == View::Workflow,
                                collapsed,
                                onclick: go(View::Workflow),
                                {icon(rsx! {
                                    rect { x: "3", y: "3", width: "8", height: "8", rx: "2" }
                                    path { d: "M7 11v4a2 2 0 0 0 2 2h4" }
                                    rect { x: "13", y: "13", width: "8", height: "8", rx: "2" }
                                })}
                            }
                            {sidebar}
                        }
                        for p in plugin_tabs.iter() {
                            li { key: "{p.plugin}/{p.tab}", "data-role": "nav-item",
                                NavButton {
                                    role: "nav-plugin",
                                    label: p.title.clone(),
                                    current: !settings_open && on_plugin && plugin_current.as_ref() == Some(&(p.plugin.clone(), p.tab.clone())),
                                    collapsed,
                                    onclick: {
                                        let at = (p.plugin.clone(), p.tab.clone());
                                        move |()| {
                                            if let Some(h) = on_plugin_tab {
                                                h.call(at.clone());
                                            }
                                        }
                                    },
                                    {plugin_tab_icon(p.icon.as_deref(), &p.tab)}
                                }
                            }
                        }
                        li { "data-role": "nav-item",
                            NavButton {
                                role: "nav-calendar",
                                label: t("nav.calendar"),
                                current: !settings_open && on_calendar,
                                collapsed,
                                onclick: go(View::Calendar),
                                {icon(rsx! {
                                    rect { x: "3", y: "5", width: "18", height: "16", rx: "2" }
                                    path { d: "M3 10h18M8 3v4M16 3v4" }
                                })}
                            }
                        }
                    }
                    ul { class: "space-y-0.5 border-t border-[var(--border-c)] pt-2",
                        li { "data-role": "nav-item",
                            NavButton {
                                role: "nav-settings",
                                label: t("settings.title"),
                                current: settings_open,
                                collapsed,
                                onclick: move |()| {
                                    if let Some(h) = on_settings {
                                        h.call(());
                                    }
                                },
                                {icon(rsx! {
                                    path { d: "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" }
                                    circle { cx: "12", cy: "12", r: "3" }
                                })}
                            }
                        }
                        li {
                            NavButton {
                                role: "nav-collapse",
                                label: if collapsed { t("nav.expand") } else { t("nav.collapse") },
                                collapsed,
                                expanded: !collapsed,
                                onclick: move |()| {
                                    if let Some(h) = on_collapse {
                                        h.call(());
                                    }
                                },
                                {icon(rsx! {
                                    rect { x: "3", y: "3", width: "18", height: "18", rx: "2" }
                                    path { d: "M9 3v18" }
                                })}
                            }
                        }
                    }
                }
                main {
                    // Under 640 px an open dock takes the room of the page.
                    class: if files_open && files_max { "hidden" } else if files_open || panel_open { "hidden min-h-0 min-w-0 flex-1 flex-col sm:flex" } else { "flex min-h-0 min-w-0 flex-1 flex-col" },
                    "data-role": "workspace",
                    if on_plugin {
                        {plugin_view}
                    }
                    if on_calendar {
                        {calendar}
                    }
                    // Hidden, not removed, so tabs, view and selection are as they were on return.
                    div {
                        class: if on_plugin || on_calendar { "hidden" } else { "flex min-h-0 flex-1 flex-col" },
                        "data-role": "workflow-view",
                        {children}
                    }
                }
                if files_open {
                    aside {
                        // Maximised it takes the whole page; else its width, giving way when the window is small.
                        class: if files_max { "relative flex min-h-0 min-w-0 flex-1 flex-col border-l border-[var(--border-c)] bg-[var(--surface)] text-sm max-sm:data-[under=panel]:hidden" } else { "relative flex min-h-0 min-w-0 flex-1 flex-col border-l border-[var(--border-c)] bg-[var(--surface)] text-sm sm:w-[var(--files-w)] sm:flex-initial max-sm:data-[under=panel]:hidden" },
                        style: "--files-w:{dock_w}px",
                        "data-role": "files-aside",
                        "data-under": panel_open.then_some("panel"),
                        if !files_max {
                            div {
                                class: "absolute inset-y-0 left-0 z-10 hidden w-1.5 cursor-col-resize hover:bg-[var(--accent-c)] sm:block",
                                style: "touch-action:none",
                                role: "separator",
                                tabindex: "0",
                                "aria-orientation": "vertical",
                                "aria-label": t("files.resize"),
                                "aria-valuemin": "{FILES_MIN}",
                                "aria-valuenow": "{dock_w}",
                                "data-role": "files-resizer",
                                onpointerdown: move |e: PointerEvent| dock_drag.set(Some((e.client_coordinates().x, dock_width()))),
                                onkeydown: move |e: KeyboardEvent| {
                                    let next = match e.key() {
                                        Key::ArrowLeft => dock_width() + FILES_STEP,
                                        Key::ArrowRight => dock_width().saturating_sub(FILES_STEP).max(FILES_MIN),
                                        _ => return,
                                    };
                                    dock_width.set(next);
                                    if let Some(h) = on_files_width {
                                        h.call(next);
                                    }
                                },
                            }
                            // While dragging, this covers the page so the pointer cannot leave the drag.
                            if dock_drag().is_some() {
                                div {
                                    class: "fixed inset-0 z-50 cursor-col-resize",
                                    "data-role": "files-drag",
                                    onpointermove: move |e: PointerEvent| {
                                        if let Some((x0, w0)) = dock_drag() {
                                            dock_width.set(dragged_width(x0, w0, e.client_coordinates().x));
                                        }
                                    },
                                    onpointerup: move |_| {
                                        if dock_drag.take().is_some() && let Some(h) = on_files_width {
                                            h.call(dock_width());
                                        }
                                    },
                                    onpointerleave: move |_| {
                                        if dock_drag.take().is_some() && let Some(h) = on_files_width {
                                            h.call(dock_width());
                                        }
                                    },
                                }
                            }
                        }
                        {files}
                    }
                }
                if panel_open {
                    aside {
                        class: "relative flex min-h-0 min-w-0 flex-1 flex-col border-l border-[var(--border-c)] bg-[var(--bg)] sm:w-[var(--panel-w)] sm:min-w-[320px] sm:flex-initial",
                        style: "--panel-w:{side_w}px",
                        "aria-label": t("assistant.button"),
                        "data-role": "assistant-aside",
                        div {
                            class: "absolute inset-y-0 left-0 z-30 hidden w-1.5 cursor-col-resize hover:bg-[var(--accent-c)] sm:block",
                            style: "touch-action:none",
                            role: "separator",
                            tabindex: "0",
                            "aria-orientation": "vertical",
                            "aria-label": t("assistant.resize"),
                            "aria-valuemin": "{PANEL_MIN_WIDTH}",
                            "aria-valuenow": "{side_w}",
                            "data-role": "assistant-resizer",
                            onpointerdown: move |e: PointerEvent| side_drag.set(Some((e.client_coordinates().x, side_width()))),
                            onkeydown: move |e: KeyboardEvent| {
                                let Some(next) = keyed_width(&e.key(), side_width(), PANEL_MIN_WIDTH) else { return };
                                e.prevent_default();
                                side_width.set(next);
                                if let Some(h) = on_panel_width {
                                    h.call(next);
                                }
                            },
                        }
                        // While dragging, this covers the page so the pointer cannot leave the drag.
                        if side_drag().is_some() {
                            div {
                                class: "fixed inset-0 z-50 cursor-col-resize",
                                "data-role": "assistant-drag",
                                onpointermove: move |e: PointerEvent| {
                                    if let Some((x0, w0)) = side_drag() {
                                        side_width.set(dragged_to(x0, w0, e.client_coordinates().x, PANEL_MIN_WIDTH));
                                    }
                                },
                                onpointerup: move |_| {
                                    if side_drag.take().is_some() && let Some(h) = on_panel_width {
                                        h.call(side_width());
                                    }
                                },
                                onpointerleave: move |_| {
                                    if side_drag.take().is_some() && let Some(h) = on_panel_width {
                                        h.call(side_width());
                                    }
                                },
                            }
                        }
                        {panel}
                    }
                }
                if settings_open {
                    div {
                        class: "fixed inset-x-0 bottom-0 top-12 z-40 flex items-center justify-center bg-black/50 p-4 sm:p-6",
                        "data-role": "settings-backdrop",
                        onmousedown: move |_| pressed_inside.set(false),
                        onclick: move |_| {
                            if pressed_inside() {
                                pressed_inside.set(false);
                                return;
                            }
                            if let Some(h) = on_settings_close {
                                h.call(());
                            }
                        },
                        div {
                            class: "flex h-full max-h-[40rem] w-full max-w-[920px] flex-col overflow-hidden rounded-2xl border border-[var(--border-c)] bg-[var(--surface)] shadow-xl",
                            role: "dialog",
                            "aria-modal": "true",
                            "aria-label": t("settings.title"),
                            "data-role": "settings-dialog",
                            onmousedown: move |e: MouseEvent| {
                                pressed_inside.set(true);
                                e.stop_propagation();
                            },
                            onclick: |e: MouseEvent| e.stop_propagation(),
                            {settings}
                        }
                    }
                }
            }
            {overlay}
        }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::settings::SettingsStore;

    fn html(theme: Theme) -> String {
        dioxus_ssr::render_element(rsx! {
            Shell { theme, "x" }
        })
    }

    /// The opening tag of the first element carrying `data-role="<role>"`.
    fn tag<'a>(html: &'a str, role: &str) -> &'a str {
        let at = html
            .find(&format!("data-role=\"{role}\""))
            .unwrap_or_else(|| panic!("no {role}"));
        let start = html[..at].rfind('<').unwrap();
        &html[start..at + html[at..].find('>').unwrap()]
    }

    /// The shell on `view`, with a stand-in Settings modal and workflow content.
    fn on(view: View, settings_open: bool) -> String {
        dioxus_ssr::render_element(rsx! {
            Shell { theme: Theme::Dark, view, settings_open,
                settings: rsx! { div { "data-role": "settings-stub" } },
                overlay: rsx! { div { "data-role": "overlay-stub" } },
                div { "data-role": "canvas-stub" }
            }
        })
    }

    /// The element carrying `data-role="<role>"`, up to its closing `</div>`.
    fn block<'a>(html: &'a str, role: &str) -> &'a str {
        let at = html.find(&format!("data-role=\"{role}\"")).unwrap();
        let start = html[..at].rfind('<').unwrap();
        &html[start..]
    }

    /// The shell with the left bar open or folded, on Workflow or with the Settings modal open.
    fn bar(collapsed: bool, settings_open: bool) -> String {
        dioxus_ssr::render_element(rsx! {
            Shell { theme: Theme::Dark, collapsed, view: View::Workflow, settings_open, "x" }
        })
    }

    /// The left bar: from `<nav` to `</nav>`.
    fn nav_of(h: &str) -> &str {
        &h[h.find("<nav").expect("left bar")..h.find("</nav>").unwrap()]
    }

    /// Every class token of the tag, split on spaces.
    fn has_class(tag: &str, class: &str) -> bool {
        let at = tag.find("class=\"").expect("class") + "class=\"".len();
        tag[at..][..tag[at..].find('"').unwrap()]
            .split(' ')
            .any(|c| c == class)
    }

    #[test]
    fn s01_v16_03_frame_has_title_bar_left_bar_with_workflow_and_settings_and_workspace() {
        let h = html(Theme::Dark);
        let header = &h[h.find("<header").expect("title bar")..h.find("</header>").unwrap()];
        assert!(
            header.contains("data-role=\"logo\""),
            "logo heads the left bar"
        );
        assert!(header.contains(t("app.title")));
        assert!(header.contains("data-role=\"bell\""), "bell in title bar");
        assert!(tag(&h, "bell").contains(&format!("aria-label=\"{}\"", t("bell.label"))));

        let nav = nav_of(&h);
        // The calendar is there without any plugin (G28).
        assert_eq!(nav.matches("data-role=\"nav-item\"").count(), 3);
        let calendar = nav
            .find("data-role=\"nav-calendar\"")
            .expect("Calendar item");
        assert!(nav.contains(t("nav.calendar")));
        let workflow = nav
            .find("data-role=\"nav-workflow\"")
            .expect("Workflow item");
        let settings = nav
            .find("data-role=\"nav-settings\"")
            .expect("Settings item");
        let collapse = nav
            .find("data-role=\"nav-collapse\"")
            .expect("Collapse button");
        assert!(
            workflow < calendar && calendar < settings && settings < collapse,
            "Collapse comes last"
        );
        assert!(nav.contains(t("nav.workflow")));
        assert!(tag(&h, "nav-settings").starts_with("<button"));
        assert!(nav.contains(&format!(
            "<span class=\"truncate\">{}</span>",
            t("settings.title")
        )));
        assert!(nav.contains(t("nav.collapse")));
        crate::a11y::assert_controls_named(nav);

        assert!(tag(&h, "workspace").starts_with("<main"));
    }

    /// T-01, T-02: the bar has the logo, Workflow, Calendar, Settings and Collapse, and nothing else.
    #[test]
    fn t01_t02_the_left_bar_has_four_things_and_no_fake_items() {
        let h = html(Theme::Dark);
        let nav = nav_of(&h);
        assert_eq!(
            nav.matches("<button").count(),
            4,
            "Workflow, Calendar, Settings, Collapse"
        );
        assert!(h.contains("data-role=\"logo\""));
        // The workflow list moved to the tab bar's + menu (G2c).
        for gone in [
            "catalog-item",
            "list-create",
            "list-import",
            "rename-workflow",
            "delete-workflow",
            t("list.create"),
            t("list.import"),
        ] {
            assert!(!h.contains(gone), "{gone} is not in the left bar");
        }
        // Items of the prototype that have no feature yet.
        for fake in ["Đơn hàng", "Plugin", "Hùng Nguyễn", "<select", "<input"] {
            assert!(!nav.contains(fake), "no fake {fake} in left bar");
        }
    }

    /// T-03: the current page has `aria-current` and the accent mark; Settings sits between
    /// Workflow and Collapse.
    #[test]
    fn t03_the_current_item_is_marked_and_settings_sits_above_collapse() {
        for (settings_open, current, other) in [
            (false, "nav-workflow", "nav-settings"),
            (true, "nav-settings", "nav-workflow"),
        ] {
            let h = bar(false, settings_open);
            let nav = nav_of(&h);
            assert!(
                tag(&h, current).contains("aria-current=\"page\""),
                "{current}"
            );
            assert!(!tag(&h, other).contains("aria-current"), "{other}");
            assert_eq!(nav.matches("aria-current=\"page\"").count(), 1);
            assert_eq!(nav.matches("data-role=\"nav-mark\"").count(), 1);
            let at = nav.find(&format!("data-role=\"{current}\"")).unwrap();
            assert!(
                nav[at..].find("nav-mark").unwrap() < nav[at..].find("</button>").unwrap(),
                "the mark is inside the current item"
            );
            assert!(
                nav.contains("bg-[var(--accent-c)]"),
                "the mark is the accent colour"
            );
        }
    }

    /// T-04: every control is named, and every icon follows the theme.
    #[test]
    fn t04_items_are_named_buttons_and_icons_use_current_colour() {
        for collapsed in [false, true] {
            let h = bar(collapsed, false);
            let nav = nav_of(&h);
            let logo =
                &h[h.find("data-role=\"logo\"").unwrap()..h.find("data-role=\"bell\"").unwrap()];
            crate::a11y::assert_controls_named(nav);
            for part in [nav] {
                let icons = part.matches("<svg").count();
                assert!(icons > 0);
                assert_eq!(part.matches("stroke=\"currentColor\"").count(), icons);
                for hard in ["#", "rgb(", "fill=\"black\"", "fill=\"white\""] {
                    assert!(!part.contains(hard), "{hard} is a hard-coded colour");
                }
            }
            assert!(logo.contains("<svg"), "logo has an SVG mark");
            assert_eq!(
                nav.matches("<svg").count(),
                4,
                "Workflow, Calendar, Settings, Collapse"
            );
        }
    }

    /// T-05: Collapse folds the bar to a 56 px icon column, open again it is 224 px, and the
    /// page does not change.
    #[test]
    fn t05_collapse_folds_to_an_icon_column_and_opens_again() {
        let open = bar(false, true);
        let folded = bar(true, true);

        let (n, f) = (nav_of(&open), nav_of(&folded));
        assert!(has_class(n, "sm:w-56"), "224 px open");
        assert!(
            has_class(f, "w-14") && !f.contains("sm:w-56"),
            "56 px folded"
        );

        for (role, name) in [
            ("nav-workflow", t("nav.workflow")),
            ("nav-settings", t("settings.title")),
            ("nav-collapse", t("nav.expand")),
        ] {
            let el = tag(&folded, role);
            assert!(
                el.contains(&format!("aria-label=\"{name}\"")),
                "{role} aria-label"
            );
            assert!(el.contains(&format!("title=\"{name}\"")), "{role} title");
        }
        // Names are hidden, not drawn.
        for name in [t("nav.workflow"), t("settings.title"), t("nav.collapse")] {
            assert!(
                !f.contains(&format!(">{name}<")),
                "{name} is hidden when folded"
            );
        }
        assert!(tag(&folded, "nav-collapse").contains("aria-expanded=\"false\""));
        assert!(tag(&open, "nav-collapse").contains("aria-expanded=\"true\""));
        assert!(nav_of(&open).contains(&format!(">{}<", t("nav.collapse"))));

        // The same state, folded or not, with workflow kept visible underneath the modal.
        for h in [&open, &folded] {
            assert!(tag(h, "nav-settings").contains("aria-current=\"page\""));
            assert!(!tag(h, "workflow-view").contains("hidden"));
        }
    }

    /// T-06: folding is kept only while the app runs.
    #[test]
    fn t06_folding_is_not_a_saved_setting() {
        let saved = serde_json::to_string(&Settings::default()).unwrap();
        for word in ["collapse", "sidebar", "fold"] {
            assert!(
                !saved.contains(word),
                "settings.json would keep {word}: {saved}"
            );
        }
        assert!(!nav_of(&bar(false, false)).contains(t("nav.expand")));
    }

    /// T-10: the bar and its logo cell are fixed columns and the workspace may shrink, so no
    /// width pushes the window into a horizontal scroll at 1000 x 640.
    #[test]
    fn t10_the_bar_does_not_push_the_workspace_out_of_the_window() {
        for collapsed in [false, true] {
            let h = bar(collapsed, false);
            assert!(has_class(&h[h.find("<nav").unwrap()..], "shrink-0"));
            assert!(has_class(tag(&h, "workspace"), "min-w-0"));
            let root = &h[h.find("class=\"flex h-screen").unwrap()..];
            assert!(root[..root.find('>').unwrap()].contains("overflow-hidden"));
        }
    }

    #[test]
    fn s02_settings_modal_opens_centered_over_the_workspace() {
        let w = on(View::Workflow, false);
        assert!(!w.contains("settings-stub"));
        assert!(!w.contains("settings-backdrop"));
        assert!(!tag(&w, "workflow-view").contains("hidden"));
        assert!(!tag(&w, "nav-settings").contains("aria-current"));

        let s = on(View::Workflow, true);
        let backdrop = block(&s, "settings-backdrop");
        assert!(backdrop.contains("data-role=\"settings-dialog\""));
        assert!(backdrop.contains("data-role=\"settings-stub\""));
        assert!(tag(&s, "settings-dialog").contains("aria-modal=\"true\""));
        assert!(!tag(&s, "workflow-view").contains("hidden"));
        assert!(tag(&s, "nav-settings").contains("aria-current=\"page\""));
        // Overlays (dialogs) sit after the workspace and Settings modal, outside the hidden part.
        for h in [&w, &s] {
            assert!(h.find("overlay-stub").unwrap() > h.find("</main>").unwrap());
        }
        assert!(s.find("overlay-stub").unwrap() > s.find("settings-backdrop").unwrap());
    }

    #[test]
    fn s03_esc_closes_settings_modal() {
        assert!(!crate::state::settings_on_key(true, "Escape", false, false));
        assert!(!crate::state::settings_on_key(
            false, "Escape", false, false
        ));
    }

    #[test]
    fn s04_workflow_content_stays_mounted_while_settings_shows() {
        // Not unmounted, so the canvas keeps its tab, view and selection signals.
        let s = on(View::Workflow, true);
        assert!(block(&s, "workflow-view").contains("data-role=\"canvas-stub\""));
    }

    #[test]
    fn s05_ctrl_comma_opens_settings_unless_dragging_or_a_dialog_is_open() {
        assert!(crate::state::settings_on_key(false, ",", true, false));
        assert!(!crate::state::settings_on_key(false, ",", false, false));
        assert!(!crate::state::settings_on_key(false, ".", true, false));
        assert!(!crate::state::settings_on_key(false, ",", true, true));
        assert!(crate::state::settings_on_key(true, "Escape", false, true));
    }

    #[test]
    fn s06_ctrl_comma_again_closes_settings() {
        assert!(!crate::state::settings_on_key(true, ",", true, false));
        assert_eq!(on(View::Workflow, true), on(View::Workflow, true));
    }

    #[test]
    fn v16_04_workspace_stretches_and_nothing_has_a_fixed_pixel_height() {
        let h = html(Theme::Dark);
        let main = tag(&h, "workspace");
        for class in ["flex-1", "min-h-0"] {
            assert!(
                main.split(['"', ' ']).any(|c| c == class),
                "workspace lacks {class}"
            );
        }
        let row = &h[..h.find("data-role=\"workspace\"").unwrap()];
        let row = &row[row.rfind("<div").unwrap()..];
        assert!(row.contains("flex-1") && row.contains("min-h-0"));
        assert!(!h.contains("h-["), "no arbitrary height class");
        assert!(!h.contains("height:"), "no inline height");
    }

    #[test]
    fn v16_05_data_theme_follows_settings_and_changes_with_them() {
        assert!(html(Theme::Dark).contains("data-theme=\"dark\""));
        assert!(html(Theme::Light).contains("data-theme=\"light\""));

        let dir = tempfile::tempdir().unwrap();
        let (store, err) = SettingsStore::open(dir.path().join("settings.json"));
        assert!(err.is_none());
        let rx = store.subscribe();
        let mut seen = Vec::new();
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {
                let change = async {
                    let light = Settings {
                        theme: Theme::Light,
                        ..store.get()
                    };
                    store.save(light).unwrap();
                    drop(store);
                };
                tokio::join!(follow_settings(rx, |s| seen.push(s.theme)), change);
            });
        assert_eq!(seen, [Theme::Dark, Theme::Light]);
        assert!(html(*seen.last().unwrap()).contains("data-theme=\"light\""));
    }

    /// QA v1 on #156: a fixed `w-56` left bar took most of a 375px window.
    #[test]
    fn left_bar_is_narrower_below_sm() {
        let h = html(Theme::Dark);
        assert!(
            !h.split(['"', ' ']).any(|c| c == "w-56"),
            "fixed w-56 below sm"
        );
        assert!(h.split(['"', ' ']).any(|c| c == "sm:w-56"));
    }

    /// A 375px window: the open bar is an icon column below `sm`, so the board keeps its room.
    #[test]
    fn open_left_bar_is_an_icon_column_below_sm() {
        let h = bar(false, false);
        let classes: Vec<&str> = h.split(['"', ' ']).collect();
        assert!(classes.contains(&"w-14") && classes.contains(&"sm:w-56"));
        assert!(
            classes.contains(&"max-sm:text-[0px]"),
            "labels shrink to nothing"
        );
    }

    /// T-11: the title bar spans the full width on `--surface`, with logo, title, subtitle and bell.
    #[test]
    fn t11_title_bar_spans_full_width_with_subtitle_and_no_sidebar_box() {
        for collapsed in [false, true] {
            let h = bar(collapsed, false);
            let header = &h[h.find("<header").unwrap()..h.find("</header>").unwrap()];
            assert!(has_class(tag(&h, "title-bar"), "bg-[var(--surface)]"));
            assert!(!header.contains("bg-[var(--sidebar)]"));
            assert!(!has_class(tag(&h, "logo"), "sm:w-56"));
            assert!(!has_class(tag(&h, "logo"), "w-14"));
            assert!(header.contains(t("app.title")));
            assert!(header.contains(t("app.subtitle")));
            assert!(header.contains("data-role=\"bell\""));
            for role in ["win-minimize", "win-maximize", "win-close"] {
                assert!(header.contains(&format!("data-role=\"{role}\"")), "{role}");
            }
            crate::a11y::assert_controls_named(header);
        }
    }

    /// T-13: left bar items use `text-sm font-medium`; the current item uses `--surface`, `--border-c`
    /// and a rounded accent pill mark.
    #[test]
    fn t13_left_bar_uses_sample_typography_and_active_surface() {
        let h = bar(false, false);
        let current = tag(&h, "nav-workflow");
        assert!(has_class(current, "text-sm"));
        assert!(has_class(current, "font-medium"));
        assert!(has_class(current, "bg-[var(--surface)]"));
        assert!(has_class(current, "border-[var(--border-c)]"));
        let mark = tag(&h, "nav-mark");
        assert!(has_class(mark, "w-1"));
        assert!(has_class(mark, "h-4"));
        assert!(has_class(mark, "rounded-full"));
        assert!(has_class(mark, "bg-[var(--accent-c)]"));
    }

    /// T-14: both dark and light themes use the prototype CSS variables without hard-coded colours
    /// on the frame classes.
    #[test]
    fn t14_frame_uses_theme_variables_in_both_themes() {
        for (theme, cls) in [(Theme::Dark, "theme-dark"), (Theme::Light, "theme-light")] {
            let h = html(theme);
            assert!(h.contains(cls));
            assert!(h.contains("bg-[var(--bg)]"));
            assert!(h.contains("bg-[var(--surface)]"));
            assert!(h.contains("bg-[var(--sidebar)]"));
            assert!(h.contains("border-[var(--border-c)]"));
            let nav = nav_of(&h);
            assert!(!nav.contains("bg-[#") && !nav.contains("text-[#"));
        }
    }
    fn navs() -> Vec<PluginNav> {
        [("a", "don", "Đơn hàng"), ("b", "kho", "Kho")]
            .map(|(plugin, tab, title)| PluginNav {
                plugin: plugin.into(),
                tab: tab.into(),
                title: title.into(),
                icon: None,
            })
            .to_vec()
    }

    #[test]
    fn plugin_tabs_render_distinct_icons_for_knowledge_orders_and_done_archive() {
        let tabs = vec![
            PluginNav {
                plugin: "ohta-kho".into(),
                tab: "kho-tri-thuc".into(),
                title: "Kho tri thức".into(),
                icon: None,
            },
            PluginNav {
                plugin: "teams".into(),
                tab: "don".into(),
                title: "Đơn".into(),
                icon: None,
            },
            PluginNav {
                plugin: "ohta-kho".into(),
                tab: "kho-du-lieu".into(),
                title: "Kho dữ liệu".into(),
                icon: None,
            },
            PluginNav {
                plugin: "other".into(),
                tab: "other".into(),
                title: "Khác".into(),
                icon: None,
            },
        ];
        let h = with_plugin_tabs(View::Workflow, tabs, None);
        let nav = nav_of(&h);
        assert!(nav.contains("M2 4h6a4 4 0 0 1 4 4v12"));
        assert!(nav.contains("M11 18h7"));
        assert!(nav.contains("m9.5 13.5 2 2 3.5-4"));
        assert!(nav.contains("m7.5 4.27 9 5.15"));

        // Explicit icon overrides the tab name fallback.
        let explicit = vec![PluginNav {
            plugin: "teams".into(),
            tab: "don".into(),
            title: "Đơn".into(),
            icon: Some("book".into()),
        }];
        let h_explicit = with_plugin_tabs(View::Workflow, explicit, None);
        let nav_explicit = nav_of(&h_explicit);
        assert!(nav_explicit.contains("M2 4h6a4 4 0 0 1 4 4v12"));
        assert!(!nav_explicit.contains("M11 18h7"));
    }

    fn with_plugin_tabs(
        view: View,
        tabs: Vec<PluginNav>,
        current: Option<(String, String)>,
    ) -> String {
        dioxus_ssr::render_element(rsx! {
            Shell {
                theme: Theme::Dark,
                view,
                plugin_tabs: tabs,
                plugin_current: current,
                plugin_view: rsx! { div { "data-role": "the-plugin-tab" } },
                settings: rsx! { div { "data-role": "the-settings" } },
                div { "data-role": "the-workflow" }
            }
        })
    }

    /// G28 item 1: the calendar has its own page; the workflow stays mounted, hidden.
    #[test]
    fn g28_1_the_calendar_page_takes_the_workspace() {
        let page = |view: View| {
            dioxus_ssr::render_element(rsx! {
                Shell {
                    theme: Theme::Dark,
                    view,
                    calendar: rsx! { div { "data-role": "the-calendar" } },
                    div { "data-role": "the-workflow" }
                }
            })
        };
        let h = page(View::Calendar);
        assert!(h.contains("the-calendar") && h.contains("the-workflow"));
        assert!(has_class(tag(&h, "workflow-view"), "hidden"));
        assert!(tag(&h, "nav-calendar").contains("aria-current=\"page\""));
        assert!(!tag(&h, "nav-workflow").contains("aria-current"));
        assert!(!page(View::Workflow).contains("the-calendar"));
    }

    /// PL-22: no plugin tab, the three items of the app; with tabs, one item each between Workflow
    /// and the calendar, named, and gone again when the list is empty.
    #[test]
    fn pl22_plugin_tabs_add_one_item_each_between_workflow_and_settings() {
        let none = with_plugin_tabs(View::Workflow, vec![], None);
        assert_eq!(nav_of(&none).matches("data-role=\"nav-item\"").count(), 3);
        assert!(!none.contains("nav-plugin"));
        let h = with_plugin_tabs(View::Workflow, navs(), None);
        let nav = nav_of(&h);
        assert_eq!(nav.matches("data-role=\"nav-item\"").count(), 5);
        assert_eq!(nav.matches("data-role=\"nav-plugin\"").count(), 2);
        let at = |role: &str| nav.find(&format!("data-role=\"{role}\"")).unwrap();
        let first_plugin = at("nav-plugin");
        assert!(at("nav-workflow") < first_plugin && first_plugin < at("nav-calendar"));
        assert!(at("nav-calendar") < at("nav-settings"));
        for name in ["Đơn hàng", "Kho"] {
            assert!(nav.contains(&format!("aria-label=\"{name}\"")), "{nav}");
        }
        assert!(nav.find("Đơn hàng").unwrap() < nav.find("Kho").unwrap());
        crate::a11y::assert_controls_named(nav);
        // Folded, the name moves to the tooltip like the other items.
        let folded = dioxus_ssr::render_element(
            rsx! { Shell { theme: Theme::Dark, collapsed: true, plugin_tabs: navs(), "x" } },
        );
        assert!(nav_of(&folded).contains("title=\"Đơn hàng\""));
        // Taken away again (the plugin was switched off), the bar is as before: nothing to rebuild.
        let gone = with_plugin_tabs(View::Workflow, vec![], None);
        assert_eq!(nav_of(&gone).matches("data-role=\"nav-item\"").count(), 3);
    }

    /// PL-22: the shown tab is the current item; its area replaces the page and the workflow
    /// stays mounted, hidden.
    #[test]
    fn pl22_the_chosen_plugin_tab_is_current_and_shows_its_area() {
        let h = with_plugin_tabs(View::Plugin, navs(), Some(("b".into(), "kho".into())));
        let nav = nav_of(&h);
        let current: Vec<_> = nav.match_indices("aria-current=\"page\"").collect();
        assert_eq!(current.len(), 1, "{nav}");
        let tag_at = nav[..current[0].0].rfind("<button").unwrap();
        assert!(
            nav[tag_at..current[0].0].contains("aria-label=\"Kho\""),
            "{nav}"
        );
        assert!(h.contains("the-plugin-tab") && !h.contains("the-settings"));
        assert!(has_class(tag(&h, "workflow-view"), "hidden"));
        assert!(h.contains("the-workflow"), "the workflow stays mounted");
        // On the workflow page the plugin area is not drawn.
        let w = with_plugin_tabs(View::Workflow, navs(), None);
        assert!(!w.contains("the-plugin-tab"));
        assert!(nav_of(&w).contains("aria-label=\"Workflow\""));
    }

    // G6b U1, U2, U12 (docs/specs/G6b-khung-files-toan-app/tests.md): the Files dock in the frame.

    fn with_dock(view: View, files_open: bool) -> String {
        dioxus_ssr::render_element(rsx! {
            Shell { theme: Theme::Dark, view, files_open,
                files: rsx! { div { "data-role": "dock-stub" } },
                settings: rsx! { div { "data-role": "settings-stub" } },
                plugin_view: rsx! { div { "data-role": "plugin-stub" } },
                div { "data-role": "canvas-stub" }
            }
        })
    }

    #[test]
    fn g6b_u1_the_title_bar_has_a_named_files_button_before_the_bell() {
        let h = html(Theme::Dark);
        let header = &h[h.find("<header").unwrap()..h.find("</header>").unwrap()];
        let button = tag(header, "files-toggle");
        assert!(button.starts_with("<button"), "{button}");
        assert!(
            button.contains("aria-label=\"Mở hoặc ẩn khung Files\""),
            "{button}"
        );
        assert!(
            button.contains("aria-pressed=\"false\""),
            "closed at first: {button}"
        );
        assert!(
            header.find("data-role=\"files-toggle\"") < header.find("data-role=\"bell\""),
            "before the bell"
        );
        let open = with_dock(View::Workflow, true);
        assert!(tag(&open, "files-toggle").contains("aria-pressed=\"true\""));
    }

    #[test]
    fn g6b_u2_the_dock_shows_on_every_page_when_open_and_needs_no_workflow() {
        // Settings is a dialog over the page now (staging 0a05bba), so the pages are these two.
        for view in [View::Workflow, View::Plugin] {
            let h = with_dock(view, true);
            assert!(tag(&h, "files-aside").starts_with("<aside"), "{view:?}");
            assert!(h.contains("data-role=\"dock-stub\""), "{view:?}");
            // Beside the page, after it, under the title bar.
            assert!(h.find("data-role=\"workspace\"") < h.find("data-role=\"files-aside\""));
            assert!(h.find("</header>") < h.find("data-role=\"files-aside\""));
            let closed = with_dock(view, false);
            assert!(
                !closed.contains("files-aside") && !closed.contains("dock-stub"),
                "{view:?}"
            );
        }
    }

    #[test]
    fn g6b_u12_narrow_windows_give_the_dock_the_room() {
        let open = with_dock(View::Workflow, true);
        let page = tag(&open, "workspace");
        assert!(
            has_class(page, "hidden") && has_class(page, "sm:flex"),
            "{page}"
        );
        let dock = tag(&open, "files-aside");
        assert!(
            has_class(dock, "flex-1") && has_class(dock, "sm:w-[var(--files-w)]"),
            "{dock}"
        );
        // Under 640 px it takes what the left bar leaves; from 640 px it is 360 px wide.
        assert!(
            has_class(dock, "min-w-0")
                && has_class(dock, "sm:flex-initial")
                && dock.contains("--files-w:360px")
        );
        let closed = with_dock(View::Workflow, false);
        let page = tag(&closed, "workspace");
        assert!(
            !has_class(page, "hidden") && has_class(page, "flex"),
            "{page}"
        );
    }

    #[test]
    fn g6b_u17_max_gives_the_dock_the_whole_page_and_the_edge_resizes() {
        let page = |files_max: bool| {
            dioxus_ssr::render_element(rsx! {
                Shell { theme: Theme::Dark, files_open: true, files_max, files_width: 500,
                    files: rsx! { div { "data-role": "dock-stub" } },
                    div { "data-role": "canvas-stub" }
                }
            })
        };
        let h = page(false);
        let edge = tag(&h, "files-resizer");
        assert!(
            edge.contains("role=\"separator\"") && edge.contains("tabindex=\"0\""),
            "{edge}"
        );
        assert!(
            edge.contains("aria-label=\"Đổi độ rộng khung Files\""),
            "{edge}"
        );
        assert!(edge.contains("aria-valuenow=\"500\"") && edge.contains("aria-valuemin=\"280\""));
        assert!(tag(&h, "files-aside").contains("--files-w:500px"));
        assert!(
            h.contains("data-role=\"nav-workflow\""),
            "the left bar stays"
        );

        let h = page(true);
        let main = tag(&h, "workspace");
        assert!(
            has_class(main, "hidden") && !has_class(main, "sm:flex"),
            "{main}"
        );
        let dock = tag(&h, "files-aside");
        assert!(
            has_class(dock, "flex-1") && !has_class(dock, "sm:w-[var(--files-w)]"),
            "{dock}"
        );
        assert!(
            !h.contains("files-resizer"),
            "no edge to drag while maximised"
        );
        assert!(h.contains("data-role=\"title-bar\"") && h.contains("data-role=\"nav-workflow\""));
        assert!(
            h.contains("data-role=\"canvas-stub\""),
            "the page is hidden, not dropped"
        );

        // A drag: left widens, right narrows, within 280 and the left bar.
        assert_eq!(dragged_width(1000.0, 400, 900.0), 500);
        assert_eq!(dragged_width(1000.0, 400, 1100.0), 300);
        assert_eq!(dragged_width(1000.0, 400, 1390.0), 280);
        assert_eq!(
            dragged_width(1000.0, 400, 0.0),
            1344,
            "up to the folded left bar"
        );
    }

    fn columns(files_open: bool, panel_open: bool) -> String {
        dioxus_ssr::render_element(rsx! {
            Shell { theme: Theme::Dark, files_open, panel_open,
                files: rsx! { div { "data-role": "files-stub" } },
                panel: rsx! { div { "data-role": "panel-stub" } },
                "x"
            }
        })
    }

    #[test]
    fn g19_12_the_panel_is_the_last_column_after_the_files_dock_and_its_edge_resizes() {
        let h = columns(true, true);
        let at = |role: &str| h.find(&format!("data-role=\"{role}\"")).unwrap();
        assert!(at("workspace") < at("files-aside") && at("files-aside") < at("assistant-aside"));
        assert!(at("assistant-resizer") < at("panel-stub"));
        let edge = tag(&h, "assistant-resizer");
        assert!(edge.contains("tabindex=\"0\"") && edge.contains("aria-valuemin=\"320\""));
        assert!(edge.contains("aria-valuenow=\"420\""));
        assert!(tag(&h, "assistant-aside").contains("--panel-w:420px"));
        assert!(!columns(true, false).contains("assistant-aside"));
        assert!(!columns(true, false).contains("panel-stub"));

        assert_eq!(keyed_width(&Key::ArrowLeft, 420, 320), Some(436));
        assert_eq!(keyed_width(&Key::ArrowRight, 330, 320), Some(320));
        assert_eq!(keyed_width(&Key::Enter, 330, 320), None);
        // The panel is at the window's right edge; the dock's right edge is the panel's left.
        assert_eq!(dragged_to(1020.0, 420, 920.0, 320), 520);
        assert_eq!(dragged_to(1020.0, 420, 1400.0, 320), 320);
        assert_eq!(dragged_width(660.0, 360, 560.0), 460);
    }

    #[test]
    fn g19_13_under_640_px_the_panel_takes_the_place_of_the_page_and_the_dock() {
        let h = columns(true, true);
        assert!(
            has_class(tag(&h, "workspace"), "hidden") && has_class(tag(&h, "workspace"), "sm:flex")
        );
        let dock = tag(&h, "files-aside");
        assert!(
            dock.contains("data-under=\"panel\"")
                && has_class(dock, "max-sm:data-[under=panel]:hidden")
        );
        assert!(nav_of(&h).contains("data-under=\"panel\""));
        let panel = tag(&h, "assistant-aside");
        assert!(has_class(panel, "flex-1") && has_class(panel, "sm:w-[var(--panel-w)]"));
        assert!(has_class(panel, "min-w-0"), "no minimum under 640 px");
        let closed = columns(false, false);
        assert!(!closed.contains("data-under=\"panel\""));
        assert!(!has_class(tag(&closed, "workspace"), "hidden"));
    }
}
