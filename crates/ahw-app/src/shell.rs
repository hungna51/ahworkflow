//! The main window frame: title bar, left bar, workspace. Fills the window height.

use ahw_core::settings::{Settings, Theme};
use dioxus::prelude::*;
use tokio::sync::watch;

use crate::bell::{Bell, BellMenu};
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

#[component]
pub fn Shell(
    theme: Theme,
    #[props(default)] accent: String,
    #[props(default)] bell: Bell,
    on_bell: Option<EventHandler<usize>>,
    on_read_all: Option<EventHandler<()>>,
    sidebar: Option<Element>,
    #[props(default)] view: View,
    on_view: Option<EventHandler<View>>,
    /// The Settings page, shown in the workspace when `view` is Settings.
    settings: Option<Element>,
    /// Dialogs and notices that cover the window whatever the page.
    overlay: Option<Element>,
    children: Element,
) -> Element {
    let on_settings = view == View::Settings;
    rsx! {
        // The theme class sits on its own element: the CSS check reads only literal class strings.
        div { "data-theme": theme_name(theme), class: theme_class(theme), style: accent_style(theme, &accent),
        div { class: "flex h-screen w-screen flex-col overflow-hidden bg-[var(--bg)] text-[var(--text)]",
            header { class: "flex h-11 shrink-0 items-center justify-between border-b border-[var(--border-c)] bg-[var(--surface)] px-3",
                span { class: "text-sm font-semibold", "aria-label": t("app.title"), "data-role": "logo",
                    {t("app.title")}
                }
                BellMenu { bell, on_open: on_bell, on_read_all }
            }
            div { class: "flex min-h-0 flex-1",
                nav {
                    class: "flex w-36 shrink-0 flex-col border-r border-[var(--border-c)] bg-[var(--sidebar)] p-3 text-sm sm:w-56",
                    "aria-label": t("nav.label"),
                    ul { class: "flex min-h-0 flex-1 flex-col",
                        li { class: "min-h-0 flex-1 overflow-auto", "data-role": "nav-item",
                            {t("nav.workflow")}
                            {sidebar}
                        }
                        li { class: "pt-3", "data-role": "nav-item",
                            button {
                                class: if on_settings {
                                    "w-full truncate rounded px-2 py-1 text-left bg-[var(--hover-bg)] text-[var(--text)]"
                                } else {
                                    "w-full truncate rounded px-2 py-1 text-left text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]"
                                },
                                r#type: "button",
                                "aria-current": on_settings.then_some("page"),
                                "data-role": "nav-settings",
                                onclick: move |_| {
                                    if let Some(h) = on_view {
                                        h.call(View::Settings);
                                    }
                                },
                                {t("settings.title")}
                            }
                        }
                    }
                }
                main { class: "flex min-h-0 min-w-0 flex-1 flex-col", "data-role": "workspace",
                    if on_settings {
                        {settings}
                    }
                    // Hidden, not removed, so tabs, view and selection are as they were on return.
                    div {
                        class: if on_settings { "hidden" } else { "flex min-h-0 flex-1 flex-col" },
                        "data-role": "workflow-view",
                        {children}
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

    /// The shell on `view`, with a stand-in Settings page and workflow content.
    fn on(view: View) -> String {
        dioxus_ssr::render_element(rsx! {
            Shell { theme: Theme::Dark, view,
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

    #[test]
    fn s01_v16_03_frame_has_title_bar_left_bar_with_workflow_and_settings_and_workspace() {
        let h = html(Theme::Dark);
        let header = &h[h.find("<header").expect("title bar")..h.find("</header>").unwrap()];
        assert!(header.contains("data-role=\"logo\""), "logo in title bar");
        assert!(header.contains(t("app.title")));
        assert!(header.contains("data-role=\"bell\""), "bell in title bar");
        assert!(tag(&h, "bell").contains(&format!("aria-label=\"{}\"", t("bell.label"))));

        let nav = &h[h.find("<nav").expect("left bar")..h.find("</nav>").unwrap()];
        assert_eq!(nav.matches("data-role=\"nav-item\"").count(), 2);
        let workflow = nav.find(t("nav.workflow")).expect("Workflow item");
        let settings = nav
            .find("data-role=\"nav-settings\"")
            .expect("Settings item");
        assert!(workflow < settings, "Settings comes last");
        assert!(tag(&h, "nav-settings").starts_with("<button"));
        assert!(nav.contains(&format!(">{}</button>", t("settings.title"))));
        crate::a11y::assert_controls_named(nav);

        assert!(tag(&h, "workspace").starts_with("<main"));
    }

    #[test]
    fn s02_settings_view_shows_the_settings_page_and_hides_the_canvas() {
        let w = on(View::Workflow);
        assert!(!w.contains("settings-stub"));
        assert!(!tag(&w, "workflow-view").contains("hidden"));
        assert!(!tag(&w, "nav-settings").contains("aria-current"));

        let s = on(View::Settings);
        let main = block(&s, "workspace");
        assert!(main.contains("data-role=\"settings-stub\""));
        assert!(tag(&s, "workflow-view").contains("class=\"hidden\""));
        assert!(tag(&s, "nav-settings").contains("aria-current=\"page\""));
        // Overlays (dialogs) sit after the workspace, outside the hidden part, on either page.
        for h in [&w, &s] {
            assert!(h.find("overlay-stub").unwrap() > h.find("</main>").unwrap());
        }
    }

    #[test]
    fn s03_back_and_esc_return_to_workflow() {
        assert_eq!(
            View::Settings.on_key("Escape", false, false),
            View::Workflow
        );
        assert_eq!(
            View::Workflow.on_key("Escape", false, false),
            View::Workflow
        );
        // The Back button itself is tested with the Settings page (settings.rs).
    }

    #[test]
    fn s04_workflow_content_stays_mounted_while_settings_shows() {
        // Not unmounted, so the canvas keeps its tab, view and selection signals.
        let s = on(View::Settings);
        assert!(block(&s, "workflow-view").contains("data-role=\"canvas-stub\""));
    }

    #[test]
    fn s05_ctrl_comma_opens_settings_unless_dragging_or_a_dialog_is_open() {
        assert_eq!(View::Workflow.on_key(",", true, false), View::Settings);
        assert_eq!(View::Workflow.on_key(",", false, false), View::Workflow);
        assert_eq!(View::Workflow.on_key(".", true, false), View::Workflow);
        assert_eq!(View::Workflow.on_key(",", true, true), View::Workflow);
        assert_eq!(View::Settings.on_key("Escape", false, true), View::Settings);
    }

    #[test]
    fn s06_settings_again_changes_nothing() {
        assert_eq!(View::Settings.on_key(",", true, false), View::Settings);
        // The button only ever asks for Settings, so on Settings it renders the same page.
        assert_eq!(on(View::Settings), on(View::Settings));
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
}
