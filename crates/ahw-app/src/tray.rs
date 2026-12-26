//! System tray icon. Closing the window only hides it; the tray menu quits the app.

use dioxus::desktop::trayicon::menu::{Menu, MenuEvent, MenuItem};
use dioxus::desktop::trayicon::{
    DioxusTray, MouseButton, MouseButtonState, TrayIconEvent, init_tray_icon,
};
use dioxus::prelude::*;

use crate::dialogs::ConfirmCard;
use crate::strings::t;
use crate::window;

const OPEN_ID: &str = "ahw-tray-open";
const QUIT_ID: &str = "ahw-tray-quit";

/// What the user asked of the tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open,
    Quit,
}

/// Adds the tray icon with its menu (open, quit). Call once, from a component.
pub fn install() -> DioxusTray {
    let menu = Menu::new();
    let open = MenuItem::with_id(OPEN_ID, t("tray.open"), true, None);
    let quit = MenuItem::with_id(QUIT_ID, t("tray.quit"), true, None);
    // shortcut: a menu that cannot take its items stays empty; the icon still opens the window.
    let _ = menu.append_items(&[&open, &quit]);
    let tray = init_tray_icon(menu, window::tray_icon());
    let _ = tray.set_tooltip(Some(t("tray.tooltip")));
    tray
}

/// Asks before quitting while workflows run: quitting stops them (V38).
#[component]
pub fn QuitBox(
    /// A workflow runs.
    workflows: bool,
    /// What the assistant runs behind its answers.
    jobs: Vec<String>,
    on_answer: EventHandler<bool>,
) -> Element {
    rsx! {
        div { class: "fixed inset-0 z-50 flex items-center justify-center bg-black/40",
            ConfirmCard {
                prefix: "quit",
                title: t("quit.title").to_owned(),
                ok: t("quit.ok"),
                on_answer: move |ok| on_answer.call(ok),
                if workflows {
                    p { {t("quit.question")} }
                }
                if !jobs.is_empty() {
                    p { {t("quit.jobs")} }
                    ul { class: "list-disc pl-5",
                        for (i, job) in jobs.into_iter().enumerate() {
                            li { key: "{i}", class: "break-words", {job} }
                        }
                    }
                }
            }
        }
    }
}

/// The action of a menu item click.
pub fn menu_action(event: &MenuEvent) -> Option<Action> {
    match event.id.0.as_str() {
        OPEN_ID => Some(Action::Open),
        QUIT_ID => Some(Action::Quit),
        _ => None,
    }
}

/// A left click (or double click) on the icon opens the window; the right click shows the menu.
pub fn icon_action(event: &TrayIconEvent) -> Option<Action> {
    match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }
        | TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } => Some(Action::Open),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use dioxus::desktop::trayicon::menu::MenuId;

    use super::*;

    #[test]
    fn tray01_the_menu_has_open_and_quit() {
        let open = MenuEvent {
            id: MenuId::new(OPEN_ID),
        };
        let quit = MenuEvent {
            id: MenuId::new(QUIT_ID),
        };
        let other = MenuEvent {
            id: MenuId::new("other"),
        };
        assert_eq!(menu_action(&open), Some(Action::Open));
        assert_eq!(menu_action(&quit), Some(Action::Quit));
        assert_eq!(menu_action(&other), None);
    }

    #[test]
    fn tray02_the_menu_texts_are_in_the_table() {
        for key in [
            "tray.open",
            "tray.quit",
            "tray.tooltip",
            "quit.title",
            "quit.question",
            "quit.jobs",
            "quit.ok",
        ] {
            assert!(!t(key).is_empty(), "{key} has a text");
        }
    }
}
