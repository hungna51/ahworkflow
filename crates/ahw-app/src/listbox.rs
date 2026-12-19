//! G14 v2 item 25: the shared drop-down list of the plugin screen (view selector now; Group and Sort
//! menus, search suggestions, form selects and @ lists later). This is the **single-select list**;
//! the multi-select label grid (principle 1.3) is a separate variant, due with the forms of G16
//! (no code yet: it will take the same `Opt` rows and report a set of values through its own callback).
//!
//! Lucian UX/UI Prompt #031 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#031
//! Timings and curves are kept from the sample (spring open 0.4 s, bar 0.35 s, rows 35 ms apart);
//! colours come from the theme variables, corners are 8 px, motion is off under `prefers-reduced-motion`.

use std::rc::Rc;
use std::time::{Duration, Instant};

use dioxus::prelude::*;

/// One row: the value reported on choose and the text shown.
#[derive(Clone, PartialEq)]
pub struct Opt {
    pub value: String,
    pub label: String,
}

/// Row height in px; the selection bar moves by this step.
const ROW: usize = 32;
/// Gap between rows entering, in ms.
const STAGGER: usize = 35;
/// A pause longer than this starts a new type-ahead word.
const TYPE_PAUSE: Duration = Duration::from_millis(600);
const SPRING: &str = "ease-[cubic-bezier(.34,1.45,.64,1)]";

// shortcut: precomposed Vietnamese letters only (no combining marks), enough for the data here.
const FOLD: [(&str, char); 7] = [
    ("àáạảãâầấậẩẫăằắặẳẵ", 'a'),
    ("èéẹẻẽêềếệểễ", 'e'),
    ("ìíịỉĩ", 'i'),
    ("òóọỏõôồốộổỗơờớợởỡ", 'o'),
    ("ùúụủũưừứựửữ", 'u'),
    ("ỳýỵỷỹ", 'y'),
    ("đ", 'd'),
];

/// Lower case without Vietnamese marks; one char in, one char out so indexes stay aligned.
fn fold_char(c: char) -> char {
    let l = c.to_lowercase().next().unwrap_or(c);
    FOLD.iter()
        .find(|(s, _)| s.contains(l))
        .map_or(l, |&(_, base)| base)
}

fn fold(s: &str) -> Vec<char> {
    s.chars().map(fold_char).collect()
}

/// Where `query` first occurs in `label`, ignoring case and marks: char range `(start, end)`.
pub fn match_span(label: &str, query: &str) -> Option<(usize, usize)> {
    let (l, q) = (fold(label), fold(query));
    if q.is_empty() || q.len() > l.len() {
        return None;
    }
    (0..=l.len() - q.len())
        .find(|&i| l[i..i + q.len()] == q[..])
        .map(|i| (i, i + q.len()))
}

/// `label` cut into (before, matched, after) around the match of `query`.
pub fn split_match(label: &str, query: &str) -> (String, String, String) {
    let Some((a, b)) = match_span(label, query) else {
        return (label.to_owned(), String::new(), String::new());
    };
    let part = |from: usize, to: usize| label.chars().skip(from).take(to - from).collect();
    (part(0, a), part(a, b), part(b, label.chars().count()))
}

/// The first row whose label starts with `typed` (marks and case ignored).
pub fn type_ahead(labels: &[&str], typed: &str) -> Option<usize> {
    let q = fold(typed);
    (!q.is_empty())
        .then(|| labels.iter().position(|l| fold(l).starts_with(&q)))
        .flatten()
}

/// What a key does to an open list.
#[derive(Debug, PartialEq)]
pub enum Act {
    /// The active row becomes this one.
    Move(usize),
    /// Choose the active row.
    Pick,
    /// Close and give the focus back to the trigger.
    Close,
    /// Close, the focus moves on (Tab).
    Leave,
    /// A letter for type-ahead.
    Char(char),
    None,
}

/// The key table: ↑↓ stop at the ends, Home, End, Enter, Esc, Tab; a space picks unless a word is being typed.
pub fn key_act(key: &Key, active: usize, n: usize, typing: bool) -> Act {
    if n == 0 {
        return Act::None;
    }
    match key {
        Key::ArrowDown => Act::Move((active + 1).min(n - 1)),
        Key::ArrowUp => Act::Move(active.saturating_sub(1)),
        Key::Home => Act::Move(0),
        Key::End => Act::Move(n - 1),
        Key::Enter => Act::Pick,
        Key::Escape => Act::Close,
        Key::Tab => Act::Leave,
        Key::Character(s) => match s.chars().next() {
            Some(' ') if !typing => Act::Pick,
            Some(c) if s.chars().count() == 1 => Act::Char(c),
            _ => Act::None,
        },
        _ => Act::None,
    }
}

/// A label with the part that matches `mark` in bold.
#[component]
fn Label(text: String, mark: String) -> Element {
    let (a, b, c) = split_match(&text, &mark);
    rsx! {
        "{a}"
        if !b.is_empty() {
            b { class: "font-bold", "{b}" }
        }
        "{c}"
    }
}

/// Single-select drop-down. `id` must be unique on the screen (it builds the ARIA ids). `end` right-aligns
/// the list to the trigger (use it for triggers at the right edge); the list never grows past the window.
/// `mark` is the text to show in bold inside the rows. `start_open` draws it open (first paint, tests).
#[component]
pub fn Listbox(
    id: String,
    label: String,
    options: Vec<Opt>,
    selected: String,
    on_select: EventHandler<String>,
    #[props(default)] data_role: String,
    #[props(default)] mark: String,
    #[props(default)] end: bool,
    #[props(default)] start_open: bool,
) -> Element {
    let n = options.len();
    let sel = options
        .iter()
        .position(|o| o.value == selected)
        .unwrap_or(0);
    let mut open = use_signal(|| start_open);
    let mut active = use_signal(|| sel);
    let mut typed = use_signal(|| (String::new(), Instant::now()));
    let mut list_el: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let mut btn_el: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let (is_open, at) = (open(), active().min(n.saturating_sub(1)));
    let current = options
        .get(sel)
        .map(|o| o.label.clone())
        .unwrap_or_default();
    let opt_id = |i: usize| format!("{id}-opt-{i}");

    let focus = move |el: Signal<Option<Rc<MountedData>>>| {
        spawn(async move {
            if let Some(e) = el() {
                let _ = e.set_focus(true).await;
            }
        });
    };
    let mut show = move || {
        active.set(sel);
        open.set(true);
        focus(list_el);
    };
    let mut choose = move |v: String| {
        on_select.call(v);
        open.set(false);
        focus(btn_el);
    };
    let values: Vec<String> = options.iter().map(|o| o.value.clone()).collect();
    let labels: Vec<String> = options.iter().map(|o| o.label.clone()).collect();

    let place = if end { "right-0" } else { "left-0" };
    let list_cls = format!(
        "absolute {place} top-full z-40 mt-2 min-w-full w-max max-w-[min(20rem,calc(100vw-1rem))] origin-top rounded-lg bg-[var(--surface)] p-1.5 shadow-lg ring-1 ring-[var(--border-c)] outline-none transition-[opacity,transform] duration-[400ms] {SPRING} motion-reduce:transition-none {}",
        if is_open {
            "opacity-100"
        } else {
            "pointer-events-none -translate-y-1.5 scale-y-90 opacity-0"
        }
    );

    rsx! {
        div { class: "relative inline-block",
            if is_open {
                div { class: "fixed inset-0 z-30", "aria-hidden": "true", onclick: move |_| open.set(false) }
            }
            button {
                r#type: "button",
                class: "flex h-8 items-center gap-1.5 rounded-lg border border-[var(--border-c)] px-3 text-sm font-medium hover:bg-[var(--hover-bg)] focus-visible:border-[var(--accent-c)]",
                title: label.clone(),
                "aria-label": label.clone(),
                "aria-haspopup": "listbox",
                "aria-expanded": is_open.to_string(),
                "aria-controls": "{id}",
                "data-role": data_role,
                onmounted: move |e| btn_el.set(Some(e.data())),
                onclick: move |_| if is_open { open.set(false) } else { show() },
                onkeydown: move |e: KeyboardEvent| {
                    if matches!(e.key(), Key::ArrowDown | Key::ArrowUp) {
                        e.prevent_default();
                        show();
                    }
                },
                span { "{current}" }
                svg {
                    class: format!(
                        "h-4 w-4 shrink-0 text-[var(--text-muted)] transition-transform duration-[450ms] {SPRING} motion-reduce:transition-none {}",
                        if is_open { "rotate-180" } else { "" }
                    ),
                    view_box: "0 0 24 24",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "2.2",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    "aria-hidden": "true",
                    path { d: "m6 9 6 6 6-6" }
                }
            }
            ul {
                id: "{id}",
                role: "listbox",
                class: list_cls,
                tabindex: "-1",
                "aria-label": label.clone(),
                "aria-hidden": (!is_open).to_string(),
                "aria-activedescendant": if is_open && n > 0 { opt_id(at) } else { String::new() },
                onmounted: move |e| list_el.set(Some(e.data())),
                onkeydown: {
                    move |e: KeyboardEvent| {
                        if e.modifiers().intersects(Modifiers::CONTROL | Modifiers::META) {
                            return;
                        }
                        let typing = !typed().0.is_empty() && typed().1.elapsed() < TYPE_PAUSE;
                        match key_act(&e.key(), at, n, typing) {
                            Act::Move(i) => {
                                e.prevent_default();
                                active.set(i);
                            }
                            Act::Pick => {
                                e.prevent_default();
                                if let Some(v) = values.get(at) {
                                    choose(v.clone());
                                }
                            }
                            Act::Close => {
                                e.prevent_default();
                                open.set(false);
                                focus(btn_el);
                            }
                            Act::Leave => open.set(false),
                            Act::Char(c) => {
                                e.prevent_default();
                                let mut word = if typing { typed().0 } else { String::new() };
                                word.push(c);
                                let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                                if let Some(i) = type_ahead(&refs, &word) {
                                    active.set(i);
                                }
                                typed.set((word, Instant::now()));
                            }
                            Act::None => {}
                        }
                    }
                },
                // The bar slides to the active row, whether the mouse or the keys put it there.
                li {
                    class: format!("pointer-events-none absolute inset-x-1.5 top-1.5 h-8 rounded-lg bg-[var(--hover-bg)] transition-transform duration-[350ms] {SPRING} motion-reduce:transition-none"),
                    style: "transform: translateY({at * ROW}px)",
                    "aria-hidden": "true",
                    role: "presentation",
                    "data-role": "listbox-bar",
                }
                for (i, o) in options.iter().enumerate() {
                    li {
                        key: "{o.value}",
                        id: opt_id(i),
                        role: "option",
                        "aria-selected": (i == sel).to_string(),
                        class: format!(
                            "relative flex h-8 cursor-pointer items-center whitespace-nowrap rounded-lg px-2.5 text-sm transition-[opacity,transform] duration-[400ms] {SPRING} motion-reduce:transition-none {} {}",
                            if i == sel { "font-semibold text-[var(--accent-c)]" } else { "font-medium" },
                            if is_open { "translate-y-0 opacity-100" } else { "-translate-y-1.5 opacity-0" }
                        ),
                        style: format!("transition-delay: {}ms", if is_open { i * STAGGER } else { 0 }),
                        onmouseenter: move |_| active.set(i),
                        onclick: {
                            let v = o.value.clone();
                            move |_| choose(v.clone())
                        },
                        Label { text: o.label.clone(), mark: mark.clone() }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Vec<Opt> {
        [("all", "ALL"), ("tien-do", "Tiến độ"), ("don", "Đơn gấp")]
            .map(|(v, l)| Opt {
                value: v.into(),
                label: l.into(),
            })
            .to_vec()
    }

    fn html(selected: &str, open: bool, mark: &str, end: bool) -> String {
        #[component]
        fn Root(selected: String, open: bool, mark: String, end: bool) -> Element {
            rsx! {
                Listbox {
                    id: "vw",
                    label: "Chế độ xem",
                    options: opts(),
                    selected,
                    on_select: |_| {},
                    data_role: "orders-view",
                    mark,
                    end,
                    start_open: open,
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(
            Root,
            RootProps {
                selected: selected.into(),
                open,
                mark: mark.into(),
                end,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// BG-87: matching ignores case and Vietnamese marks, and says where the match is.
    #[test]
    fn bg_87_matching_ignores_case_and_marks() {
        assert_eq!(match_span("Nguyễn Văn Đức", "nguyen"), Some((0, 6)));
        assert_eq!(match_span("Nguyễn Văn Đức", "duc"), Some((11, 14)));
        assert_eq!(match_span("Đơn gấp", "DON"), Some((0, 3)));
        assert_eq!(match_span("ALL", ""), None);
        assert_eq!(match_span("ALL", "xyz"), None);
        assert_eq!(match_span("ab", "abc"), None);
        assert_eq!(
            split_match("Người check", "ngu"),
            (String::new(), "Ngư".into(), "ời check".into())
        );
        assert_eq!(
            split_match("Tiến độ", "do"),
            ("Tiến ".into(), "độ".into(), String::new())
        );
        assert_eq!(
            split_match("ALL", "zz"),
            ("ALL".into(), String::new(), String::new())
        );
    }

    /// BG-88: type-ahead jumps to the first row that starts with the typed word.
    #[test]
    fn bg_88_type_ahead_jumps_to_the_first_row_starting_with_the_word() {
        let l = ["ALL", "Tiến độ", "Đơn gấp"];
        assert_eq!(type_ahead(&l, "t"), Some(1));
        assert_eq!(type_ahead(&l, "tien d"), Some(1));
        assert_eq!(type_ahead(&l, "d"), Some(2));
        assert_eq!(type_ahead(&l, "q"), None);
        assert_eq!(type_ahead(&l, ""), None);
    }

    /// BG-89: the key table of the open list.
    #[test]
    fn bg_89_keys_move_pick_close_and_type() {
        let k = |key: Key, at: usize| key_act(&key, at, 3, false);
        assert_eq!(k(Key::ArrowDown, 0), Act::Move(1));
        assert_eq!(k(Key::ArrowDown, 2), Act::Move(2));
        assert_eq!(k(Key::ArrowUp, 1), Act::Move(0));
        assert_eq!(k(Key::ArrowUp, 0), Act::Move(0));
        assert_eq!(k(Key::Home, 2), Act::Move(0));
        assert_eq!(k(Key::End, 0), Act::Move(2));
        assert_eq!(k(Key::Enter, 1), Act::Pick);
        assert_eq!(k(Key::Escape, 1), Act::Close);
        assert_eq!(k(Key::Tab, 1), Act::Leave);
        assert_eq!(k(Key::Character(" ".into()), 1), Act::Pick);
        assert_eq!(
            key_act(&Key::Character(" ".into()), 1, 3, true),
            Act::Char(' ')
        );
        assert_eq!(k(Key::Character("t".into()), 0), Act::Char('t'));
        assert_eq!(k(Key::F1, 0), Act::None);
        assert_eq!(key_act(&Key::ArrowDown, 0, 0, false), Act::None);
    }

    /// BG-90: closed, the trigger and the list carry the ARIA of a listbox.
    #[test]
    fn bg_90_the_closed_list_has_the_aria_of_a_listbox() {
        let h = html("all", false, "", false);
        assert!(
            h.contains("aria-haspopup=\"listbox\"") && h.contains("aria-expanded=\"false\""),
            "{h}"
        );
        assert!(
            h.contains("aria-controls=\"vw\"") && h.contains("id=\"vw\""),
            "{h}"
        );
        assert!(
            h.contains("role=\"listbox\"") && h.contains("aria-hidden=\"true\""),
            "{h}"
        );
        assert_eq!(h.matches("role=\"option\"").count(), 3, "{h}");
        assert!(
            h.contains("aria-selected=\"true\"")
                && h.matches("aria-selected=\"false\"").count() == 2,
            "{h}"
        );
        assert!(
            h.contains("data-role=\"orders-view\"") && h.contains(">ALL<"),
            "{h}"
        );
        assert!(
            !h.contains("fixed inset-0"),
            "no backdrop while closed: {h}"
        );
        crate::a11y::assert_controls_named(&h);
    }

    /// BG-91: open, the trigger says so, the caret turns, the active row is named, the bar sits on it and the rows enter 35 ms apart.
    #[test]
    fn bg_91_the_open_list_names_the_active_row_and_staggers_the_rows() {
        let h = html("tien-do", true, "", false);
        assert!(
            h.contains("aria-expanded=\"true\"") && h.contains("rotate-180"),
            "{h}"
        );
        assert!(
            h.contains("aria-activedescendant=\"vw-opt-1\"") && h.contains("id=\"vw-opt-1\""),
            "{h}"
        );
        assert!(
            h.contains("translateY(32px)"),
            "bar on the selected row: {h}"
        );
        for ms in ["0ms", "35ms", "70ms"] {
            assert!(h.contains(&format!("transition-delay: {ms}")), "{ms}: {h}");
        }
        assert!(h.contains("fixed inset-0"), "a click outside closes: {h}");
        assert!(h.contains("aria-hidden=\"false\""), "{h}");
    }

    /// BG-92: the spring, the 8 px corners, the theme colours and the reduced-motion switch.
    #[test]
    fn bg_92_spring_corners_theme_and_reduced_motion() {
        let h = html("all", true, "", true);
        let (list, bar) = (
            &h[h.find("<ul").unwrap()..],
            &h[h.find("listbox-bar").unwrap() - 300..],
        );
        assert!(
            list.contains("cubic-bezier(.34,1.45,.64,1)") && list.contains("duration-[400ms]"),
            "{list}"
        );
        assert!(bar.contains("duration-[350ms]"), "{bar}");
        // Every moving part switches its transition off.
        let moving = h.matches("transition-").count();
        let calm = h.matches("motion-reduce:transition-none").count();
        assert!(
            moving > 0 && moving >= calm && calm >= 4,
            "{moving} vs {calm}: {h}"
        );
        assert!(
            h.contains("rounded-lg") && !h.contains("rounded-full") && !h.contains("rounded-xl"),
            "{h}"
        );
        assert!(
            h.contains("var(--surface)") && h.contains("var(--hover-bg)"),
            "{h}"
        );
        assert!(!h.contains("#"), "no raw colours: {h}");
        // Right-aligned to the trigger, never wider than the window.
        assert!(h.contains("right-0") && h.contains("100vw"), "{h}");
        assert!(html("all", false, "", false).contains("left-0"));
    }

    /// BG-93: the matched text is bold, also when it matches without marks.
    #[test]
    fn bg_93_the_matched_text_is_bold() {
        let h = html("all", true, "tien", false);
        assert!(h.contains("<b class=\"font-bold\">Tiến</b> độ"), "{h}");
        assert_eq!(html("all", true, "", false).matches("<b ").count(), 0);
    }
}
