//! The Settings page: page bar on the left, the chosen page on the right.
//! Every change is written at once (no Save button) and has its own Undo.

use std::io;
use std::sync::Arc;

use ahw_core::settings::{Settings, SettingsStore, Theme};
use dioxus::prelude::*;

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

pub fn accent_ok(name: &str) -> bool {
    ACCENTS.iter().any(|(n, ..)| *n == name)
}

/// Inline style setting `--accent-c` for `accent`; empty for a name outside
/// the palette, so the stylesheet's default (blue) stays.
pub fn accent_style(theme: Theme, accent: &str) -> String {
    ACCENTS
        .iter()
        .find(|(n, ..)| *n == accent)
        .map(|(_, dark, light)| {
            let c = if theme == Theme::Dark { dark } else { light };
            format!("--accent-c: {c}")
        })
        .unwrap_or_default()
}

fn accent_label(name: &str) -> &'static str {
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
    base.grid = from.grid;
    base
}

impl History {
    /// Writes `next`'s theme, accent and grid now and remembers the old ones.
    /// An accent outside [`ACCENTS`] is refused and nothing is written.
    pub fn change(&mut self, store: &SettingsStore, next: &Settings) -> io::Result<()> {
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

    pub fn can_undo(&self) -> bool {
        !self.0.is_empty()
    }
}

fn report(result: io::Result<()>) {
    if let Err(e) = result {
        // shortcut: printed only, until the notification bell (V33) can show it.
        eprintln!("settings.json: {e}");
    }
}

/// One change made on the Appearance page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edit {
    Theme(Theme),
    Accent(&'static str),
    Grid(bool),
}

impl Edit {
    fn apply(self, s: &mut Settings) {
        match self {
            Edit::Theme(th) => s.theme = th,
            Edit::Accent(name) => s.accent = name.to_owned(),
            Edit::Grid(on) => s.grid = on,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Appearance,
    Storage,
}

impl Page {
    pub const ALL: [Page; 2] = [Page::Appearance, Page::Storage];

    fn id(self) -> &'static str {
        match self {
            Page::Appearance => "appearance",
            Page::Storage => "storage",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Page::Appearance => t("settings.appearance"),
            Page::Storage => t("settings.storage"),
        }
    }
}

/// The Settings page in the main window's workspace. `settings` are the current ones; the
/// main window follows the store, so a change shows at once.
#[component]
pub fn SettingsView(settings: Settings, on_back: EventHandler<()>) -> Element {
    let store = use_context::<Arc<SettingsStore>>();
    let mut page = use_signal(|| Page::Appearance);
    let mut history = use_signal(History::default);
    let changer = store.clone();
    rsx! {
        SettingsFrame {
            settings,
            page: page(),
            can_undo: history.read().can_undo(),
            on_select: move |p| page.set(p),
            on_change: move |edit: Edit| {
                let mut next = changer.get();
                edit.apply(&mut next);
                report(history.write().change(&changer, &next));
            },
            on_undo: move |_| report(history.write().undo(&store)),
            on_back,
        }
    }
}

#[component]
pub fn SettingsFrame(
    settings: Settings,
    page: Page,
    can_undo: bool,
    on_select: EventHandler<Page>,
    on_change: EventHandler<Edit>,
    on_undo: EventHandler<()>,
    on_back: EventHandler<()>,
) -> Element {
    rsx! {
        // Sized by the workspace it sits in; the theme comes from the main window's frame.
        // Below sm (QA tries 375px) the page bar sits above the content instead of beside it.
        div { class: "flex min-h-0 flex-1 flex-col overflow-hidden sm:flex-row", "data-role": "settings",
            nav {
                class: "shrink-0 border-b border-[var(--border-c)] bg-[var(--sidebar)] p-3 text-sm sm:w-56 sm:border-b-0 sm:border-r",
                "aria-label": t("settings.pages"),
                button {
                    class: "mb-2 w-full truncate rounded px-2 py-1 text-left text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]",
                    r#type: "button",
                    "data-role": "settings-back",
                    onclick: move |_| on_back.call(()),
                    {t("settings.back")}
                }
                ul { class: "mt-1 space-y-0.5",
                    for p in Page::ALL {
                        li { key: "{p.id()}",
                            button {
                                class: if p == page {
                                    "w-full truncate rounded px-2 py-1 text-left bg-[var(--hover-bg)] text-[var(--text)]"
                                } else {
                                    "w-full truncate rounded px-2 py-1 text-left text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]"
                                },
                                r#type: "button",
                                "aria-current": (p == page).then_some("page"),
                                "data-role": "settings-nav",
                                onclick: move |_| on_select.call(p),
                                {p.label()}
                            }
                        }
                    }
                }
            }
            main { class: "flex min-h-0 min-w-0 flex-1 flex-col gap-6 overflow-auto p-4 text-sm sm:p-6", "data-role": "settings-page-{page.id()}",
                div { class: "flex items-center justify-between",
                    h1 { class: "text-sm font-semibold", {page.label()} }
                    button {
                        class: "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)] disabled:opacity-50",
                        r#type: "button",
                        disabled: !can_undo,
                        "data-role": "settings-undo",
                        onclick: move |_| on_undo.call(()),
                        {t("settings.undo")}
                    }
                }
                match page {
                    Page::Appearance => rsx! { AppearancePage { settings, on_change } },
                    Page::Storage => rsx! { StoragePage {} },
                }
            }
        }
    }
}

#[component]
fn AppearancePage(settings: Settings, on_change: EventHandler<Edit>) -> Element {
    let grid = settings.grid;
    let chip = "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)] aria-pressed:bg-[var(--hover-bg)] aria-pressed:font-semibold";
    rsx! {
        fieldset { "data-role": "theme",
            legend { class: "mb-2 text-[var(--text-muted)]", {t("settings.theme")} }
            div { class: "flex gap-2",
                for (th, role, label) in [(Theme::Dark, "theme-dark", t("theme.dark")), (Theme::Light, "theme-light", t("theme.light"))] {
                    button {
                        key: "{role}",
                        class: chip,
                        r#type: "button",
                        "aria-pressed": if settings.theme == th { "true" } else { "false" },
                        "data-role": role,
                        onclick: move |_| on_change.call(Edit::Theme(th)),
                        {label}
                    }
                }
            }
        }
        fieldset { "data-role": "accent",
            legend { class: "mb-2 text-[var(--text-muted)]", {t("settings.accent")} }
            div { class: "flex gap-2",
                for (name, dark, light) in ACCENTS {
                    button {
                        key: "{name}",
                        class: "h-8 w-8 rounded-full border-2 border-transparent aria-pressed:border-[var(--text)]",
                        r#type: "button",
                        title: accent_label(name),
                        "aria-label": accent_label(name),
                        "aria-pressed": if settings.accent == name { "true" } else { "false" },
                        "data-role": "accent-{name}",
                        style: if settings.theme == Theme::Dark { "background-color: {dark}" } else { "background-color: {light}" },
                        onclick: move |_| on_change.call(Edit::Accent(name)),
                    }
                }
            }
        }
        label { class: "flex items-center gap-2", "data-role": "grid",
            input {
                r#type: "checkbox",
                checked: grid,
                onchange: move |_| on_change.call(Edit::Grid(!grid)),
            }
            {t("settings.grid")}
        }
    }
}

/// Shows the data folder. Changing it means moving the data, so that waits for G5.
#[component]
fn StoragePage() -> Element {
    let dir = crate::data_dir();
    let shown = dir.display().to_string();
    rsx! {
        div {
            p { class: "mb-1 text-[var(--text-muted)]", {t("storage.data_dir")} }
            p { class: "break-all font-mono", "data-role": "data-dir", {shown} }
            button {
                class: "mt-3 rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                r#type: "button",
                "data-role": "open-data-dir",
                onclick: move |_| crate::tabs::open_folder(&dir),
                {t("storage.open")}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use ahw_core::settings::load_settings;

    use crate::shell::{Shell, follow_settings};
    use crate::state::View;

    // Event handlers can only be built inside a runtime, so the frame renders under a VirtualDom.
    #[component]
    fn Frame(page: Page, settings: Settings, can_undo: bool) -> Element {
        rsx! {
            SettingsFrame {
                settings,
                page,
                can_undo,
                on_select: |_| {},
                on_change: |_| {},
                on_undo: |_| {},
                on_back: |_| {},
            }
        }
    }

    /// The main window frame showing the Settings page, as the app renders it.
    #[component]
    fn InShell(settings: Settings) -> Element {
        rsx! {
            Shell { theme: settings.theme, accent: settings.accent.clone(), view: View::Settings,
                settings: rsx! { Frame { page: Page::Appearance, settings, can_undo: false } },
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
    fn s03_settings_page_has_a_named_back_button() {
        for page in Page::ALL {
            let h = html(page);
            assert!(tag(&h, "settings-back").starts_with("<button"));
            assert!(h.contains(&format!(">{}</button>", t("settings.back"))));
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
            assert!(h.contains("data-role=\"settings-page-appearance\""));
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
        for page in Page::ALL {
            let h = html(page);
            for bad in ["h-screen", "w-screen", "h-[", "height:"] {
                assert!(!h.contains(bad), "{bad} in the Settings page");
            }
            let root = tag(&h, "settings");
            assert!(root.contains("flex-1") && root.contains("min-h-0"));
        }
    }

    /// QA v1 on #156: at 375px two fixed `w-56` bars left no room for the Dark/Light buttons.
    #[test]
    fn narrow_window_stacks_the_page_bar_above_the_content() {
        for page in Page::ALL {
            let h = html(page);
            let root = tag(&h, "settings");
            for class in ["flex-col", "sm:flex-row"] {
                assert!(
                    root.split(['"', ' ']).any(|c| c == class),
                    "root lacks {class}"
                );
            }
            assert!(
                !h.split(['"', ' ']).any(|c| c == "w-56"),
                "fixed w-56 below sm"
            );
        }
    }

    #[test]
    fn s10_new_strings_are_vietnamese_in_strings_rs() {
        assert_eq!(t("settings.title"), "Cài đặt");
        assert_eq!(t("settings.back"), "Quay lại Workflow");
    }

    fn render(page: Page, settings: Settings, can_undo: bool) -> String {
        let props = FrameProps {
            page,
            settings,
            can_undo,
        };
        let mut dom = VirtualDom::new_with_props(Frame, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn html(page: Page) -> String {
        render(page, Settings::default(), false)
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
        for edit in [
            Edit::Theme(Theme::Light),
            Edit::Accent("purple"),
            Edit::Grid(false),
        ] {
            history.change(&store, &edited(&store, edit)).unwrap();
            assert_eq!(on_disk(&dir), store.get(), "written after {edit:?}");
        }
        let s = on_disk(&dir);
        assert_eq!(
            (s.theme, s.accent.as_str(), s.grid),
            (Theme::Light, "purple", false)
        );

        let h = html(Page::Appearance);
        for role in ["theme-dark", "theme-light", "accent-blue", "grid"] {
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

        let off = render(Page::Appearance, Settings::default(), false);
        assert!(tag(&off, "settings-undo").contains(" disabled=true"));
        let on = render(Page::Storage, Settings::default(), true);
        assert!(!tag(&on, "settings-undo").contains(" disabled="));
        assert!(on.contains(t("settings.undo")));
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
        assert!(tag(&h, "data-dir").starts_with("<p"));
        assert!(h.contains(&crate::data_dir().display().to_string()));
        assert!(tag(&h, "open-data-dir").starts_with("<button"));
        assert!(h.contains(t("storage.open")));
        assert!(!h.contains("<input") && !h.contains("<textarea"));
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
    fn v34_05_page_bar_lists_two_pages_and_marks_the_current_one() {
        for page in Page::ALL {
            let h = html(page);
            let nav = &h[h.find("<nav").expect("page bar")..h.find("</nav>").unwrap()];
            assert!(nav.contains(&format!("aria-label=\"{}\"", t("settings.pages"))));
            assert_eq!(nav.matches("data-role=\"settings-nav\"").count(), 2);
            let appearance = nav.find(t("settings.appearance")).expect("Giao diện");
            let storage = nav.find(t("settings.storage")).expect("Lưu trữ");
            assert!(appearance < storage, "Giao diện first");
            assert_eq!(nav.matches("aria-current=\"page\"").count(), 1);

            // The current page's button carries aria-current.
            let at = nav.find("aria-current=\"page\"").unwrap();
            let button = &nav[at..nav[at..].find("</button>").unwrap() + at];
            assert!(button.contains(page.label()));
        }
    }

    #[test]
    fn v34_05_choosing_a_page_changes_the_content() {
        let a = html(Page::Appearance);
        let s = html(Page::Storage);
        assert!(a.contains("data-role=\"settings-page-appearance\""));
        assert!(!a.contains("settings-page-storage"));
        assert!(s.contains("data-role=\"settings-page-storage\""));
        assert!(!s.contains("settings-page-appearance"));
        let heading = |h: &str| h[h.find("<h1").unwrap()..h.find("</h1>").unwrap()].to_owned();
        assert!(heading(&a).contains(t("settings.appearance")));
        assert!(heading(&s).contains(t("settings.storage")));
    }

    #[test]
    fn v39_01_every_control_of_every_settings_page_has_a_name() {
        for page in Page::ALL {
            crate::a11y::assert_controls_named(&html(page));
        }
    }
}
