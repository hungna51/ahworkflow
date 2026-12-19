//! G14 v2 A5, item 5: the search box of the Orders tab. Ctrl K puts the focus in it; typing opens up to six
//! hints of the store (after 150 ms); "@" opens the people; a chosen person is a chip. The plugin does the
//! searching (`truy_van.tim`); this box only keeps what was typed and chosen in a [`Search`].

use std::time::Duration;

use ahw_core::plugin_tim::{
    DEBOUNCE_MS, Hint, HintKind, People, Search, Side, Suggest, TimInfo, TimNote, at_token,
    suggest_stdin,
};
use dioxus::prelude::*;

use crate::listbox::{Act, ListPanel, Opt, key_act_with};
use crate::plugin_tab::SideRun;
use crate::strings::t;

const ICON_SEARCH: &str = "m21 21-4.3-4.3M11 3a8 8 0 1 0 0 16 8 8 0 0 0 0-16z";
const ICON_CODE: &str = "M4 9h16M4 15h16M10 3 8 21M16 3l-2 18";
const ICON_NOTE: &str = "M4 6h16M4 12h16M4 18h10";
/// Ctrl K from anywhere on the page puts the focus in the box.
const CTRL_K: &str = "if (!window.__ahwSearchKey) { window.__ahwSearchKey = true; window.addEventListener('keydown', e => { if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'k') { const el = document.getElementById('orders-search'); if (el) { e.preventDefault(); el.focus(); el.select(); } } }); }";

/// The value of `value` kept back until it has not changed for [`DEBOUNCE_MS`].
/// `src` is read inside the effect, so a key does not draw again the component that asks.
pub fn use_debounced<T: Clone + PartialEq + 'static>(
    src: impl Fn() -> T + Clone + 'static,
) -> Signal<T> {
    let init = src.clone();
    let mut out = use_signal(move || init());
    let mut stamp = use_signal(|| 0u64);
    use_effect(move || {
        let value = src();
        let n = stamp.peek().wrapping_add(1);
        stamp.set(n);
        spawn(async move {
            tokio::time::sleep(Duration::from_millis(DEBOUNCE_MS)).await;
            if *stamp.peek() == n && *out.peek() != value {
                out.set(value);
            }
        });
    });
    out
}

/// "Nguyễn Tuấn Toàn" → "NT": the first letters of the first and the last word.
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let first = words.first().and_then(|w| w.chars().next());
    let last = words
        .last()
        .filter(|_| words.len() > 1)
        .and_then(|w| w.chars().next());
    first
        .into_iter()
        .chain(last)
        .flat_map(char::to_uppercase)
        .collect()
}

fn kind_label(k: HintKind) -> &'static str {
    match k {
        HintKind::Code => t("orders.hint_code"),
        HintKind::Maker => t("orders.hint_maker"),
        HintKind::Checker => t("orders.hint_checker"),
        HintKind::Note => t("orders.hint_note"),
    }
}

/// The lines under the box about the search that ran: too many matches, the store being built, a
/// temporary search that cannot find a person (the contract: `tim` of the answer).
pub fn tim_lines(tim: Option<&TimInfo>, people: bool) -> Vec<String> {
    let Some(tim) = tim else { return vec![] };
    tim.notes(people)
        .into_iter()
        .map(|n| match n {
            TimNote::Cut(total) => format!("Có {total} {}", t("orders.tim_cut")),
            TimNote::Indexing => t("orders.indexing_people").to_owned(),
            TimNote::TempPeople => t("orders.tim_temp").to_owned(),
        })
        .collect()
}

/// The rows of the hint list: the value, and at the right the field and how many orders have it.
pub fn hint_rows(s: &Suggest) -> Vec<Opt> {
    s.hints
        .iter()
        .enumerate()
        .map(|(i, h)| Opt {
            value: i.to_string(),
            label: h.value.clone(),
            icon: match h.kind {
                HintKind::Code => ICON_CODE,
                HintKind::Note => ICON_NOTE,
                _ => "",
            },
            badge: if h.kind.is_person() {
                initials(&h.value)
            } else {
                String::new()
            },
            hint: format!("{} · {}", kind_label(h.kind), h.count),
            ..Opt::default()
        })
        .collect()
}

/// The rows of the "@" list.
pub fn people_rows(p: &People) -> Vec<Opt> {
    p.list
        .iter()
        .enumerate()
        .map(|(i, x)| Opt {
            value: i.to_string(),
            label: x.name.clone(),
            badge: initials(&x.name),
            hint: x.count.to_string(),
            ..Opt::default()
        })
        .collect()
}

/// The search box. `search` is what the table is filtered by; the table follows it after the pause.
#[component]
pub fn SearchBox(source: String, side: Option<SideRun>, search: Signal<Search>) -> Element {
    let mut search = search;
    let typed = use_debounced(move || search.read().text.clone());
    let mut focused = use_signal(|| false);
    let mut focus_at = use_signal(|| 0u64);
    let mut dismissed = use_signal(|| false);
    let mut active = use_signal(|| 0usize);
    let mut input: Signal<Option<std::rc::Rc<MountedData>>> = use_signal(|| None);
    use_effect(|| {
        let _ = document::eval(CTRL_K);
    });
    let answer = use_resource(use_reactive!(|source, side| {
        let text = typed();
        async move {
            let side = side?;
            match at_token(&text) {
                Some((_, q)) => side
                    .call("tim-nguoi", suggest_stdin(&source, &q))
                    .await
                    .ok(),
                None if text.trim().is_empty() => None,
                None => side
                    .call("tim-goi-y", suggest_stdin(&source, &text))
                    .await
                    .ok(),
            }
        }
    }));
    let text = search.read().text.clone();
    let at = at_token(&text);
    let answer = (*answer.read()).clone().flatten();
    // The list that fits what is typed now; an answer to an older text of the other kind is left out.
    let (rows, hints, mark, loading) = match (&at, answer) {
        (Some((_, q)), Some(Side::People(p))) => (people_rows(&p), vec![], q.clone(), false),
        (None, Some(Side::Suggest(s))) => (
            hint_rows(&s),
            s.hints.clone(),
            text.trim().to_owned(),
            s.loading,
        ),
        _ => (vec![], vec![], String::new(), false),
    };
    let people_names: Vec<String> = if at.is_some() {
        rows.iter().map(|r| r.label.clone()).collect()
    } else {
        vec![]
    };
    let n = rows.len();
    let open = focused() && !dismissed() && (n > 0 || loading) && !text.trim().is_empty();
    let at_row = active().min(n.saturating_sub(1));
    let pick = use_callback(move |i: usize| {
        if let Some(name) = people_names.get(i) {
            search.write().add_person(name);
        } else if let Some(h) = hints.get(i) {
            let h: Hint = h.clone();
            search.write().pick(&h);
        }
        dismissed.set(true);
        spawn(async move {
            if let Some(e) = input() {
                let _ = e.set_focus(true).await;
            }
        });
    });
    let people = search.read().people.clone();
    rsx! {
        div { class: "relative min-w-0 max-w-md flex-1",
            div {
                role: "search",
                class: "flex min-h-8 min-w-0 items-center gap-2 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-2 focus-within:border-[var(--accent-c)]",
                svg {
                    class: "h-4 w-4 shrink-0 text-[var(--text-muted)]",
                    view_box: "0 0 24 24",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "2",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    "aria-hidden": "true",
                    path { d: ICON_SEARCH }
                }
                for p in people.iter() {
                    span {
                        key: "{p}",
                        class: "ahw-pop inline-flex shrink-0 items-center gap-1 rounded-lg px-1.5 text-xs font-medium",
                        style: "background:color-mix(in srgb,#8b5cf6 22%,transparent);color:color-mix(in srgb,#8b5cf6 70%,var(--text))",
                        "data-role": "orders-search-chip",
                        "{p}"
                        button {
                            r#type: "button",
                            class: "rounded-lg px-0.5 leading-none hover:bg-[var(--hover-bg)]",
                            title: t("orders.chip_remove"),
                            "aria-label": format!("{} {p}", t("orders.chip_remove")),
                            tabindex: "-1",
                            onclick: {
                                let p = p.clone();
                                move |_| search.write().people.retain(|x| *x != p)
                            },
                            "×"
                        }
                    }
                }
                input {
                    id: "orders-search",
                    r#type: "text",
                    role: "combobox",
                    class: "h-8 min-w-0 flex-1 bg-transparent text-sm outline-none focus-visible:outline-none",
                    placeholder: if people.is_empty() { t("orders.search_hint") } else { "" },
                    "aria-label": t("orders.search"),
                    "aria-expanded": open.to_string(),
                    "aria-controls": "orders-search-list",
                    "aria-autocomplete": "list",
                    "aria-activedescendant": if open && n > 0 { format!("orders-search-list-opt-{at_row}") } else { String::new() },
                    autocomplete: "off",
                    "data-role": "orders-search",
                    value: text.clone(),
                    onmounted: move |e| input.set(Some(e.data())),
                    onfocus: move |_| {
                        let k = focus_at().wrapping_add(1);
                        focus_at.set(k);
                        focused.set(true);
                    },
                    onblur: move |_| {
                        let k = focus_at().wrapping_add(1);
                        focus_at.set(k);
                        spawn(async move {
                            tokio::time::sleep(Duration::from_millis(150)).await;
                            if *focus_at.peek() == k {
                                focused.set(false);
                            }
                        });
                    },
                    oninput: move |e| {
                        search.write().text = e.value();
                        dismissed.set(false);
                        active.set(0);
                    },
                    onkeydown: move |e: KeyboardEvent| {
                        if e.key() == Key::Backspace {
                            if search.write().backspace() {
                                e.prevent_default();
                            }
                            return;
                        }
                        // Home and End stay with the input (the caret); only these keys are the list's.
                        if !matches!(e.key(), Key::ArrowUp | Key::ArrowDown | Key::Enter | Key::Escape | Key::Tab) {
                            return;
                        }
                        match key_act_with(&e.key(), at_row, n, true, true, true) {
                            Act::Move(i) if open => {
                                e.prevent_default();
                                active.set(i);
                            }
                            Act::Pick if open && n > 0 => {
                                e.prevent_default();
                                pick.call(at_row);
                            }
                            Act::Close if open => {
                                e.prevent_default();
                                e.stop_propagation();
                                dismissed.set(true);
                            }
                            _ => {}
                        }
                    },
                }
                kbd { class: "shrink-0 rounded-lg border border-[var(--border-c)] px-1.5 text-xs text-[var(--text-muted)]", "aria-hidden": "true", "Ctrl K" }
            }
            ListPanel {
                id: "orders-search-list",
                options: rows,
                active,
                open,
                selected: None,
                label: if at.is_some() { t("orders.people_list") } else { t("orders.search_list") },
                mark,
                heading: if loading { t("orders.indexing") } else { "" },
                enter: true,
                on_pick: move |i: usize| pick.call(i),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::plugin_tim::Person;

    #[derive(Props, Clone, PartialEq)]
    struct P {
        search: Search,
    }

    #[allow(non_snake_case)]
    fn Root(p: P) -> Element {
        let search = use_signal(|| p.search.clone());
        rsx! { SearchBox { source: "Đơn hàng".to_owned(), search } }
    }

    fn html(search: Search) -> String {
        let mut dom = VirtualDom::new_with_props(Root, P { search });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn hints(n: usize) -> Suggest {
        Suggest {
            hints: (0..n)
                .map(|i| Hint {
                    kind: if i % 2 == 0 {
                        HintKind::Maker
                    } else {
                        HintKind::Code
                    },
                    value: format!("Nguyễn {i}"),
                    count: 12,
                })
                .collect(),
            loading: false,
        }
    }

    /// BG-132: the box: a combobox with the closed state, the placeholder "Tìm kiếm" and "Ctrl K", 8 px
    /// corners; no `disabled`, no plugin needed to draw it.
    #[test]
    fn bg_132_the_box() {
        let s = html(Search::default());
        for want in [
            "role=\"search\"",
            "role=\"combobox\"",
            "aria-expanded=\"false\"",
            "aria-controls=\"orders-search-list\"",
            "placeholder=\"Tìm kiếm\"",
            "Ctrl K",
            "rounded-lg",
            "id=\"orders-search\"",
            "id=\"orders-search-list\"",
        ] {
            assert!(s.contains(want), "missing {want}");
        }
        assert!(!s.contains("disabled"));
        assert!(!s.contains("Đang lập chỉ mục"));
    }

    /// BG-133: a chip for a person, with a way to take it off; the placeholder gives way to it.
    #[test]
    fn bg_133_chips() {
        let s = html(Search {
            text: String::new(),
            people: vec!["Trần Hùng".into()],
        });
        assert!(s.contains("data-role=\"orders-search-chip\"") && s.contains("Trần Hùng"));
        assert!(s.contains("aria-label=\"Bỏ Trần Hùng\""));
        assert!(s.contains("ahw-pop"));
        assert!(!s.contains("placeholder=\"Tìm kiếm\""));
    }

    /// BG-134: the hint rows: field and number of orders at the right, initials for a person, an icon for
    /// a code; at most the six the plugin gave.
    #[test]
    fn bg_134_hint_rows() {
        let rows = hint_rows(&hints(6));
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0].hint, "Người triển khai · 12");
        assert_eq!(rows[1].hint, "Mã đơn · 12");
        assert_eq!(rows[0].badge, "N0");
        assert!(rows[0].icon.is_empty() && !rows[1].icon.is_empty());
        let p = people_rows(&People {
            list: vec![Person {
                name: "Nguyễn Tuấn Toàn".into(),
                count: 3,
            }],
        });
        assert_eq!((p[0].badge.as_str(), p[0].hint.as_str()), ("NT", "3"));
        assert_eq!(initials("an"), "A");
        assert_eq!(initials("  "), "");
    }

    /// BG-135: the list: the matched letters in bold even without marks, ↵ on the active row, `listbox` role;
    /// the store being built is said at the top.
    #[test]
    fn bg_135_the_list() {
        #[derive(Props, Clone, PartialEq)]
        struct L {
            loading: bool,
        }
        #[allow(non_snake_case)]
        fn Open(p: L) -> Element {
            let active = use_signal(|| 0usize);
            let mut s = hints(3);
            s.loading = p.loading;
            rsx! {
                ListPanel {
                    id: "orders-search-list",
                    options: hint_rows(&s),
                    active,
                    open: true,
                    selected: None,
                    mark: "ngu",
                    heading: if p.loading { t("orders.indexing") } else { "" },
                    enter: true,
                    on_pick: |_| {},
                }
            }
        }
        let render = |loading| {
            let mut dom = VirtualDom::new_with_props(Open, L { loading });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let s = render(false);
        assert!(s.contains("role=\"listbox\"") && s.contains("<b class=\"font-bold\">Ngu</b>"));
        assert_eq!(s.matches("↵").count(), 1);
        assert!(!s.contains("Đang lập chỉ mục"));
        assert!(render(true).contains("Đang lập chỉ mục…"));
    }

    /// BG-136: Ctrl K is wired to the box; the pause is 150 ms.
    #[test]
    fn bg_136_ctrl_k_and_the_pause() {
        assert!(CTRL_K.contains("'orders-search'") && CTRL_K.contains("=== 'k'"));
        assert_eq!(DEBOUNCE_MS, 150);
    }

    /// BG-146: what the plugin said about the search is shown under the box: too many matches, the store
    /// being built, a temporary search with a person chip; nothing without `tim`.
    #[test]
    fn bg_146_tim_lines() {
        let tim = TimInfo {
            total: 640,
            cut: true,
            temp: true,
            loading: true,
        };
        let lines = tim_lines(Some(&tim), true);
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("Có 640 đơn khớp, chỉ hiện 500"));
        assert_eq!(lines[1], "Đang lập chỉ mục: chưa tìm được theo tên người");
        assert!(lines[2].contains("chip người"));
        assert_eq!(tim_lines(Some(&tim), false).len(), 2);
        assert!(tim_lines(None, true).is_empty());
        assert!(tim_lines(Some(&TimInfo::default()), true).is_empty());
    }

    /// BG-147: the hint list is taller and wider than a menu (the sample: rows of 40 px).
    #[test]
    fn bg_147_tall_list() {
        #[allow(non_snake_case)]
        fn Open() -> Element {
            let active = use_signal(|| 0usize);
            rsx! {
                ListPanel { id: "x", options: hint_rows(&hints(2)), active, open: true, selected: None, enter: true, on_pick: |_| {} }
            }
        }
        let mut dom = VirtualDom::new(Open);
        dom.rebuild_in_place();
        let s = dioxus_ssr::render(&dom);
        assert!(s.contains("h-10") && !s.contains("h-8"));
        assert!(s.contains("min-w-[min(26rem"));
        assert!(s.contains("translateY(0px)"));
    }
}
