//! G14 v2 items 1 and 3: the layout of the Orders tab. The screen of the Teams plugin has a section
//! with one button ("Lọc") whose inputs hold the source (`nguon`) and the search text (`tim`), and
//! a table section. This draws a row of source tabs and one toolbar instead of that section, and
//! sends the same button with the same inputs, so the plugin needs no change (A1; A3 replaces it).

use std::sync::Mutex;

use ahw_core::plugin_tab::{InputDecl, InputKind, Section, TabBody};
use dioxus::prelude::*;

use crate::listbox::{Listbox, Opt};
use crate::plugin_tab::{Run, Target};
use crate::strings::t;

const SOURCE: &str = "nguon";
const SEARCH: &str = "tim";

/// The source a key moved to: the new screen is a new element, so its selected tab takes the focus
/// once, if it is that source. A run that failed leaves the old screen, so the entry is dropped.
static REFOCUS: Mutex<Option<String>> = Mutex::new(None);

fn refocus_set(to: Option<String>) {
    if let Ok(mut r) = REFOCUS.lock() {
        *r = to;
    }
}

/// True once, on the screen of the source a key moved to; a stale entry is dropped when nothing runs.
fn pending(r: &mut Option<String>, current: &str, running: bool) -> bool {
    match r.as_deref() {
        Some(want) if want == current => {
            *r = None;
            true
        }
        Some(_) if !running => {
            *r = None;
            false
        }
        _ => false,
    }
}

fn refocus_take(current: &str, running: bool) -> bool {
    REFOCUS
        .lock()
        .is_ok_and(|mut r| pending(&mut r, current, running))
}

/// Where the shell finds what it needs on a screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// The section whose button is sent, and that button.
    pub filter: usize,
    pub action: usize,
    pub sources: Vec<String>,
    pub current: String,
    pub search: String,
    pub decls: Vec<InputDecl>,
}

/// The shell for a screen of sections: one that has the source input and a table.
pub fn find(all: &[Section]) -> Option<Found> {
    if !all.iter().any(|s| matches!(s.body, TabBody::Table { .. })) {
        return None;
    }
    all.iter().enumerate().find_map(|(filter, s)| {
        s.more
            .inputs
            .iter()
            .enumerate()
            .find_map(|(action, decls)| {
                let src = decls.iter().find(|d| d.name == SOURCE)?;
                let InputKind::Choice(all) = &src.kind else {
                    return None;
                };
                decls.iter().find(|d| d.name == SEARCH)?;
                Some(Found {
                    filter,
                    action,
                    sources: all.iter().map(|c| c.value.clone()).collect(),
                    current: src.default.clone(),
                    search: (decls.iter().find(|d| d.name == SEARCH))
                        .map_or(String::new(), |d| d.default.clone()),
                    decls: decls.clone(),
                })
            })
    })
}

/// The inputs to send: `over` replaces by name; the others keep their value on the screen, or
/// with `reset` the free text is emptied (another source starts with no search).
pub fn values(decls: &[InputDecl], over: &[(&str, &str)], reset: bool) -> Vec<(String, String)> {
    let keep = |d: &InputDecl| {
        if reset && !matches!(d.kind, InputKind::Choice(_)) {
            String::new()
        } else {
            d.default.clone()
        }
    };
    (decls.iter())
        .map(|d| {
            let v = over
                .iter()
                .find(|(n, _)| *n == d.name)
                .map(|(_, v)| (*v).to_owned());
            (d.name.clone(), v.unwrap_or_else(|| keep(d)))
        })
        .collect()
}

/// The tab a key moves to from tab `i` of `n`: ← and → (round), Home and End.
pub fn step(key: &Key, i: usize, n: usize) -> Option<usize> {
    match key {
        Key::ArrowRight => Some((i + 1) % n),
        Key::ArrowLeft => Some((i + n - 1) % n),
        Key::Home => Some(0),
        Key::End => Some(n - 1),
        _ => None,
    }
}

const TAB: &str = "relative rounded-t-lg px-4 py-2 text-sm font-medium hover:bg-[var(--hover-bg)] disabled:cursor-not-allowed disabled:opacity-50";
pub(crate) const ICON_BTN: &str = "flex h-8 w-8 items-center justify-center rounded-lg border border-[var(--border-c)] text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]";

pub(crate) fn icon(d: &'static str) -> Element {
    rsx! {
        svg {
            class: "h-4 w-4",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            path { d }
        }
    }
}

/// The row of source tabs (G14 v2 item 1.1): `on_pick` gets the name of the source clicked or moved to.
#[component]
pub fn SourceTabs(
    sources: Vec<String>,
    current: String,
    disabled: bool,
    on_pick: EventHandler<String>,
) -> Element {
    let n = sources.len();
    let focus_now = refocus_take(&current, disabled);
    let at = sources.iter().position(|s| *s == current).unwrap_or(0);
    rsx! {
        div {
            class: "flex shrink-0 gap-1 border-b border-[var(--border-c)]",
            role: "tablist",
            "aria-label": t("orders.sources"),
            "data-role": "orders-tabs",
            for (i, name) in sources.iter().cloned().enumerate() {
                {
                    let on = i == at;
                    let go = name.clone();
                    let mark = if on { "absolute inset-x-2 bottom-0 h-0.5 origin-left scale-x-100 bg-[var(--accent-c)] transition-transform duration-300 ease-[cubic-bezier(.34,1.56,.64,1)] motion-reduce:transition-none" } else { "absolute inset-x-2 bottom-0 h-0.5 origin-left scale-x-0 bg-[var(--accent-c)] transition-transform duration-300 ease-[cubic-bezier(.34,1.56,.64,1)] motion-reduce:transition-none" };
                    let keys = sources.clone();
                    rsx! {
                        button {
                            key: "{name}",
                            r#type: "button",
                            role: "tab",
                            class: if on { format!("{TAB} text-[var(--text)]") } else { format!("{TAB} text-[var(--text-muted)]") },
                            "aria-selected": on.to_string(),
                            tabindex: if on { "0" } else { "-1" },
                            disabled,
                            "data-role": "orders-tab",
                            onmounted: move |e| async move {
                                if on && focus_now {
                                    let _ = e.set_focus(true).await;
                                }
                            },
                            onclick: move |_| {
                                // The active tab again is a refresh: the caller keeps the filters.
                                on_pick.call(go.clone());
                            },
                            onkeydown: move |e: KeyboardEvent| {
                                if let Some(to) = step(&e.key(), i, n).filter(|to| *to != i) {
                                    e.prevent_default();
                                    refocus_set(Some(keys[to].clone()));
                                    on_pick.call(keys[to].clone());
                                }
                            },
                            {name.clone()}
                            span { class: mark, "aria-hidden": "true" }
                        }
                    }
                }
            }
        }
    }
}

/// The source tabs and the toolbar.
#[component]
pub fn OrdersBar(found: Found, run: EventHandler<Run>, disabled: bool) -> Element {
    let mut query = use_signal(|| found.search.clone());
    let (filter, action) = (found.filter, found.action);
    let send = {
        let decls = found.decls.clone();
        use_callback(move |(over, reset): (Vec<(String, String)>, bool)| {
            let over: Vec<(&str, &str)> =
                over.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            run.call(Run {
                section: Some(filter),
                target: Target::Action(action),
                values: values(&decls, &over, reset),
            });
        })
    };
    rsx! {
        SourceTabs {
            sources: found.sources.clone(),
            current: found.current.clone(),
            disabled,
            on_pick: move |name: String| {
                let reset = name != found.current;
                send.call((vec![(SOURCE.to_owned(), name)], reset));
            },
        }
        div {
            class: "flex shrink-0 flex-wrap items-center gap-2",
            role: "toolbar",
            "aria-label": t("orders.toolbar"),
            "data-role": "orders-toolbar",
            div { class: "flex min-w-[14rem] flex-1 items-center gap-2",
                // ALL only for now; the saved views come with A3.
                Listbox {
                    id: "orders-view-list",
                    label: t("orders.view"),
                    options: vec![Opt { value: "all".to_owned(), label: "ALL".to_owned(), ..Opt::default() }],
                    selected: Some("all".to_owned()),
                    on_select: |_| {},
                    data_role: "orders-view",
                }
                form {
                    role: "search",
                    class: "flex min-w-0 max-w-md flex-1 items-center gap-2 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-2 focus-within:border-[var(--accent-c)]",
                    onsubmit: move |e| {
                        e.prevent_default();
                        send.call((vec![(SEARCH.to_owned(), query())], false));
                    },
                    input {
                        r#type: "search",
                        class: "h-8 min-w-0 flex-1 bg-transparent text-sm outline-none",
                        placeholder: t("orders.search_hint"),
                        "aria-label": t("orders.search"),
                        value: query(),
                        disabled,
                        "data-role": "orders-search",
                        oninput: move |e| query.set(e.value()),
                    }
                    kbd { class: "shrink-0 rounded-lg border border-[var(--border-c)] px-1.5 text-xs text-[var(--text-muted)]", "aria-hidden": "true", "Ctrl K" }
                }
            }
            div { class: "ml-auto flex items-center gap-1",
                button { r#type: "button", class: ICON_BTN, title: t("orders.group"), "aria-label": t("orders.group"), "data-role": "orders-group",
                    {icon("M3 6h18M3 12h12M3 18h6")}
                }
                button { r#type: "button", class: ICON_BTN, title: t("orders.sort"), "aria-label": t("orders.sort"), "data-role": "orders-sort",
                    {icon("M8 4v16M4 16l4 4 4-4M16 20V4M12 8l4-4 4 4")}
                }
                button { r#type: "button", class: ICON_BTN, title: t("orders.filters"), "aria-label": t("orders.filters"), "data-role": "orders-filters",
                    {icon("M3 5h18l-7 8v6l-4 2v-8z")}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_tab::{State, TabArea};
    use ahw_core::plugin_tab::{Action, Choice, More, TabView};

    fn decl(name: &str, kind: InputKind, default: &str) -> InputDecl {
        InputDecl {
            name: name.into(),
            label: name.into(),
            kind,
            default: default.into(),
            required: false,
        }
    }

    fn choice(all: &[&str]) -> InputKind {
        InputKind::Choice(
            all.iter()
                .map(|v| Choice {
                    value: (*v).into(),
                    label: (*v).into(),
                })
                .collect(),
        )
    }

    /// The screen the plugin sends today: a text and a button with inputs, then the table.
    fn orders() -> TabView {
        let filter = Section {
            title: "Bộ lọc & Tài khoản".into(),
            body: TabBody::Text("Có 3 đơn khớp bộ lọc, đang hiện 500 đơn đầu.".into()),
            actions: vec![Action {
                label: "Lọc".into(),
                command: vec!["p".into(), "don".into()],
            }],
            more: More {
                inputs: vec![vec![
                    decl(SOURCE, choice(&["Đơn hàng", "Báo giá"]), "Đơn hàng"),
                    decl("tai_khoan", choice(&["Main", "Phụ"]), "Main"),
                    decl("trang_thai", InputKind::Text, "Mới"),
                    decl(SEARCH, InputKind::Text, "AB"),
                ]],
                ..More::default()
            },
        };
        let table = Section {
            title: "Danh sách đơn".into(),
            body: TabBody::Table {
                columns: vec!["Mã đơn".into()],
                rows: vec![vec!["AB-1".into()]],
            },
            actions: vec![],
            more: More::default(),
        };
        TabView {
            body: TabBody::Sections(vec![filter, table]),
            actions: vec![],
            truncated: false,
        }
    }

    fn html(view: TabView, run: bool) -> String {
        #[component]
        fn Root(view: TabView, run: bool) -> Element {
            let go = use_callback(|_: Run| {});
            rsx! {
                TabArea {
                    title: "Đơn",
                    state: State::Ready(view),
                    on_retry: |()| {},
                    on_action: |_| {},
                    on_run: run.then_some(go),
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(Root, RootProps { view, run });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// BG-78: the source tabs are a tablist, the chosen one is selected and the only one in the tab order.
    #[test]
    fn bg_78_the_sources_are_tabs_and_the_chosen_one_is_selected() {
        let h = html(orders(), true);
        assert!(h.contains("role=\"tablist\""), "{h}");
        assert_eq!(h.matches("role=\"tab\"").count(), 2, "{h}");
        let tab = |name: &str| {
            let at = h.find(&format!(">{name}<")).unwrap();
            let from = h[..at].rfind("<button").unwrap();
            h[from..at].to_owned()
        };
        let (a, b) = (tab("Đơn hàng"), tab("Báo giá"));
        assert!(
            a.contains("aria-selected=\"true\"") && a.contains("tabindex=\"0\""),
            "{a}"
        );
        assert!(
            b.contains("aria-selected=\"false\"") && b.contains("tabindex=\"-1\""),
            "{b}"
        );
        assert!(a.contains("rounded-t-lg"), "only the top corners: {a}");
    }

    /// BG-79: ← → Home End pick the tab; ← and → go round.
    #[test]
    fn bg_79_the_arrows_home_and_end_move_between_tabs() {
        assert_eq!(step(&Key::ArrowRight, 0, 2), Some(1));
        assert_eq!(step(&Key::ArrowRight, 1, 2), Some(0));
        assert_eq!(step(&Key::ArrowLeft, 0, 2), Some(1));
        assert_eq!(step(&Key::Home, 1, 3), Some(0));
        assert_eq!(step(&Key::End, 0, 3), Some(2));
        assert_eq!(step(&Key::Enter, 0, 3), None);
    }

    /// BG-80: one toolbar row: the view box and the search on the left, three icon buttons with a name
    /// on the right.
    #[test]
    fn bg_80_the_toolbar_is_one_row_with_three_named_icon_buttons() {
        let h = html(orders(), true);
        let bar = &h[h.find("data-role=\"orders-toolbar\"").unwrap()..];
        let bar = &bar[..bar.find("</section>").unwrap_or(bar.len())];
        assert!(
            bar.contains("data-role=\"orders-view\"") && bar.contains(">ALL"),
            "{bar}"
        );
        assert!(
            bar.contains("role=\"search\"") && bar.contains("Ctrl K"),
            "{bar}"
        );
        let right = &bar[bar.find("ml-auto").unwrap()..];
        for name in ["Nhóm theo", "Sắp xếp", "Filters"] {
            assert!(
                right.contains(&format!("title=\"{name}\""))
                    && right.contains(&format!("aria-label=\"{name}\"")),
                "{name}: {right}"
            );
        }
        assert_eq!(right.matches("<button").count(), 3, "{right}");
        assert!(
            !right.contains("</button>Nhóm") && !right.contains(">Nhóm theo<"),
            "icons only: {right}"
        );
        assert!(
            bar.find("orders-view").unwrap() < bar.find("ml-auto").unwrap(),
            "{bar}"
        );
        crate::a11y::assert_controls_named(&h);
    }

    /// BG-81: the old blocks are gone (item 1.4) and the table stays.
    #[test]
    fn bg_81_the_old_blocks_are_gone() {
        let h = html(orders(), true);
        for gone in [
            "Bộ lọc &#38; Tài khoản",
            "Tài khoản",
            "Lọc<",
            "Chế độ xem của tôi",
            "500 đơn đầu",
            "plugin-tab-form",
        ] {
            assert!(!h.contains(gone), "{gone}: {h}");
        }
        assert!(h.contains("Danh sách đơn") && h.contains("AB-1"), "{h}");
    }

    /// BG-82: without a way to run a button, or without the source input, the screen is drawn as before.
    #[test]
    fn bg_82_other_screens_are_drawn_as_before() {
        let h = html(orders(), false);
        assert!(
            !h.contains("role=\"tablist\"") && h.contains("Bộ lọc &#38; Tài khoản"),
            "{h}"
        );
        let mut plain = orders();
        let TabBody::Sections(all) = &mut plain.body else {
            unreachable!()
        };
        all[0].more.inputs[0].retain(|d| d.name != SOURCE);
        let h = html(plain, true);
        assert!(
            !h.contains("role=\"tablist\"") && h.contains("Bộ lọc &#38; Tài khoản"),
            "{h}"
        );
    }

    /// BG-86: the tab shown is the source of the screen, not the one clicked; a failed run leaves
    /// no focus pending; the active tab again is a refresh that keeps the filters; a screen with
    /// no search input is not the shell.
    #[test]
    fn bg_86_the_tab_follows_the_screen_and_a_failed_run_leaves_nothing_pending() {
        let mut r = Some("Báo giá".to_owned());
        // The old screen drawn again after a failure, nothing running: the entry goes.
        assert!(!pending(&mut r, "Đơn hàng", false) && r.is_none());
        // A run is on: kept; the screen of the new source takes it once.
        let mut r = Some("Báo giá".to_owned());
        assert!(!pending(&mut r, "Đơn hàng", true));
        assert!(pending(&mut r, "Báo giá", false));
        assert!(!pending(&mut r, "Báo giá", false));
        let mut view = orders();
        let TabBody::Sections(all) = &mut view.body else {
            unreachable!()
        };
        all[0].more.inputs[0][0].default = "Báo giá".into();
        let h = html(view, true);
        let at = h.find(">Báo giá<").unwrap();
        assert!(
            h[h[..at].rfind("<button").unwrap()..at].contains("aria-selected=\"true\""),
            "{h}"
        );
        let f = find(match &orders().body {
            TabBody::Sections(all) => all,
            _ => unreachable!(),
        })
        .unwrap();
        let same = values(&f.decls, &[(SOURCE, "Đơn hàng")], false);
        assert_eq!(same[2].1, "Mới", "refresh keeps the filters");
        let mut no_search = orders();
        let TabBody::Sections(all) = &mut no_search.body else {
            unreachable!()
        };
        all[0].more.inputs[0].retain(|d| d.name != SEARCH);
        assert!(!html(no_search, true).contains("role=\"tablist\""));
    }

    /// BG-83: a tab sends the button with the source set and the other free text emptied; a search sends
    /// the box and keeps the rest.
    #[test]
    fn bg_83_a_tab_and_a_search_send_the_button_of_the_filter() {
        let f = find(match &orders().body {
            TabBody::Sections(all) => all,
            _ => unreachable!(),
        })
        .unwrap();
        assert_eq!(
            (f.filter, f.action, f.current.as_str(), f.search.as_str()),
            (0, 0, "Đơn hàng", "AB")
        );
        assert_eq!(f.sources, ["Đơn hàng", "Báo giá"]);
        let tab = values(&f.decls, &[(SOURCE, "Báo giá")], true);
        assert_eq!(
            tab,
            [
                ("nguon", "Báo giá"),
                ("tai_khoan", "Main"),
                ("trang_thai", ""),
                ("tim", "")
            ]
            .map(|(a, b)| (a.to_owned(), b.to_owned()))
        );
        let search = values(&f.decls, &[(SEARCH, "xy")], false);
        assert_eq!(
            search,
            [
                ("nguon", "Đơn hàng"),
                ("tai_khoan", "Main"),
                ("trang_thai", "Mới"),
                ("tim", "xy")
            ]
            .map(|(a, b)| (a.to_owned(), b.to_owned()))
        );
    }

    /// BG-84: the underline moves by a spring that a person who asked for less motion does not get.
    #[test]
    fn bg_84_the_underline_has_a_spring_and_respects_reduced_motion() {
        let h = html(orders(), true);
        assert!(
            h.contains("ease-[cubic-bezier(.34,1.56,.64,1)]")
                && h.contains("motion-reduce:transition-none"),
            "{h}"
        );
        assert!(h.contains("bg-[var(--accent-c)]"), "{h}");
        assert!(
            !h.contains("theme-dark_&"),
            "colours come from the theme variables"
        );
    }
}
