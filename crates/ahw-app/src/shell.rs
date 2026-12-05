//! The main window frame: title bar, left bar, workspace. Fills the window height.

use ahw_core::settings::{Settings, Theme};
use dioxus::prelude::*;
use tokio::sync::watch;

use crate::settings::accent_style;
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
    sidebar: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        // The theme class sits on its own element: the CSS check reads only literal class strings.
        div { "data-theme": theme_name(theme), class: theme_class(theme), style: accent_style(theme, &accent),
        div { class: "flex h-screen w-screen flex-col overflow-hidden bg-[var(--bg)] text-[var(--text)]",
            header { class: "flex h-11 shrink-0 items-center justify-between border-b border-[var(--border-c)] bg-[var(--surface)] px-3",
                span { class: "text-sm font-semibold", "aria-label": t("app.title"), "data-role": "logo",
                    {t("app.title")}
                }
                button {
                    class: "rounded p-1.5 text-[var(--text-muted)] hover:text-[var(--text)]",
                    r#type: "button",
                    title: t("bell.label"),
                    "aria-label": t("bell.label"),
                    "data-role": "bell",
                    svg {
                        width: "18",
                        height: "18",
                        view_box: "0 0 24 24",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "2",
                        "aria-hidden": "true",
                        path { d: "M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9" }
                        path { d: "M10.3 21a1.94 1.94 0 0 0 3.4 0" }
                    }
                }
            }
            div { class: "flex min-h-0 flex-1",
                nav {
                    class: "w-56 shrink-0 border-r border-[var(--border-c)] bg-[var(--sidebar)] p-3 text-sm",
                    "aria-label": t("nav.label"),
                    ul {
                        li { "data-role": "nav-item",
                            {t("nav.workflow")}
                            {sidebar}
                        }
                    }
                }
                main { class: "flex min-h-0 min-w-0 flex-1 flex-col", "data-role": "workspace",
                    {children}
                }
            }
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

    #[test]
    fn v16_03_frame_has_title_bar_left_bar_with_only_workflow_and_workspace() {
        let h = html(Theme::Dark);
        let header = &h[h.find("<header").expect("title bar")..h.find("</header>").unwrap()];
        assert!(header.contains("data-role=\"logo\""), "logo in title bar");
        assert!(header.contains(t("app.title")));
        assert!(header.contains("data-role=\"bell\""), "bell in title bar");
        assert!(tag(&h, "bell").contains(&format!("aria-label=\"{}\"", t("bell.label"))));

        let nav = &h[h.find("<nav").expect("left bar")..h.find("</nav>").unwrap()];
        assert_eq!(nav.matches("data-role=\"nav-item\"").count(), 1);
        assert!(nav.contains(t("nav.workflow")));

        assert!(tag(&h, "workspace").starts_with("<main"));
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
}
