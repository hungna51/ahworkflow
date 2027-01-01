//! The Settings page: page bar on the left, the chosen page on the right.
//! Every change is written at once (no Save button) and has its own Undo.

use std::io;
use std::sync::Arc;

use ahw_core::ai::models::Models;
use ahw_core::context::Context;
use ahw_core::format::{DateFormat, Display, fmt_datetime};
use ahw_core::plugin::PluginInfo;
use ahw_core::plugins::PluginManager;
use ahw_core::settings::{Settings, SettingsStore, Theme};
use dioxus::prelude::*;

use crate::accent_picker::AccentPicker;
use crate::actions_page::ActionsPage;
use crate::models_page::{ModelAction, ModelsController, ModelsPage, ModelsView, REVEAL};
use crate::plugins_page::{self, PluginSettingsPage, PluginsPage, Rev};
use crate::settings_ui::{
    FIELD, Hit, Line, Part, Place, Saved, SavedBar, find, named, say, show_row,
};
use crate::strings::t;

/// The accent palette: (name stored in `settings.json`, colour on dark, colour on light).
/// Green, yellow and red stay for statuses (DESIGN.md).
pub const ACCENTS: [(&str, &str, &str); 5] = [
    ("blue", "#7aaaff", "#1d4ed8"),
    ("teal", "#5eead4", "#0f766e"),
    ("indigo", "#a5b4fc", "#4338ca"),
    ("purple", "#d8b4fe", "#7e22ce"),
    ("pink", "#f9a8d4", "#be185d"),
];

/// `#rrggbb` (the `#` may be left out, any case) as bytes.
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let h = text.trim().trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([b(0)?, b(2)?, b(4)?])
}

pub fn hex_of([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// A palette name or a free `#rrggbb` colour.
pub fn accent_ok(name: &str) -> bool {
    ACCENTS.iter().any(|(n, ..)| *n == name) || (name.starts_with('#') && parse_hex(name).is_some())
}

/// The colour `accent` shows as on `theme`; blue for anything unknown.
pub fn accent_rgb(theme: Theme, accent: &str) -> [u8; 3] {
    let named = ACCENTS
        .iter()
        .find(|(n, ..)| *n == accent)
        .or(Some(&ACCENTS[0]));
    parse_hex(accent)
        .filter(|_| accent.starts_with('#'))
        .or_else(|| named.and_then(|(_, d, l)| parse_hex(if theme == Theme::Dark { d } else { l })))
        .unwrap_or([0x7a, 0xaa, 0xff])
}

/// Inline style setting `--accent-c` for `accent`; empty for a name outside
/// the palette, so the stylesheet's default (blue) stays.
pub fn accent_style(theme: Theme, accent: &str) -> String {
    if accent.starts_with('#') {
        return parse_hex(accent).map_or_else(String::new, |c| {
            format!(
                "--accent-c: {}; --accent-fg: {}",
                hex_of(c),
                crate::accent_picker::fg_on(c)
            )
        });
    }
    ACCENTS
        .iter()
        .find(|(n, ..)| *n == accent)
        .map(|(_, dark, light)| {
            let c = if theme == Theme::Dark { dark } else { light };
            format!("--accent-c: {c}")
        })
        .unwrap_or_default()
}

/// `+HH:MM` or `-HH:MM` as minutes from UTC, from -12:00 to +14:00.
pub fn parse_offset(text: &str) -> Option<i32> {
    let text = text.trim();
    let sign = match text.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let (h, m) = text[1..].split_once(':')?;
    let digits = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(h) || !digits(m) {
        return None;
    }
    let (h, m): (i32, i32) = (h.parse().ok()?, m.parse().ok()?);
    let min = sign * (h * 60 + m);
    (m < 60 && offset_ok(min)).then_some(min)
}

pub fn offset_ok(min: i32) -> bool {
    (-12 * 60..=14 * 60).contains(&min)
}

/// `+HH:MM` for a fixed offset (what the manual box shows).
fn offset_text(min: i32) -> String {
    let a = min.abs();
    format!(
        "{}{:02}:{:02}",
        if min < 0 { '-' } else { '+' },
        a / 60,
        a % 60
    )
}

pub(crate) fn accent_label(name: &str) -> &'static str {
    match name {
        "teal" => t("accent.teal"),
        "indigo" => t("accent.indigo"),
        "purple" => t("accent.purple"),
        "pink" => t("accent.pink"),
        _ => t("accent.blue"),
    }
}

/// The Settings page's undo: the settings before each change, newest last.
/// Lives in memory only, like the workflow undo.
#[derive(Default)]
pub struct History(Vec<Settings>);

/// `base` with the fields the Settings page edits taken from `from`.
/// Window size and open tabs belong to the main window and are kept.
fn with_appearance(mut base: Settings, from: &Settings) -> Settings {
    base.theme = from.theme;
    base.accent.clone_from(&from.accent);
    base.utc_offset_min = from.utc_offset_min;
    base.date_format = from.date_format;
    base.auto_check_updates = from.auto_check_updates;
    base.keepwarm_max = from.keepwarm_max;
    base
}

impl History {
    /// Writes what the page edits of `next` now and remembers the old ones.
    /// An accent outside [`ACCENTS`] is refused and nothing is written.
    pub fn change(&mut self, store: &SettingsStore, next: &Settings) -> io::Result<()> {
        if next.utc_offset_min.is_some_and(|m| !offset_ok(m)) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "time zone offset must be from -12:00 to +14:00",
            ));
        }
        if !accent_ok(&next.accent) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("accent {:?} is not in the palette", next.accent),
            ));
        }
        let old = store.get();
        let new = with_appearance(old.clone(), next);
        if new != old {
            store.save(new)?;
            self.0.push(old);
        }
        Ok(())
    }

    /// Writes back the values from before the last change. Nothing to undo is not an error.
    pub fn undo(&mut self, store: &SettingsStore) -> io::Result<()> {
        let Some(prev) = self.0.pop() else {
            return Ok(());
        };
        let result = store.save(with_appearance(store.get(), &prev));
        if result.is_err() {
            self.0.push(prev);
        }
        result
    }

    #[cfg(test)]
    pub fn can_undo(&self) -> bool {
        !self.0.is_empty()
    }
}

/// One change of the settings of the app.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edit {
    Theme(Theme),
    Accent(&'static str),
    /// A free colour from the picker, stored as `#rrggbb`.
    Custom([u8; 3]),
    /// A fixed UTC offset in minutes; `None` follows the machine.
    Offset(Option<i32>),
    DateFmt(DateFormat),
    AutoUpdate(bool),
    /// Most conversations kept warm at once (G12 item 35); at least 1.
    KeepwarmMax(u32),
}

impl Edit {
    fn apply(self, s: &mut Settings) {
        match self {
            Edit::Theme(th) => s.theme = th,
            Edit::Accent(name) => s.accent = name.to_owned(),
            Edit::Custom(c) => s.accent = hex_of(c),
            Edit::Offset(m) => s.utc_offset_min = m,
            Edit::DateFmt(f) => s.date_format = f,
            Edit::AutoUpdate(on) => s.auto_check_updates = on,
            Edit::KeepwarmMax(n) => s.keepwarm_max = n,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    General,
    Storage,
    Actions,
    Assistant,
    Models,
    Skills,
    /// The companies and their stores (G30).
    Companies,
    Orders,
    /// The user's phones and tablets (G33).
    Phone,
    /// The installed plugins; a page per plugin that has settings follows it in the menu.
    Plugins,
}

/// The menu: each group and its pages, in order. A new page goes here and in [`Page::id`],
/// `label`, `page_icon` and the `match` of [`SettingsFrame`].
pub const GROUPS: [(&str, &[Page]); 4] = [
    (
        "settings.group_app",
        &[Page::General, Page::Storage, Page::Actions, Page::Phone],
    ),
    (
        "settings.group_ai",
        &[Page::Assistant, Page::Models, Page::Skills],
    ),
    ("settings.group_orders", &[Page::Companies, Page::Orders]),
    ("settings.group_plugins", &[Page::Plugins]),
];

impl Page {
    pub fn all() -> impl Iterator<Item = Page> {
        GROUPS.iter().flat_map(|(_, pages)| pages.iter().copied())
    }

    /// The page called `id`; the names from before G29 open the page that took their rows.
    pub fn of(id: &str) -> Option<Self> {
        match id {
            "appearance" | "language" | "update" => Some(Page::General),
            "files" => Some(Page::Storage),
            _ => Page::all().find(|p| p.id() == id),
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Page::General => "general",
            Page::Storage => "storage",
            Page::Actions => "actions",
            Page::Assistant => "assistant",
            Page::Models => "models",
            Page::Skills => "skills",
            Page::Companies => "companies",
            Page::Orders => "orders",
            Page::Phone => "phone",
            Page::Plugins => "plugins",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Page::General => t("settings.general"),
            Page::Storage => t("settings.storage"),
            Page::Actions => t("settings.actions"),
            Page::Assistant => t("settings.assistant"),
            Page::Models => t("settings.models"),
            Page::Skills => t("settings.skills"),
            Page::Companies => t("companies.title"),
            Page::Orders => t("settings.orders"),
            Page::Phone => t("phone.title"),
            Page::Plugins => t("settings.plugins"),
        }
    }
}

/// Whether the Models page holds changes that are not saved.
#[derive(Clone, Copy)]
pub struct ModelsDraft(pub Signal<bool>);

/// The Settings modal content: page bar on the left, the chosen page on the right.
/// Every change is written at once (no Save button). `page` and `plugin` live in the
/// parent window so reopening Settings restores the last visited page during the session.
#[component]
pub fn SettingsView(
    settings: Settings,
    mut page: Signal<Page>,
    mut plugin: Signal<Option<String>>,
    /// In a narrow window: the page shows instead of the menu.
    mut inside: Signal<bool>,
    on_close: EventHandler<()>,
) -> Element {
    let store = use_context::<Arc<SettingsStore>>();
    let mut history = use_signal(History::default);
    let ctx = try_use_context::<Context>().unwrap_or_default();
    let manager = try_use_context::<Arc<PluginManager>>();
    // Reading the signal here makes this page draw again when plugins are installed or removed.
    let rev = try_use_context::<Rev>();
    let _ = rev.map(|r| (r.0)());
    let saved = use_context_provider(|| Saved(Signal::new(None)));
    let plugin_pages = manager
        .as_ref()
        .map_or_else(Vec::new, |m| plugins_page::settings_pages(m));
    let picked = plugin().filter(|id| plugin_pages.iter().any(|(p, _)| p == id));
    let active_page = if page() == Page::Plugins && plugin().is_some() && picked.is_none() {
        Page::Plugins
    } else {
        page()
    };
    let mut models = use_signal(|| {
        let data = crate::data_dir();
        ModelsController::new(
            Models::open(data.join("models.json")),
            data.join("workflows"),
            ctx,
        )
    });
    let draft = try_use_context::<ModelsDraft>();
    use_effect(move || {
        // The form that adds one is written in too.
        let dirty = {
            let page = models.read();
            page.view.dirty() || page.view.add_open
        };
        if let Some(ModelsDraft(mut draft)) = draft
            && *draft.peek() != dirty
        {
            draft.set(dirty);
        }
    });
    use_drop(move || {
        inside.set(false);
        if let Some(ModelsDraft(mut draft)) = draft {
            draft.set(false);
        }
    });
    // The assistant changed the list; what is being typed stays.
    use_effect(move || {
        if rev.is_some_and(|r| (r.0)() > 0) {
            models.write().refresh();
        }
    });
    let mut cli_scanned = use_signal(|| false);
    use_effect(move || {
        if page() == Page::Models && !*cli_scanned.peek() {
            cli_scanned.set(true);
            spawn(async move {
                let clis = tokio::task::spawn_blocking(ahw_core::ai::provider::scan_local_clis)
                    .await
                    .ok();
                if let Some(clis) = clis {
                    models.write().finish_cli_scan(clis);
                }
            });
        }
    });
    let changer = store.clone();
    rsx! {
        SettingsFrame {
            settings,
            page: active_page,
            plugin_pages,
            plugin: picked,
            infos: manager.as_ref().map_or_else(Vec::new, |m| {
                let mut all = m.infos();
                for i in &mut all {
                    i.settings = ahw_core::cong_ty::own_settings(&crate::data_dir(), &i.settings);
                }
                all.retain(|i| !i.settings.is_empty());
                all
            }),
            orders_on: ahw_core::donai::settings::Settings::load(&crate::data_dir()).auto,
            inside: inside(),
            on_back: move |()| inside.set(false),
            on_plugin: move |id: String| {
                inside.set(true);
                models.write().act(ModelAction::HideKey);
                plugin.set(Some(id));
                page.set(Page::Plugins);
            },
            models: models.read().view.clone(),
            on_model: move |action: ModelAction| match action {
                // A test may wait on the network, so it runs on a thread of its own.
                ModelAction::Test(id) => {
                    let job = models.read().test_job(&id);
                    if let Some(job) = job {
                        let job_id = job.id.clone();
                        models.write().view.testing = Some(id);
                        spawn(async move {
                            let done = tokio::task::spawn_blocking(move || job.run()).await;
                            let result = match done {
                                Ok(r) => r,
                                Err(e) => ahw_core::ai::models::ConnectResult::Failed(e.to_string()),
                            };
                            models.write().finish_test(&job_id, result);
                        });
                    }
                }
                ModelAction::FetchModels => {
                    let job = models.read().fetch_job();
                    if let Some(job) = job {
                        models.write().view.fetching = true;
                        models.write().view.error = None;
                        spawn(async move {
                            let done = tokio::task::spawn_blocking(move || job.run()).await;
                            finish_fetch_join(&mut models.write(), done.map_err(|e| e.to_string()));
                        });
                    }
                }
                ModelAction::ScanLocalClis => {
                    spawn(async move {
                        if let Ok(clis) =
                            tokio::task::spawn_blocking(ahw_core::ai::provider::scan_local_clis)
                                .await
                        {
                            models.write().finish_cli_scan(clis);
                        }
                    });
                }
                // A shown key covers itself again; `tick` ignores a timer a newer reveal outlived.
                ModelAction::ConfirmReveal => {
                    models.write().act(ModelAction::ConfirmReveal);
                    spawn(async move {
                        let _ = tokio::task::spawn_blocking(|| std::thread::sleep(REVEAL)).await;
                        models.write().tick(std::time::Instant::now());
                    });
                }
                other => {
                    let wrote = models.write().act_now(other);
                    if let Some(before) = wrote {
                        say(Some(saved), t("settings.saved"), Some(std::rc::Rc::new(move || {
                            models.write_unchecked().take_back(&before)
                        })));
                    }
                }
            },
            on_select: move |p| {
                inside.set(true);
                models.write().act(ModelAction::HideKey);
                if p == Page::Models {
                    models.write().refresh();
                }
                plugin.set(None);
                page.set(p);
            },
            on_change: move |edit: Edit| {
                let before = changer.get();
                let mut next = before.clone();
                edit.apply(&mut next);
                let done = history.write().change(&changer, &next);
                match done {
                    Ok(()) if changer.get() == before => {}
                    Ok(()) => {
                        let store = changer.clone();
                        say(Some(saved), t("settings.saved"), Some(std::rc::Rc::new(move || {
                            history.write_unchecked().undo(&store).map_err(|e| e.to_string())
                        })));
                    }
                    Err(e) => say(Some(saved), format!("{}: {e}", t("asp.error")), None),
                }
            },
            on_close,
        }
    }
}

/// Finishes a background `FetchJob`, clearing `fetching` even when the worker task panicked.
fn finish_fetch_join(
    ctl: &mut ModelsController,
    done: Result<Result<Vec<String>, String>, String>,
) {
    let result = match done {
        Ok(r) => r,
        Err(err) => Err(format!("{}: {err}", t("models.fetch_panicked"))),
    };
    ctl.finish_fetch(result);
}

/// Ctrl+F goes to the search box while Settings is open.
const FIND_KEYS_JS: &str = r#"if (!window.ahwFindKeys) {
  window.ahwFindKeys = true;
  window.addEventListener('keydown', e => {
    const box = document.getElementById('cd-find');
    if (!box) return;
    if (e.ctrlKey && e.key.toLowerCase() === 'f') { e.preventDefault(); box.focus(); box.select(); }
  }, true);
}"#;

/// Thin 16x16 line icon matching the main shell navigation (`currentColor` follows the theme).
fn nav_icon(paths: Element) -> Element {
    rsx! {
        svg {
            class: "shrink-0",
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

fn page_icon(page: Page) -> Element {
    match page {
        Page::General => nav_icon(crate::shell::gear()),
        Page::Storage => nav_icon(rsx! {
            ellipse { cx: "12", cy: "5", rx: "9", ry: "3" }
            path { d: "M3 5v14a9 3 0 0 0 18 0V5" }
            path { d: "M3 12a9 3 0 0 0 18 0" }
        }),
        Page::Actions => nav_icon(rsx! {
            path { d: "M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" }
            path { d: "M3 3v5h5" }
            path { d: "M12 7v5l4 2" }
        }),
        Page::Companies => nav_icon(rsx! {
            path { d: "m12 2 10 5-10 5L2 7zM2 12l10 5 10-5M2 17l10 5 10-5" }
        }),
        Page::Assistant => nav_icon(rsx! {
            path { d: "M12 8V4H8" }
            rect { width: "16", height: "12", x: "4", y: "8", rx: "2" }
            path { d: "M2 14h2M20 14h2M15 13v2M9 13v2" }
        }),
        Page::Models => nav_icon(rsx! {
            rect { x: "4", y: "4", width: "16", height: "16", rx: "2" }
            rect { x: "9", y: "9", width: "6", height: "6" }
            path { d: "M15 2v2M15 20v2M2 15h2M2 9h2M20 15h2M20 9h2M9 2v2M9 20v2" }
        }),
        Page::Skills => nav_icon(rsx! {
            path { d: "M14.7 6.3a4 4 0 0 0-5.4 5.4L3 18l3 3 6.3-6.3a4 4 0 0 0 5.4-5.4L15 12l-3-3z" }
        }),
        Page::Orders => nav_icon(rsx! {
            path { d: "M22 12h-6l-2 3h-4l-2-3H2" }
            path { d: "M5.5 5.1 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.5-6.9A2 2 0 0 0 16.8 4H7.2a2 2 0 0 0-1.7 1.1z" }
        }),
        Page::Phone => nav_icon(rsx! {
            rect { x: "7", y: "2", width: "10", height: "20", rx: "2" }
            path { d: "M11 18h2" }
        }),
        Page::Plugins => nav_icon(rsx! {
            path { d: "m7.5 4.27 9 5.15" }
            path { d: "M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z" }
            path { d: "m3.3 7 8.7 5 8.7-5" }
            path { d: "M12 22V12" }
        }),
    }
}

fn plugin_setting_icon() -> Element {
    nav_icon(rsx! {
        path { d: "M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M2 14h4M10 8h4M18 16h4" }
    })
}

#[component]
pub fn SettingsFrame(
    settings: Settings,
    page: Page,
    on_select: EventHandler<Page>,
    on_change: EventHandler<Edit>,
    on_close: EventHandler<()>,
    #[props(default)] models: ModelsView,
    #[props(default)] on_model: EventHandler<ModelAction>,
    /// `(id, title)` of every plugin with settings: a page each, after the Plugin page.
    #[props(default)]
    plugin_pages: Vec<(String, String)>,
    /// The plugin whose page shows (then `page` is `Page::Plugins`).
    #[props(default)]
    plugin: Option<String>,
    #[props(default)] on_plugin: EventHandler<String>,
    /// The state "Tự nhận đơn" says beside its name in the menu.
    #[props(default)]
    orders_on: bool,
    /// Under 700px the menu and the page take turns.
    #[props(default)]
    inside: bool,
    #[props(default)] on_back: EventHandler<()>,
    /// The plugins whose settings the search looks in.
    #[props(default)]
    infos: Vec<PluginInfo>,
) -> Element {
    let mut looking = use_signal(String::new);
    let word = looking.read().trim().to_owned();
    let hits = find(&word, &infos);
    let searching = !word.is_empty();
    let go = move |hit: Hit| {
        looking.set(String::new());
        match hit.place {
            Place::Page(p) => on_select.call(p),
            Place::Plugin(id) => on_plugin.call(id),
        }
        show_row(&hit.row);
    };
    let results = move |hits: Vec<Hit>| {
        rsx! {
            section { "data-role": "settings-hits",
                h2 { {t("settings.hits_for").replace("{word}", &looking.read())} }
                if hits.is_empty() {
                    p { class: "cd-note", {t("settings.no_hit")} }
                }
                for (i, hit) in hits.into_iter().enumerate() {
                    button {
                        key: "{i}",
                        class: "cd-hit",
                        r#type: "button",
                        "data-role": "settings-hit",
                        "data-hit": "{hit.row}",
                        onclick: {
                            let hit = hit.clone();
                            let mut go = go;
                            move |_| go(hit.clone())
                        },
                        b { {hit.name.as_str()} }
                        p { class: "cd-note", {hit.on.as_str()} }
                    }
                }
            }
        }
    };
    let heading = match &plugin {
        Some(id) => (plugin_pages.iter())
            .find(|(p, _)| p == id)
            .map_or_else(|| id.clone(), |(_, t)| t.clone()),
        None => page.label().to_owned(),
    };
    let heading = if searching {
        t("settings.hits").to_owned()
    } else {
        heading
    };
    let content = match page {
        _ if searching => results(hits.clone()),
        Page::General => rsx! {
            Part { title: t("settings.appearance"), pair: true,
                AppearancePage { settings: settings.clone(), on_change }
            }
            Part { title: t("settings.language"),
                LanguagePage { settings: settings.clone(), on_change }
            }
            Part { title: t("update.version"),
                crate::update::UpdatePage { settings, on_change }
            }
        },
        Page::Storage => rsx! {
            crate::storage_page::StoragePage { settings: settings.clone() }
            crate::files_open::FilesSettingsPage { settings }
        },
        Page::Actions => rsx! { ActionsPage {} },
        Page::Assistant => rsx! { crate::assistant_page::AssistantPage { settings, on_change } },
        Page::Models => rsx! { ModelsPage { view: models, on_action: on_model } },
        Page::Skills => rsx! { crate::assistant_page::SkillsPage {} },
        Page::Companies => rsx! { crate::companies_page::CompaniesPage {} },
        Page::Orders => rsx! { crate::donai_settings::DonaiSettings {} },
        Page::Phone => rsx! { crate::phone::page::PhonePage {} },
        Page::Plugins => match &plugin {
            Some(id) => rsx! { PluginSettingsPage { key: "{id}", id: id.clone() } },
            None => rsx! {
                PluginsPage {
                    pages: plugin_pages.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>(),
                    on_page: on_plugin,
                }
            },
        },
    };
    rsx! {
        div {
            class: match (inside, searching) {
                (true, _) => "cd cd-in",
                (_, true) => "cd cd-looking",
                _ => "cd",
            },
            "data-role": "settings",
            onmounted: move |_| {
                document::eval(FIND_KEYS_JS);
            },
            // Over the menu and the page, outside of what scrolls. Under 700px it goes back to the
            // menu and names the page.
            header { class: "cd-bar", "data-role": "settings-bar",
                button {
                    class: "cd-back",
                    r#type: "button",
                    "aria-label": t("settings.to_menu"),
                    "data-role": "settings-to-menu",
                    onclick: move |_| on_back.call(()),
                    {nav_icon(rsx! { path { d: "m15 18-6-6 6-6" } })}
                }
                h1 {
                    span { class: "cd-all", {t("settings.title")} }
                    span { class: "cd-here", {heading.as_str()} }
                }
                button {
                    class: "cd-x",
                    r#type: "button",
                    "aria-label": t("settings.close"),
                    title: t("settings.close_esc"),
                    "data-role": "settings-close",
                    onclick: move |_| on_close.call(()),
                    {nav_icon(rsx! { path { d: "M18 6 6 18M6 6l12 12" } })}
                }
            }
            div { class: "cd-under",
                nav { class: "cd-nav", "aria-label": t("settings.pages"),
                    div { class: "cd-search",
                        {nav_icon(rsx! {
                            circle { cx: "11", cy: "11", r: "7" }
                            path { d: "m20 20-4-4" }
                        })}
                        input {
                            id: "cd-find",
                            class: format!("{FIELD} cd-find"),
                            r#type: "search",
                            placeholder: t("settings.find_hint"),
                            "aria-label": t("settings.find"),
                            "data-role": "settings-find",
                            value: "{looking}",
                            oninput: move |e| looking.set(e.value()),
                        }
                    }
                    // A narrow window has no room for the page beside it: what was found takes the
                    // place of the menu.
                    if searching {
                        div { class: "cd-only-narrow", {results(hits.clone())} }
                    }
                    // A thin line parts the groups; their names are for a screen reader.
                    for (group, pages) in GROUPS {
                        ul { key: "{group}", "aria-label": t(group),
                            for p in pages.iter().copied() {
                                li { key: "{p.id()}",
                                    button {
                                        class: "cd-item",
                                        r#type: "button",
                                        "aria-current": (p == page && plugin.is_none() && !searching).then_some("page"),
                                        "data-role": "settings-nav",
                                        "data-page": p.id(),
                                        onclick: move |_| {
                                            looking.set(String::new());
                                            on_select.call(p);
                                        },
                                        {page_icon(p)}
                                        span { {p.label()} }
                                        if p == Page::Orders {
                                            small { if orders_on { {t("settings.on")} } else { {t("settings.off")} } }
                                        }
                                    }
                                }
                            }
                            if pages.contains(&Page::Plugins) {
                                for (id, title) in plugin_pages.clone() {
                                    li { key: "plugin-{id}",
                                        button {
                                            class: "cd-item",
                                            r#type: "button",
                                            "aria-current": (plugin.as_deref() == Some(id.as_str()) && !searching).then_some("page"),
                                            "data-role": "settings-nav-plugin",
                                            onclick: move |_| {
                                                looking.set(String::new());
                                                on_plugin.call(id.clone());
                                            },
                                            {plugin_setting_icon()}
                                            span { "{title}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                main { class: "cd-main", "aria-label": "{heading}", "data-role": "settings-page-{page.id()}",
                    // Keyed, so another page starts at its top.
                    for at in [format!("{}-{heading}", page.id())] {
                        div { key: "{at}", class: "cd-scroll", "data-role": "settings-scroll",
                            div { class: "cd-col", {content.clone()} }
                        }
                    }
                }
            }
            SavedBar {}
        }
    }
}

#[component]
fn AppearancePage(settings: Settings, on_change: EventHandler<Edit>) -> Element {
    // The button that shows as pressed leads the settings until the switch has finished.
    let mut chosen = use_signal(|| None::<Theme>);
    let current = chosen().unwrap_or(settings.theme);
    let btn = "group flex h-10 w-10 items-center justify-center rounded-full text-[var(--text-muted)] hover:text-[var(--text)] aria-pressed:bg-[var(--accent-c)] aria-pressed:text-[var(--accent-fg)]";
    rsx! {
        Line { id: "theme", name: t("settings.theme"),
            div { role: "group", "aria-labelledby": named("theme"), "data-role": "theme", class: "inline-flex gap-1 rounded-full border border-[var(--border-c)] bg-[var(--surface)] p-1",
                for (th, role, label) in [(Theme::Dark, "theme-dark", t("theme.dark")), (Theme::Light, "theme-light", t("theme.light"))] {
                    button {
                        key: "{role}",
                        class: btn,
                        r#type: "button",
                        title: label,
                        "aria-label": label,
                        "aria-pressed": if current == th { "true" } else { "false" },
                        "data-role": role,
                        onclick: move |e| {
                            let at = e.client_coordinates();
                            let Some(js) = switch_script(current, th, at.x, at.y) else {
                                return;
                            };
                            chosen.set(Some(th));
                            spawn(async move {
                                // The page animates the reveal itself; the setting is written once it
                                // is over (or after a limit, for a window the webview does not draw).
                                let run = document::eval(&js).join::<bool>();
                                let _ = tokio::time::timeout(SWITCH_LIMIT, run).await;
                                on_change.call(Edit::Theme(th));
                                chosen.set(None);
                            });
                        },
                        ThemeIcon { dark: th == Theme::Dark }
                    }
                }
            }
        }
        Line { id: "accent", name: t("settings.accent"),
            AccentPicker { accent: settings.accent.clone(), theme: settings.theme, on_change }
        }
    }
}

/// The longest a theme switch may take before the setting is written anyway.
const SWITCH_LIMIT: std::time::Duration = std::time::Duration::from_millis(1500);

/// The script that switches the theme class with a reveal of the new theme growing from the
/// press point (the View Transitions API of the webview), so the whole page stays visible.
/// Reduced motion, or a webview without the API, switches at once. `None` when `to` is already on.
pub fn switch_script(from: Theme, to: Theme, x: f64, y: f64) -> Option<String> {
    let class = |t| match t {
        Theme::Dark => "theme-dark",
        Theme::Light => "theme-light",
    };
    (from != to).then(|| {
        format!(
            r#"const root = document.querySelector('.theme-dark, .theme-light');
const flip = () => {{ root.classList.remove('{from}'); root.classList.add('{to}'); }};
if (!root || !document.startViewTransition || matchMedia('(prefers-reduced-motion: reduce)').matches) {{ flip(); return false; }}
if (!document.getElementById('ahw-vt')) {{
  const s = document.createElement('style');
  s.id = 'ahw-vt';
  s.textContent = '::view-transition-old(root), ::view-transition-new(root) {{ animation: none; mix-blend-mode: normal; }}';
  document.head.appendChild(s);
}}
const t = document.startViewTransition(flip);
await t.ready;
const r = Math.hypot(Math.max({x}, innerWidth - {x}), Math.max({y}, innerHeight - {y}));
document.documentElement.animate(
  {{ clipPath: ['circle(0px at {x}px {y}px)', 'circle(' + r + 'px at {x}px {y}px)'] }},
  {{ duration: 520, easing: 'ease-in', pseudoElement: '::view-transition-new(root)' }});
await t.finished;
return true;"#,
            from = class(from),
            to = class(to),
        )
    })
}

/// A moon (dark) or a sun (light), drawn with the text colour.
#[component]
fn ThemeIcon(dark: bool) -> Element {
    rsx! {
        svg {
            class: "transition-transform duration-500 ease-out rotate-[-360deg] scale-75 group-aria-pressed:rotate-0 group-aria-pressed:scale-100",
            width: "20",
            height: "20",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            if dark {
                path { d: "M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z" }
            } else {
                circle { cx: "12", cy: "12", r: "4" }
                path { d: "M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" }
            }
        }
    }
}

/// Time zone and date order. Changes are written at once and every clock follows.
#[component]
fn LanguagePage(settings: Settings, on_change: EventHandler<Edit>) -> Element {
    let fixed = settings.utc_offset_min;
    let mut bad = use_signal(|| false);
    // "Tự nhập" was chosen and no offset typed yet.
    let mut typing = use_signal(|| false);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let shown = fmt_datetime(now, &Display::now(&settings));
    let zone = match fixed {
        _ if typing() => "custom",
        None => "auto",
        Some(0) => "0",
        Some(420) => "420",
        Some(540) => "540",
        Some(_) => "custom",
    };
    rsx! {
        Line { id: "zone", name: t("lang.zone"), note: format!("{}: {shown}", t("lang.now")), stack: true,
            select {
                class: FIELD,
                "aria-labelledby": named("zone"),
                "data-role": "lang-zone",
                onchange: move |e| {
                    typing.set(e.value() == "custom");
                    bad.set(false);
                    match e.value().as_str() {
                        "auto" => on_change.call(Edit::Offset(None)),
                        v => {
                            if let Ok(m) = v.parse() {
                                on_change.call(Edit::Offset(Some(m)));
                            }
                        }
                    }
                },
                for (value, label) in [("auto", t("lang.zone_auto")), ("0", t("lang.zone_utc")), ("420", t("lang.zone_7")), ("540", t("lang.zone_9")), ("custom", t("lang.zone_custom"))] {
                    option { key: "{value}", value, selected: zone == value, {label} }
                }
            }
        }
        if zone == "custom" {
            Line { id: "lang-manual", name: t("lang.manual"), note: t("lang.manual_note"), stack: true,
                error: bad().then(|| t("lang.manual_bad").to_owned()),
                input {
                    class: FIELD,
                    r#type: "text",
                    value: fixed.map(offset_text).unwrap_or_default(),
                    placeholder: "+07:00",
                    "aria-labelledby": named("lang-manual"),
                    "data-role": "lang-manual",
                    "aria-invalid": if bad() { "true" } else { "false" },
                    onchange: move |e| match parse_offset(&e.value()) {
                        Some(m) => {
                            bad.set(false);
                            on_change.call(Edit::Offset(Some(m)));
                        }
                        None => bad.set(true),
                    },
                }
            }
        }
        Line { id: "date", name: t("lang.date"), stack: true,
            select {
                class: FIELD,
                "aria-labelledby": named("date"),
                "data-role": "lang-date",
                onchange: move |e| on_change.call(Edit::DateFmt(if e.value() == "ymd" { DateFormat::Ymd } else { DateFormat::Dmy })),
                option { value: "dmy", selected: settings.date_format == DateFormat::Dmy, {t("lang.date_dmy")} }
                option { value: "ymd", selected: settings.date_format == DateFormat::Ymd, {t("lang.date_ymd")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use ahw_core::settings::load_settings;

    use crate::shell::{Shell, follow_settings};

    // Event handlers can only be built inside a runtime, so the frame renders under a VirtualDom.
    #[component]
    fn Frame(page: Page, settings: Settings) -> Element {
        rsx! {
            SettingsFrame {
                settings,
                page,
                on_select: |_| {},
                on_change: |_| {},
                on_close: |_| {},
            }
        }
    }

    /// The main window frame showing the centered Settings modal, as the app renders it.
    #[component]
    fn InShell(settings: Settings) -> Element {
        rsx! {
            Shell { theme: settings.theme, accent: settings.accent.clone(), settings_open: true,
                settings: rsx! { Frame { page: Page::General, settings } },
                "canvas"
            }
        }
    }

    fn in_shell(settings: Settings) -> String {
        let mut dom = VirtualDom::new_with_props(InShell, InShellProps { settings });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn s03_settings_page_has_a_named_close_button() {
        for page in Page::all() {
            let h = html(page);
            let close = tag(&h, "settings-close");
            assert!(close.starts_with("<button"));
            assert!(close.contains(&format!("aria-label=\"{}\"", t("settings.close"))));
            assert!(!h.contains("settings-back"));
            assert!(!h.contains("settings-undo"));
        }
    }

    #[test]
    fn s07_theme_change_on_the_page_switches_the_frame_data_theme_at_once() {
        let (_dir, store) = store();
        let rx = store.subscribe();
        let mut seen = Vec::new();
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {
                let change = async {
                    let mut history = History::default();
                    for th in [Theme::Light, Theme::Dark, Theme::Light] {
                        history
                            .change(&store, &edited(&store, Edit::Theme(th)))
                            .unwrap();
                    }
                    drop(store);
                };
                tokio::join!(follow_settings(rx, |s| seen.push(s.clone())), change);
            });
        // A watch keeps only the newest value, so the middle steps may be skipped.
        assert_eq!(seen.first().unwrap().theme, Theme::Dark);
        assert_eq!(seen.last().unwrap().theme, Theme::Light);
        for s in seen {
            let h = in_shell(s.clone());
            let name = crate::shell::theme_name(s.theme);
            // The outermost element is the frame, and the page is inside it.
            assert!(h.starts_with(&format!("<div data-theme=\"{name}\"")), "{h}");
            assert!(h.contains("data-role=\"settings-page-general\""));
            assert_eq!(h.matches("data-theme=").count(), 1, "page has no own theme");
        }
    }

    #[test]
    fn s08_there_is_no_separate_settings_window_left() {
        let sources = [
            include_str!("main.rs"),
            include_str!("window.rs"),
            include_str!("settings.rs"),
            include_str!("shell.rs"),
        ];
        // Built from parts so this test does not find itself.
        let gone = [
            ["fn settings", "_app"].concat(),
            ["struct Win", "dows"].concat(),
            ["trait Window", "Host"].concat(),
            ["Window", "Host"].concat(),
            ["settings", "_window()"].concat(),
            ["new", "_window("].concat(),
        ];
        for src in sources {
            for word in &gone {
                assert!(!src.contains(word.as_str()), "{word} is still in the code");
            }
        }
    }

    #[test]
    fn s09_embedded_page_has_no_screen_size_or_pixel_height() {
        for page in Page::all() {
            let h = html(page);
            for bad in ["h-screen", "w-screen", "h-[", "height:"] {
                assert!(!h.contains(bad), "{bad} in the Settings page");
            }
        }
    }

    /// QA v1 on #156: at 375px two fixed bars left no room for the Dark/Light buttons. Since G29
    /// the menu and the page take turns there.
    #[test]
    fn narrow_window_shows_the_menu_or_the_page() {
        for page in Page::all() {
            let h = html(page);
            assert!(
                tag(&h, "settings").contains("class=\"cd\""),
                "the menu first"
            );
            assert!(!h.split(['"', ' ']).any(|c| c == "w-56"), "fixed w-56");
            tag(&h, "settings-to-menu");
        }
    }

    #[test]
    fn e05_the_general_page_has_zone_box_and_manual_box_and_no_language_or_unit() {
        let h = html(Page::General);
        for text in ["Theo máy", "UTC", "UTC+07:00", "UTC+09:00"] {
            assert!(h.contains(&format!(">{text}</option>")), "{text}");
        }
        tag(&h, "lang-date");
        // Nothing to pick a language or a unit with.
        assert_eq!(h.matches("<select").count(), 2, "zone and date order only");
        assert!(
            !h.contains("data-role=\"lang-manual\""),
            "only with Tự nhập"
        );
        let h = render(
            Page::General,
            Settings {
                utc_offset_min: Some(330),
                ..Settings::default()
            },
        );
        assert!(tag(&h, "lang-manual").contains("value=\"+05:30\""));
        assert!(!h.contains("inch") && !h.contains(">mm<"));
    }

    #[test]
    fn e05_manual_offset_takes_plus_14_and_minus_12_and_refuses_the_rest() {
        assert_eq!(parse_offset("+14:00"), Some(840));
        assert_eq!(parse_offset("-12:00"), Some(-720));
        assert_eq!(parse_offset(" +05:30 "), Some(330));
        for bad in [
            "+15:00", "-12:01", "+14:01", "07:00", "+7:00", "+07:60", "abc", "", "+07",
        ] {
            assert_eq!(parse_offset(bad), None, "{bad}");
        }
        let (dir, store) = store();
        let mut history = History::default();
        history
            .change(&store, &edited(&store, Edit::Offset(Some(840))))
            .unwrap();
        assert_eq!(on_disk(&dir).utc_offset_min, Some(840));
        // An offset outside the range is refused and nothing is written.
        assert!(
            history
                .change(&store, &edited(&store, Edit::Offset(Some(900))))
                .is_err()
        );
        assert_eq!(on_disk(&dir).utc_offset_min, Some(840));
        history
            .change(&store, &edited(&store, Edit::DateFmt(DateFormat::Ymd)))
            .unwrap();
        assert_eq!(on_disk(&dir).date_format, DateFormat::Ymd);
        history.undo(&store).unwrap();
        assert_eq!(on_disk(&dir).date_format, DateFormat::Dmy);
    }

    // ---- G6: the "Cập nhật" page (U-01, U-17) ----

    /// The Update page inside the main window shell, as the app draws it.
    #[component]
    fn UpdateInShell(settings: Settings) -> Element {
        rsx! {
            Shell { theme: settings.theme, accent: settings.accent.clone(), settings_open: true,
                settings: rsx! { Frame { page: Page::General, settings } },
                "canvas"
            }
        }
    }

    fn update_in_shell(settings: Settings) -> String {
        let mut dom = VirtualDom::new_with_props(UpdateInShell, UpdateInShellProps { settings });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[component]
    fn UpdateFrame(view: crate::update::UpdateView, settings: Settings) -> Element {
        use_context_provider(|| crate::update::UpdateCtx(Signal::new(view.clone())));
        rsx! { Frame { page: Page::General, settings } }
    }

    fn update_html(view: crate::update::UpdateView, settings: Settings) -> String {
        let mut dom = VirtualDom::new_with_props(UpdateFrame, UpdateFrameProps { view, settings });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn u01_the_page_shows_the_version_the_app_was_built_with() {
        let h = html(Page::General);
        assert!(
            h.contains(&format!(">AHWorkflow {}</div>", env!("CARGO_PKG_VERSION"))),
            "{h}"
        );
        assert!(h.contains(t("update.version")));
        let parts: Vec<_> = env!("CARGO_PKG_VERSION").split('.').collect();
        assert!(parts.len() == 3 && parts.iter().all(|p| p.parse::<u32>().is_ok()));
    }

    #[test]
    fn u17_the_version_part_has_named_controls_in_tab_order() {
        let h = html(Page::General);
        let auto = tag(&h, "update-auto");
        assert!(
            auto.starts_with("<button") && auto.contains("role=\"switch\""),
            "{auto}"
        );
        assert!(
            auto.contains("aria-checked=\"true\""),
            "auto-check is on by default"
        );
        assert!(
            h.contains(t("update.auto")),
            "the switch has a visible name"
        );
        let check = tag(&h, "update-check");
        assert!(check.starts_with("<button"), "{check}");
        assert!(h.contains(&format!(">{}</button>", t("update.check_now"))));
        // Tab order is document order: check, then the switch.
        let at = |role: &str| h.find(&format!("data-role=\"{role}\"")).unwrap();
        assert!(at("update-check") < at("update-auto"));
    }

    #[test]
    fn u17_the_switch_follows_and_changes_auto_check_updates() {
        let off = Settings {
            auto_check_updates: false,
            ..Settings::default()
        };
        let h = update_html(Default::default(), off);
        assert!(tag(&h, "update-auto").contains("aria-checked=\"false\""));
        let mut s = Settings::default();
        Edit::AutoUpdate(false).apply(&mut s);
        assert!(!s.auto_check_updates);
        Edit::AutoUpdate(true).apply(&mut s);
        assert!(s.auto_check_updates);
    }

    #[test]
    fn u17_no_install_button_without_a_newer_version_and_one_with_it() {
        let none = update_html(Default::default(), Settings::default());
        assert!(
            !none.contains("data-role=\"update-install\""),
            "a button with nothing to install"
        );

        let view = crate::update::UpdateView {
            status: "Có bản 0.1.1".into(),
            available: Some("0.1.1".into()),
            downloading: false,
        };
        let h = update_html(view.clone(), Settings::default());
        let b = tag(&h, "update-install");
        assert!(b.starts_with("<button") && !b.contains("disabled"), "{b}");
        assert!(h.contains(&format!(">{}</button>", t("update.install"))));
        assert!(h.contains("Có bản 0.1.1"));

        let busy = update_html(
            crate::update::UpdateView {
                downloading: true,
                ..view
            },
            Settings::default(),
        );
        let b = tag(&busy, "update-install");
        assert!(b.contains("disabled"), "{b}");
        assert!(busy.contains(&format!(">{}</button>", t("update.downloading"))));
    }

    #[test]
    fn u17_both_themes_and_the_narrow_layout() {
        // The theme lives on the shell (like s07), so the page is drawn inside it.
        for theme in [Theme::Dark, Theme::Light] {
            let h = update_in_shell(Settings {
                theme,
                ..Settings::default()
            });
            let name = crate::shell::theme_name(theme);
            assert!(h.starts_with(&format!("<div data-theme=\"{name}\"")), "{h}");
            assert!(h.contains("data-role=\"settings-page-general\""));
            assert_eq!(h.matches("data-theme=").count(), 1, "page has no own theme");
        }
    }

    #[test]
    fn s10_new_strings_are_vietnamese_in_strings_rs() {
        assert_eq!(t("settings.title"), "Cài đặt");
        assert_eq!(t("settings.close"), "Đóng Cài đặt");
    }

    fn render(page: Page, settings: Settings) -> String {
        let props = FrameProps { page, settings };
        let mut dom = VirtualDom::new_with_props(Frame, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn html(page: Page) -> String {
        render(page, Settings::default())
    }

    /// The opening tag of the first element carrying `data-role="<role>"`.
    fn tag<'a>(html: &'a str, role: &str) -> &'a str {
        let at = html
            .find(&format!("data-role=\"{role}\""))
            .unwrap_or_else(|| panic!("no {role}"));
        let start = html[..at].rfind('<').unwrap();
        &html[start..at + html[at..].find('>').unwrap()]
    }

    fn store() -> (tempfile::TempDir, SettingsStore) {
        let dir = tempfile::tempdir().unwrap();
        let (store, err) = SettingsStore::open(dir.path().join("settings.json"));
        assert!(err.is_none());
        (dir, store)
    }

    fn on_disk(dir: &tempfile::TempDir) -> Settings {
        load_settings(&dir.path().join("settings.json")).unwrap()
    }

    fn edited(store: &SettingsStore, edit: Edit) -> Settings {
        let mut next = store.get();
        edit.apply(&mut next);
        next
    }

    #[test]
    fn v35_01_each_change_is_written_at_once_and_there_is_no_save_button() {
        let (dir, store) = store();
        let mut history = History::default();
        for edit in [Edit::Theme(Theme::Light), Edit::Accent("purple")] {
            history.change(&store, &edited(&store, edit)).unwrap();
            assert_eq!(on_disk(&dir), store.get(), "written after {edit:?}");
        }
        let s = on_disk(&dir);
        assert_eq!((s.theme, s.accent.as_str()), (Theme::Light, "purple"));

        let h = html(Page::General);
        for role in ["theme-dark", "theme-light", "accent-blue"] {
            tag(&h, role);
        }
        assert_eq!(h.matches("data-role=\"accent-").count(), ACCENTS.len());
        assert!(!h.contains(">Lưu<"), "no Save button");
        assert!(tag(&h, "theme-dark").contains("aria-pressed=\"true\""));
        assert!(tag(&h, "theme-light").contains("aria-pressed=\"false\""));
    }

    #[test]
    fn v35_02_undo_writes_back_the_previous_values_one_step_at_a_time() {
        let (dir, store) = store();
        let mut history = History::default();
        assert!(!history.can_undo());
        history
            .change(&store, &edited(&store, Edit::Theme(Theme::Light)))
            .unwrap();
        history
            .change(&store, &edited(&store, Edit::Accent("teal")))
            .unwrap();
        // The main window saves its tabs meanwhile; undo must not lose them.
        store
            .save(Settings {
                open_tabs: vec!["a".into()],
                ..store.get()
            })
            .unwrap();

        history.undo(&store).unwrap();
        let s = on_disk(&dir);
        assert_eq!((s.theme, s.accent.as_str()), (Theme::Light, "blue"));
        assert_eq!(s.open_tabs, ["a"]);
        history.undo(&store).unwrap();
        assert_eq!(on_disk(&dir).theme, Theme::Dark);
        assert!(!history.can_undo());
        history.undo(&store).unwrap();

        assert!(!html(Page::General).contains("settings-undo"));
    }

    #[test]
    fn v35_03_main_window_gets_the_new_values_over_watch_at_once() {
        let (_dir, store) = store();
        let rx = store.subscribe();
        let mut seen = Vec::new();
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {
                let change = async {
                    let mut history = History::default();
                    let next = edited(&store, Edit::Theme(Theme::Light));
                    history.change(&store, &next).unwrap();
                    history
                        .change(&store, &edited(&store, Edit::Accent("pink")))
                        .unwrap();
                    drop(store);
                };
                tokio::join!(
                    follow_settings(rx, |s| seen.push((s.theme, s.accent.clone()))),
                    change
                );
            });
        assert_eq!(seen.first().unwrap().0, Theme::Dark);
        let (theme, accent) = seen.last().unwrap().clone();
        assert_eq!((theme, accent.as_str()), (Theme::Light, "pink"));

        let h = dioxus_ssr::render_element(rsx! {
            crate::shell::Shell { theme, accent, "x" }
        });
        assert!(h.contains("data-theme=\"light\""));
        assert!(h.contains("--accent-c: #be185d"));
    }

    #[test]
    fn v35_04_storage_page_shows_the_data_folder_and_open_button_no_path_field() {
        let h = html(Page::Storage);
        assert!(h.contains(&crate::data_dir().display().to_string()));
        assert!(tag(&h, "open-data-dir").starts_with("<button"));
        assert!(h.contains(t("storage.open")));
        // Two boxes: the search of the menu and the extension of a new rule.
        assert!(
            h.matches("<input").count() == 2 && tag(&h, "files-rule-ext").starts_with("<input")
        );
        assert!(!h.contains("<textarea"));
    }

    #[test]
    fn v35_05_accent_takes_only_palette_values() {
        for (name, ..) in ACCENTS {
            assert!(accent_ok(name));
            assert!(accent_style(Theme::Dark, name).starts_with("--accent-c: #"));
        }
        assert!(!accent_ok("neon") && !accent_ok(""));
        assert_eq!(accent_style(Theme::Light, "neon"), "");

        let (dir, store) = store();
        let mut history = History::default();
        let bad = Settings {
            accent: "neon".into(),
            ..store.get()
        };
        let err = history.change(&store, &bad).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(store.get().accent, "blue");
        assert!(
            !dir.path().join("settings.json").exists(),
            "nothing written"
        );
        assert!(!history.can_undo());
    }

    #[test]
    fn g29_2_the_menu_has_four_groups_and_marks_the_page_on_screen() {
        let want = [
            (
                "Ứng dụng",
                vec!["Chung", "Tệp và lưu trữ", "Nhật ký thao tác", "Điện thoại"],
            ),
            ("AI", vec!["Trợ lý", "Model và API", "Skill và công cụ"]),
            ("Kho và đơn hàng", vec!["Các kho", "Tự nhận đơn"]),
            ("Plugin", vec!["Quản lý plugin"]),
        ];
        let got: Vec<_> = (GROUPS.iter())
            .map(|(g, ps)| (t(g), ps.iter().map(|p| p.label()).collect()))
            .collect();
        assert_eq!(got, want);
        for page in Page::all() {
            let h = html(page);
            let nav = &h[h.find("<nav").unwrap()..h.find("</nav>").unwrap()];
            assert!(nav.contains(&format!("aria-label=\"{}\"", t("settings.pages"))));
            assert_eq!(nav.matches("data-role=\"settings-nav\"").count(), 10);
            let mut last = 0;
            for (group, pages) in &want {
                // The name of a group is read aloud, not shown.
                let named = format!("<ul aria-label=\"{group}\"");
                assert!(!nav.contains(&format!("<h2>{group}")), "{group}");
                for text in [named]
                    .into_iter()
                    .chain(pages.iter().map(|p| format!(">{p}<")))
                {
                    let at = last + nav[last..].find(&text).expect(&text);
                    last = at + 1;
                }
            }
            assert_eq!(nav.matches("aria-current=\"page\"").count(), 1);
            assert!(nav.contains(&format!(
                "aria-current=\"page\" data-role=\"settings-nav\" data-page=\"{}\"",
                page.id()
            )));
            // The page is named by the menu, for a screen reader, and in the bar of a narrow window.
            assert!(
                tag(&h, &format!("settings-page-{}", page.id()))
                    .contains(&format!("aria-label=\"{}\"", page.label()))
            );
            assert!(h.contains(&format!(
                "<span class=\"cd-here\">{}</span></h1>",
                page.label()
            )));
        }
    }

    #[test]
    fn g29_2_the_names_from_before_open_the_page_that_has_their_rows() {
        for (old, now) in [
            ("appearance", Page::General),
            ("language", Page::General),
            ("update", Page::General),
            ("files", Page::Storage),
        ] {
            assert_eq!(Page::of(old), Some(now), "{old}");
        }
        for p in Page::all() {
            assert_eq!(Page::of(p.id()), Some(p));
        }
        assert_eq!(Page::of("khong-co"), None);
    }

    #[test]
    fn g29_3_the_gear_marks_general_and_the_orders_page_says_on_or_off() {
        #[component]
        fn Frame(orders_on: bool) -> Element {
            rsx! {
                SettingsFrame { settings: Settings::default(), page: Page::General, orders_on, inside: true,
                    on_select: |_| {}, on_change: |_| {}, on_close: |_| {} }
            }
        }
        for (orders_on, word) in [(true, "Bật"), (false, "Tắt")] {
            let mut dom = VirtualDom::new_with_props(Frame, FrameProps { orders_on });
            dom.rebuild_in_place();
            let h = dioxus_ssr::render(&dom);
            let nav = &h[h.find("<nav").unwrap()..h.find("</nav>").unwrap()];
            assert_eq!(nav.matches("<small").count(), 1);
            assert!(nav.contains(&format!(">{word}</small>")), "{nav}");
            // The first icon is the gear of the left bar.
            assert!(nav[..nav.find("Chung").unwrap()].contains("M12.22 2h-.44"));
            assert!(
                tag(&h, "settings").contains("cd-in"),
                "the page, not the menu"
            );
        }
    }

    #[test]
    fn g29_5_the_search_reads_names_notes_and_pages_without_marks_or_case() {
        let rows =
            |text: &str| -> Vec<String> { find(text, &[]).into_iter().map(|h| h.row).collect() };
        assert_eq!(rows("mui gio"), ["zone"]);
        assert_eq!(rows("MÚI GIỜ"), ["zone"]);
        assert!(rows("thung rac").is_empty() || rows("thung rac").contains(&"retention".into()));
        assert!(
            rows("tu nhan don").contains(&"commands".to_owned()),
            "by the page"
        );
        assert!(rows("").is_empty() && rows("zzz").is_empty());
        // Every row the search knows is on its page, under the id it looks for.
        for (page, row, name, note) in crate::settings_ui::ROWS {
            // "Các kho" draws only with the services of the app: `g30_51` looks for its row.
            if *page != Page::Companies {
                let h = html(*page);
                assert!(h.contains(&format!("id=\"cd-r-{row}\"")), "{row}");
            }
            for key in [name, note].into_iter().filter(|k| !k.is_empty()) {
                assert!(crate::strings::try_t(key).is_some(), "{key}");
            }
        }
    }

    #[test]
    fn g29_4_the_bar_with_x_is_outside_of_what_scrolls() {
        for page in Page::all() {
            let h = html(page);
            let bar = &h[h.find("<header").unwrap()..h.find("</header>").unwrap()];
            assert!(bar.contains("Cài đặt") && bar.contains("data-role=\"settings-close\""));
            assert!(tag(&h, "settings-close").contains("title=\"Đóng Cài đặt (Esc)\""));
            assert!(
                h.find("</header>").unwrap() < h.find("<nav").unwrap(),
                "over the menu too"
            );
            assert_eq!(h.matches("<h1").count(), 1);
        }
        let css = crate::APP_CSS;
        let rule = |name: &str| {
            let at = css.find(&format!("\n{name} {{")).expect(name);
            &css[at..at + css[at..].find('}').unwrap()]
        };
        assert!(rule(".cd-scroll").contains("overflow-y: auto"));
        assert!(rule(".cd-main").contains("min-height: 0"));
        assert!(rule(".cd-bar").contains("height: 44px"));
        assert!(rule(".cd-nav").contains("width: 220px"));
    }

    #[test]
    fn v39_01_every_control_of_every_settings_page_has_a_name() {
        for page in Page::all() {
            crate::a11y::assert_controls_named(&html(page));
        }
    }

    // G4 T14: the "Model và API" page (A-20, A-21).

    use crate::models_page::{ModelAction, ModelsController, ModelsView};
    use ahw_core::ai::models::{ConnectResult, ModelDef, ModelKind, Models, Ping, to_value};
    use ahw_core::command::add_model;
    use ahw_core::context::Context;

    #[component]
    fn ModelsFrame(view: ModelsView) -> Element {
        rsx! {
            SettingsFrame {
                settings: Settings::default(),
                page: Page::Models,
                models: view,
                on_select: |_| {},
                on_change: |_| {},
                on_close: |_| {},
            }
        }
    }

    fn models_html(view: ModelsView) -> String {
        let mut dom = VirtualDom::new_with_props(ModelsFrame, ModelsFrameProps { view });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn model(id: &str, key_env: &str) -> ModelDef {
        ModelDef {
            id: id.to_owned(),
            name: format!("Model {id}"),
            kind: ModelKind::OpenAi,
            model_id: "gpt-x".to_owned(),
            endpoint: "https://api.openai.com/v1".to_owned(),
            key_env: key_env.to_owned(),
            price_in: 2.5,
            price_out: 10.0,
            context_tokens: 128_000,
            max_parallel: 4,
        }
    }

    /// Three models (`m1` is used by blocks `a1` and `b1`), a fake provider that refuses `m2`,
    /// and an environment where only `AHW_UNSET` is missing.
    struct Fixture {
        dir: tempfile::TempDir,
        ctl: ModelsController,
        _ping: ahw_core::context::Registration,
    }

    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let models = Models::open(dir.path().join("models.json"));
        for m in [
            model("m1", "AHW_KEY"),
            model("m2", "AHW_KEY"),
            model("m3", "AHW_UNSET"),
        ] {
            add_model(&models, m).unwrap();
        }
        for (name, blocks) in [
            (
                "wf-a",
                r#"[{"id":"a1","kind":"ai","config":{"model":"m1"}},{"id":"a2","kind":"ai","config":{"model":"m2"}}]"#,
            ),
            (
                "wf-b",
                r#"[{"id":"b1","kind":"ai","config":{"model":"m1"}}]"#,
            ),
        ] {
            let wf = dir.path().join("workflows").join(name);
            std::fs::create_dir_all(&wf).unwrap();
            std::fs::write(
                wf.join("workflow.json"),
                format!(r#"{{"schema_version":1,"blocks":{blocks},"wires":[]}}"#),
            )
            .unwrap();
        }
        let ctx = Context::new();
        let ping: Ping = Arc::new(|m| {
            if m.id == "m2" {
                Err("401 invalid key sk-secret".to_owned())
            } else {
                Ok(())
            }
        });
        let _ping = ctx.provide("ai.ping", ping);
        let ctl = ModelsController::new(models, dir.path().join("workflows"), ctx)
            .with_env(|n| (n != "AHW_UNSET").then(|| "sk-secret".to_owned()));
        Fixture { dir, ctl, _ping }
    }

    #[test]
    fn a20_01_the_page_lists_models_and_shows_provider_key_picker_and_advanced_panel() {
        let mut f = fixture();
        f.ctl.act(ModelAction::ToggleAdd);
        f.ctl.act(ModelAction::Edit("m1".to_owned()));
        // Adding and editing take turns (G29), so the page is drawn once for each.
        let mut h = models_html(f.ctl.view.clone());
        f.ctl.act(ModelAction::ToggleAdd);
        h.push_str(&models_html(f.ctl.view.clone()));
        assert!(h.contains("data-role=\"settings-page-models\""));
        assert_eq!(h.matches("data-role=\"model-card\"").count(), 6);
        for name in ["Model m1", "Model m2", "Model m3"] {
            assert!(h.contains(name), "{name}");
        }
        for role in [
            "provider-select",
            "provider-key-input",
            "key-env-status",
            "key-save",
            "fetch-models",
            "model-picker",
            "catalog-pick",
            "custom-model-input",
            "model-edit-form",
            "model-id-input",
            "model-name-input",
            "model-context",
            "model-max-output",
            "model-price-in",
            "model-price-out",
            "model-parallel",
            "advanced-panel",
            "adv-endpoint",
            "adv-key-env",
            "adv-context",
            "adv-parallel",
        ] {
            assert!(h.contains(&format!("data-role=\"{role}\"")), "{role}");
        }
        let edit_from = &h[h.find("data-role=\"model-edit-form\"").unwrap()..];
        let edit_form = &edit_from[..edit_from.find("data-role=\"model-remove\"").unwrap()];
        // 3 -> 7: G12 adds four number fields to the edit form (PO allowed this change on 16/12/2026).
        assert_eq!(edit_form.matches("type=\"number\"").count(), 7);
        for role in [
            "model-price-cache-read",
            "model-price-cache-write-5m",
            "model-price-cache-write-1h",
            "model-cache-ttl",
        ] {
            assert!(
                edit_form.contains(&format!("data-role=\"{role}\"")),
                "{role}"
            );
        }
        // Only the name of the key variable is on the page, never a key.
        assert!(h.contains("AHW_KEY") && !h.contains("sk-secret"));
        assert!(h.contains("<select") && h.contains("value=\"anthropic\""));
        // A custom provider also offers the kind selector.
        f.ctl
            .act(ModelAction::SelectProvider("custom-openai".into()));
        f.ctl.act(ModelAction::ToggleAdd);
        let h_custom = models_html(f.ctl.view.clone());
        assert!(h_custom.contains("data-role=\"adv-kind\""));
        assert!(h_custom.contains("value=\"openai\"") && h_custom.contains("value=\"cli\""));
    }

    #[test]
    fn fetch_models_clears_fetching_when_worker_panics() {
        let mut f = fixture();
        f.ctl.view.fetching = true;
        finish_fetch_join(&mut f.ctl, Err("task panicked".into()));
        assert!(!f.ctl.view.fetching);
        assert!(f.ctl.view.error.is_some());
    }

    #[test]
    fn a20_02_test_connection_reports_success_a_refusal_and_a_missing_variable() {
        let mut f = fixture();
        for id in ["m1", "m2", "m3"] {
            f.ctl.act(ModelAction::Test(id.to_owned()));
        }
        let h = models_html(f.ctl.view.clone());
        let result = |id: &str| {
            let card = &h[h.find(&format!("data-id=\"{id}\"")).unwrap()..];
            let at = card.find("data-role=\"model-result\"").unwrap();
            let end = card[at..].find("</p>").unwrap();
            card[at..at + end].to_owned()
        };
        assert!(
            result("m1").contains("data-result=\"connected\"")
                && result("m1").contains(t("models.ok"))
        );
        let refused = result("m2");
        assert!(
            refused.contains("data-result=\"failed\"") && refused.contains("401"),
            "{refused}"
        );
        assert!(!h.contains("sk-secret"), "the key never reaches the page");
        let missing = result("m3");
        assert!(
            missing.contains("data-result=\"missing-env\"") && missing.contains("AHW_UNSET"),
            "{missing}"
        );
        assert_eq!(f.ctl.view.results.len(), 3);
        assert!(matches!(f.ctl.view.results[0].1, ConnectResult::Connected));
    }

    #[test]
    fn a20_03_add_edit_and_undo_go_through_the_command_layer() {
        let mut f = fixture();
        let file = f.dir.path().join("models.json");
        let before = std::fs::read(&file).unwrap();
        let count = |f: &Fixture| f.ctl.view.models.len();
        // An empty custom id is refused and nothing is written.
        f.ctl.act(ModelAction::ToggleAdd);
        f.ctl.act(ModelAction::AddCustomModel("   ".into()));
        assert!(f.ctl.view.error.is_some() && count(&f) == 3 && f.ctl.view.add_open);
        assert_eq!(std::fs::read(&file).unwrap(), before);

        // An edited model missing its display name is refused on Apply and nothing is written.
        let mut incomplete = f.ctl.view.models[0].clone();
        incomplete.name = "   ".into();
        f.ctl.act(ModelAction::Update(to_value(&incomplete)));
        f.ctl.act(ModelAction::Apply);
        assert!(f.ctl.view.error.is_some());
        assert_eq!(std::fs::read(&file).unwrap(), before);
        f.ctl.act(ModelAction::Cancel);

        f.ctl.act(ModelAction::AddCustomModel("gpt-x".into()));
        f.ctl.act(ModelAction::Apply);
        assert!(f.ctl.view.error.is_none() && !f.ctl.view.add_open && count(&f) == 4);

        let mut cheaper = f.ctl.view.models[3].clone();
        cheaper.price_in = 0.5;
        f.ctl.act(ModelAction::Update(to_value(&cheaper)));
        f.ctl.act(ModelAction::Apply);
        let on_disk: Vec<ModelDef> =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(on_disk[3], cheaper);

        // Each applied change is one undo step: the update first, then the add.
        f.ctl.undo();
        assert_eq!(f.ctl.view.models[3].price_in, 0.0);
        f.ctl.undo();
        assert_eq!(count(&f), 3);
        assert!(!f.ctl.can_undo());
    }

    #[test]
    fn a21_01_removing_a_used_model_asks_first_and_names_the_blocks() {
        let mut f = fixture();
        f.ctl.act(ModelAction::AskRemove("m1".to_owned()));
        // Nothing is removed yet.
        assert_eq!(f.ctl.view.models.len(), 3);
        let h = models_html(f.ctl.view.clone());
        let ask = &h[h.find("data-role=\"model-confirm\"").unwrap()..];
        assert!(
            ask.contains("wf-a / a1") && ask.contains("wf-b / b1"),
            "{ask}"
        );
        assert!(!ask.contains("a2"), "a block on another model is not named");
        assert!(
            ask.contains("data-role=\"model-ok\"") && ask.contains("data-role=\"model-cancel\"")
        );

        f.ctl.act(ModelAction::ConfirmRemove);
        let ids: Vec<&str> = f.ctl.view.models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["m2", "m3"]);
        // The blocks keep pointing at the gone model: they say "chưa chọn model" when they run.
        let wf =
            std::fs::read_to_string(f.dir.path().join("workflows/wf-a/workflow.json")).unwrap();
        assert!(wf.contains("\"model\":\"m1\""));
        f.ctl.undo();
        assert_eq!(f.ctl.view.models.len(), 3, "the removal can be undone");
    }

    #[test]
    fn a21_02_cancelling_the_question_changes_nothing() {
        let mut f = fixture();
        let file = f.dir.path().join("models.json");
        let before = std::fs::read(&file).unwrap();
        f.ctl.act(ModelAction::AskRemove("m1".to_owned()));
        f.ctl.act(ModelAction::CancelRemove);
        assert!(f.ctl.view.confirm.is_none() && f.ctl.view.models.len() == 3);
        assert_eq!(std::fs::read(&file).unwrap(), before);
        assert!(!f.ctl.can_undo());
        // A model nobody uses still asks, and says no block is affected.
        f.ctl.act(ModelAction::AskRemove("m3".to_owned()));
        assert!(f.ctl.view.confirm.as_ref().unwrap().affected.is_empty());
        assert!(models_html(f.ctl.view.clone()).contains(t("models.confirm_none")));
    }

    #[test]
    fn a20_04_every_control_of_the_models_page_has_a_name() {
        let mut f = fixture();
        f.ctl.act(ModelAction::ToggleAdd);
        f.ctl.act(ModelAction::Edit("m1".to_owned()));
        f.ctl.act(ModelAction::AskRemove("m1".to_owned()));
        crate::a11y::assert_controls_named(&models_html(f.ctl.view.clone()));
    }

    // The theme switch: a moon and a sun, and a flood of the new theme from the press point.

    #[test]
    fn th01_the_theme_choice_is_two_icon_buttons_that_keep_roles_names_and_pressed_state() {
        let h = html(Page::General);
        for (role, name) in [
            ("theme-dark", t("theme.dark")),
            ("theme-light", t("theme.light")),
        ] {
            let button = &h[h.find(&format!("data-role=\"{role}\"")).unwrap()..];
            let button = &button[..button.find("</button>").unwrap()];
            assert!(button.contains("<svg"), "{role} has an icon");
            assert!(
                button.contains("aria-hidden=\"true\""),
                "the icon is decorative"
            );
            let open = tag(&h, role);
            assert!(open.contains(&format!("aria-label=\"{name}\"")), "{open}");
            assert!(open.contains(&format!("title=\"{name}\"")), "{open}");
        }
        assert!(tag(&h, "theme-dark").contains("aria-pressed=\"true\""));
        assert!(tag(&h, "theme-light").contains("aria-pressed=\"false\""));
    }

    #[test]
    fn th02_the_switch_script_reveals_the_new_theme_from_the_press_point() {
        let js = switch_script(Theme::Dark, Theme::Light, 120.5, 64.0).expect("a script");
        for part in [
            "120.5",
            "64",
            "theme-dark",
            "theme-light",
            "startViewTransition",
            "clipPath",
        ] {
            assert!(js.contains(part), "{part} missing from {js}");
        }
        // The page stays visible while it runs: it animates a reveal, it never covers the window.
        assert!(
            !js.contains("position:fixed") && !js.contains("background"),
            "{js}"
        );
        // Reduced motion, or a webview without the API, falls back to a plain switch.
        assert!(js.contains("prefers-reduced-motion"));
        let up = switch_script(Theme::Light, Theme::Dark, 0.0, 0.0).unwrap();
        assert!(up.contains("theme-light") && up.contains("theme-dark"));
        // Pressing the theme already on changes nothing.
        assert!(switch_script(Theme::Dark, Theme::Dark, 1.0, 1.0).is_none());
    }

    #[test]
    fn th03_the_icons_turn_and_scale_when_their_button_is_pressed() {
        let h = html(Page::General);
        for role in ["theme-dark", "theme-light"] {
            let button = &h[h.find(&format!("data-role=\"{role}\"")).unwrap()..];
            let svg = &button[button.find("<svg").unwrap()..];
            let svg = &svg[..svg.find('>').unwrap()];
            assert!(
                svg.contains("transition") && svg.contains("rotate"),
                "{role}: {svg}"
            );
            assert!(svg.contains("group-aria-pressed:rotate-0"), "{role}: {svg}");
        }
    }

    #[test]
    fn ac01_picker_takes_free_hex_colours() {
        assert_eq!(parse_hex("#FF5a5F"), Some([255, 90, 95]));
        assert_eq!(parse_hex("16c784"), Some([22, 199, 132]));
        for bad in ["", "#fff", "#12345g", "#1234567", "é12345"] {
            assert_eq!(parse_hex(bad), None, "{bad:?}");
        }
        assert!(accent_ok("#2f80ed") && !accent_ok("2f80ed") && !accent_ok("#2f80e"));
        let st = accent_style(Theme::Dark, "#ffb020");
        assert!(st.starts_with("--accent-c: #ffb020") && st.contains("--accent-fg: #0f1115"));
        assert_eq!(accent_style(Theme::Dark, "#zzz"), "");
        assert_eq!(accent_rgb(Theme::Light, "pink"), [0xbe, 0x18, 0x5d]);
        assert_eq!(accent_rgb(Theme::Light, "#010203"), [1, 2, 3]);
        assert_eq!(accent_rgb(Theme::Dark, "neon"), [0x7a, 0xaa, 0xff]);

        let (dir, store) = store();
        let mut history = History::default();
        history
            .change(&store, &edited(&store, Edit::Custom([255, 90, 95])))
            .unwrap();
        assert_eq!(on_disk(&dir).accent, "#ff5a5f");
        history.undo(&store).unwrap();
        assert_eq!(on_disk(&dir).accent, "blue");
    }

    #[test]
    fn ac02_page_shows_field_hue_hex_preview_and_swatches() {
        let h = html(Page::General);
        for role in [
            "picker-field",
            "picker-hue",
            "picker-hex",
            "picker-preview",
            "accent-blue",
            "accent-pink",
        ] {
            tag(&h, role);
        }
        assert_eq!(h.matches("role=\"slider\"").count(), 2);
        assert!(h.contains("aria-label=\"Mã màu HEX\""));
    }
}

#[cfg(test)]
mod g12_tests {
    use super::*;
    use crate::settings_ui::number;

    /// KH-66: the box has 5 by default, a good number is saved, a bad one is refused.
    #[test]
    fn kh66_the_keepwarm_box_takes_a_whole_number_from_1() {
        assert_eq!(Settings::default().keepwarm_max, 5);
        assert_eq!(number(" 1 ", 1, None), Some(1));
        for bad in ["0", "", "x", "-1", "1.5"] {
            assert_eq!(number(bad, 1, None), None, "{bad}");
        }
        assert_eq!(
            (number("24", 1, Some(24)), number("25", 1, Some(24))),
            (Some(24), None)
        );
        let mut s = Settings::default();
        Edit::KeepwarmMax(1).apply(&mut s);
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["keepwarm_max"], 1);
    }
}
