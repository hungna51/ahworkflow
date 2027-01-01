//! The "Điện thoại" page of Settings (G33): the switch, pairing, and the devices that are paired.

use std::sync::Arc;
use std::time::Duration;

use ahw_core::phone::{CODE_LIFE_MS, Phone};
use ahw_core::settings::SettingsStore;
use dioxus::prelude::*;
use qrcode::{Color, EcLevel, QrCode};

use super::{Handle, State};
use crate::order_beat::now_ms;
use crate::settings_ui::{BUTTON, DANGER, Line, MAIN, Part, Switch};
use crate::strings::t;

const LOOK_EVERY: Duration = Duration::from_secs(1);

/// What the page is drawn from.
#[derive(Clone, PartialEq, Default)]
pub struct View {
    pub on: bool,
    pub state: State,
    pub phones: Vec<Phone>,
    /// The address the open code is read from, while it lives.
    pub pair: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Press {
    Turn(bool),
    Pair,
    EndPair,
    Remove(String),
}

/// The dark squares of a QR code as one path, and its side with the quiet edge.
fn squares(text: &str) -> Option<(String, usize)> {
    const EDGE: usize = 4;
    let code = QrCode::with_error_correction_level(text, EcLevel::M).ok()?;
    let side = code.width();
    let path = (0..side)
        .flat_map(|y| (0..side).map(move |x| (x, y)))
        .filter(|at| code[*at] == Color::Dark)
        .map(|(x, y)| format!("M{} {}h1v1h-1z", x + EDGE, y + EDGE))
        .collect();
    Some((path, side + 2 * EDGE))
}

fn clock(ms: u64) -> String {
    (chrono::DateTime::from_timestamp_millis(ms as i64).unwrap_or_default())
        .with_timezone(&chrono::Local)
        .format("%H:%M %d/%m/%Y")
        .to_string()
}

#[component]
pub fn PhoneView(view: View, on: EventHandler<Press>) -> Element {
    let (words, bad) = match &view.state {
        State::Off => (t("phone.is_off").to_owned(), false),
        State::NoTailnet => (t("phone.no_tailnet").to_owned(), true),
        State::On(at) => (t("phone.is_on").replace("{at}", &at.to_string()), false),
        State::Failed(why) => (t("phone.failed").replace("{why}", why), true),
    };
    let ready = matches!(view.state, State::On(_));
    rsx! {
        Part { title: t("phone.title"), note: t("phone.about"),
            Line { id: "phone-on", name: t("phone.switch"), note: t("phone.switch_note"),
                Switch { on: view.on, row: "phone-on", role: "phone-on", on_change: move |v| on.call(Press::Turn(v)) }
            }
            Line { id: "phone-state", name: t("phone.state"), stack: true,
                span { "data-role": "phone-state", class: if bad { "cd-err" } else { "cd-note" }, {words} }
            }
            if let Some(e) = &view.error {
                p { class: "cd-err", role: "alert", "data-role": "phone-error", {e.as_str()} }
            }
        }
        Part { title: t("phone.pair"), note: t("phone.pair_note"),
            if let Some((path, side)) = view.pair.as_deref().and_then(squares) {
                svg {
                    class: "cd-qr",
                    width: "240", height: "240", view_box: "0 0 {side} {side}",
                    role: "img", "aria-label": t("phone.qr"), "data-role": "phone-qr",
                    rect { width: "{side}", height: "{side}", fill: "#ffffff" }
                    path { d: "{path}", fill: "#000000" }
                }
                p { class: "cd-note", {t("phone.qr_note")} }
                button { class: BUTTON, r#type: "button", "data-role": "phone-pair-end",
                    onclick: move |_| on.call(Press::EndPair), {t("phone.pair_end")}
                }
            } else {
                button { class: MAIN, r#type: "button", disabled: !ready, "data-role": "phone-pair",
                    onclick: move |_| on.call(Press::Pair), {t("phone.pair_start")}
                }
            }
        }
        Part { title: t("phone.devices"),
            if view.phones.is_empty() {
                p { class: "cd-note", "data-role": "phone-none", {t("phone.none")} }
            }
            for p in view.phones.clone() {
                Line {
                    key: "{p.id}",
                    id: "phone-{p.id}",
                    name: if p.name.is_empty() { t("phone.unnamed").to_owned() } else { p.name.clone() },
                    note: t("phone.seen").replace("{paired}", &clock(p.paired_ms)).replace("{seen}", &clock(p.seen_ms)),
                    button { class: DANGER, r#type: "button", "data-role": "phone-remove",
                        "aria-label": t("phone.remove_of").replace("{name}", &p.name),
                        onclick: move |_| on.call(Press::Remove(p.id.clone())), {t("phone.remove")}
                    }
                }
            }
        }
    }
}

#[component]
pub fn PhonePage() -> Element {
    // Without the services of the app, as in a test, the page shows its switch off.
    let Some(handle) = try_use_context::<Handle>() else {
        return rsx! {
            PhoneView { view: View::default(), on: |_| {} }
        };
    };
    let store = try_use_context::<Arc<SettingsStore>>();
    let mut code = use_signal(|| None::<(String, u64)>);
    let mut error = use_signal(|| None::<String>);
    let look = {
        let (handle, store) = (handle.clone(), store.clone());
        move || {
            let state = handle.state();
            let phones = match &handle.phones {
                Ok(p) => p.list(),
                Err(_) => Vec::new(),
            };
            let on = store.as_ref().is_some_and(|s| s.get().phone_on);
            // A code is spent once a device took it.
            let open = code.peek().clone().filter(|(_, made)| {
                now_ms().saturating_sub(*made) < CODE_LIFE_MS
                    && !phones.iter().any(|p| p.paired_ms >= *made)
            });
            let pair = match (&state, open) {
                (State::On(at), Some((code, _))) => Some(format!("http://{at}/ghep#{code}")),
                _ => None,
            };
            let bad = handle.phones.as_ref().err().cloned();
            View {
                on,
                state,
                phones,
                pair,
                error: bad.or_else(|| error.peek().clone()),
            }
        }
    };
    let mut view = use_signal(look.clone());
    let again = look.clone();
    use_future(move || {
        let look = again.clone();
        async move {
            loop {
                tokio::time::sleep(LOOK_EVERY).await;
                let now = look();
                if *view.peek() != now {
                    view.set(now);
                }
            }
        }
    });
    let on = move |press: Press| {
        let done = match (&handle.phones, press) {
            (_, Press::Turn(on)) => store.as_ref().map_or(Ok(()), |s| {
                (s.update(|now| now.phone_on = on).map(|_| ())).map_err(|e| e.to_string())
            }),
            (Err(e), _) => Err(e.clone()),
            (Ok(phones), Press::Pair) => {
                let now = now_ms();
                code.set(Some((phones.begin(now), now)));
                Ok(())
            }
            (Ok(phones), Press::EndPair) => {
                phones.end();
                code.set(None);
                Ok(())
            }
            (Ok(phones), Press::Remove(id)) => phones.remove(&id).map_err(|e| e.to_string()),
        };
        error.set(done.err());
        view.set(look());
    };
    rsx! {
        PhoneView { view: view(), on }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html(view: View) -> String {
        #[component]
        fn Frame(view: View) -> Element {
            rsx! { PhoneView { view, on: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { view });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn pairing_waits_for_the_server_and_shows_a_code_only_while_it_is_open() {
        let off = html(View::default());
        assert!(off.contains(t("phone.is_off")));
        assert!(off.contains("disabled"));
        assert!(!off.contains("phone-qr"));

        let missing = html(View {
            on: true,
            state: State::NoTailnet,
            ..View::default()
        });
        assert!(missing.contains(t("phone.no_tailnet")));

        let on = html(View {
            on: true,
            state: State::On("100.64.0.9:47110".parse().unwrap()),
            pair: Some(format!("http://100.64.0.9:47110/ghep#{}", "a".repeat(64))),
            ..View::default()
        });
        assert!(on.contains("phone-qr") && on.contains("100.64.0.9:47110"));
        assert!(
            !on.contains(&"a".repeat(64)),
            "the code is only in the picture"
        );
    }

    #[test]
    fn a_code_has_a_quiet_edge() {
        let (path, side) = squares("http://100.64.0.9:47110/ghep#a").unwrap();
        assert!(path.starts_with("M4 4h1"));
        assert!(side > 21 + 8 - 1);
    }
}
