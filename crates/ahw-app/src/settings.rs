//! The Settings window: page bar on the left, the chosen page on the right.

use std::sync::Arc;

use ahw_core::settings::{SettingsStore, Theme};
use dioxus::prelude::*;

use crate::shell::{follow_theme, theme_class, theme_name};
use crate::strings::t;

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

/// Root of the Settings window's own `VirtualDom`; follows the theme like the main window.
pub fn settings_app() -> Element {
    let store = use_context::<Arc<SettingsStore>>();
    let mut theme = use_signal(|| store.get().theme);
    let mut page = use_signal(|| Page::Appearance);
    use_hook(|| {
        spawn(follow_theme(store.subscribe(), move |th| theme.set(th)));
    });
    rsx! {
        style { {crate::APP_CSS} }
        SettingsFrame { theme: theme(), page: page(), on_select: move |p| page.set(p) }
    }
}

#[component]
pub fn SettingsFrame(theme: Theme, page: Page, on_select: EventHandler<Page>) -> Element {
    rsx! {
        div { "data-theme": theme_name(theme), class: theme_class(theme),
        div { class: "flex h-screen w-screen overflow-hidden bg-[var(--bg)] text-[var(--text)]",
            nav {
                class: "w-56 shrink-0 border-r border-[var(--border-c)] bg-[var(--sidebar)] p-3 text-sm",
                "aria-label": t("settings.pages"),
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
            main { class: "flex min-h-0 min-w-0 flex-1 flex-col p-6", "data-role": "settings-page-{page.id()}",
                h1 { class: "text-sm font-semibold", {page.label()} }
            }
        }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Event handlers can only be built inside a runtime, so the frame renders under a VirtualDom.
    #[component]
    fn Frame(page: Page) -> Element {
        rsx! {
            SettingsFrame { theme: Theme::Dark, page, on_select: |_| {} }
        }
    }

    fn html(page: Page) -> String {
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { page });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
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
}
