//! G14 v2 A3 item 7: the Filters panel of the Orders tab. 288 px on the right; the head stays while the
//! sections scroll. One section per column that can be filtered; values of one column are OR, columns are
//! AND (the plugin runs the filter on SharePoint). The text of the panel is English, as in Microsoft Lists.

use std::collections::{BTreeMap, BTreeSet};

use ahw_core::plugin_bang::{ColDef, Orders, Query, Rel};
use ahw_core::plugin_tab::{Cell, FieldKind, More, Rgb};
use dioxus::prelude::*;

use crate::plugin_form::pill;
use crate::strings::t;

/// Values shown before "See all".
const FIRST: usize = 5;
/// Not a value of the column: the signed-in user, which the plugin resolves (`@Me` of the contract).
pub const ME: &str = "@Me";

/// One value a column can be filtered by: what is sent, and the colour of a choice.
#[derive(Debug, Clone, PartialEq)]
pub struct Val {
    pub value: String,
    pub color: Option<Rgb>,
}

fn val(value: &str, color: Option<Rgb>) -> Val {
    Val {
        value: value.to_owned(),
        color,
    }
}

/// The labels in the cells of a column of the loaded rows (the data rows only), in order of first sight.
fn row_values(o: &Orders, more: &More, col: &str) -> Vec<String> {
    let Some(at) = o.shown_at(col) else {
        return vec![];
    };
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (r, row) in o.rows.iter().enumerate() {
        if more.group.get(r).is_some_and(Option::is_some) {
            continue;
        }
        let labels: Vec<String> = match more.cells.get(r).and_then(|c| c.get(at)) {
            Some(Cell::Pills { items, .. } | Cell::People { items, .. }) => {
                items.iter().map(|p| p.label.clone()).collect()
            }
            _ => row.get(at).cloned().into_iter().collect(),
        };
        for l in labels.into_iter().filter(|l| !l.trim().is_empty()) {
            if seen.insert(l.clone()) {
                out.push(l);
            }
        }
    }
    out
}

/// The values of a column: what the plugin listed over the whole list (`gia_tri_cot`), or, when it did not,
/// the loaded rows and then the ones seen before in this source.
fn merged(
    o: &Orders,
    more: &More,
    c: &ColDef,
    seen: &BTreeMap<String, Vec<String>>,
) -> Vec<String> {
    if let Some(all) = o.col_values.get(&c.name).filter(|v| !v.is_empty()) {
        return all.clone();
    }
    let mut v = row_values(o, more, &c.name);
    for s in seen.get(&c.name).into_iter().flatten() {
        if !v.contains(s) {
            v.push(s.clone());
        }
    }
    v
}

/// What the loaded rows show of each column that is offered by its values (not a choice).
pub fn collect_seen(o: &Orders, more: &More) -> BTreeMap<String, Vec<String>> {
    (o.cols.iter())
        .filter(|c| !matches!(c.kind, FieldKind::Choice | FieldKind::MultiChoice) && filterable(c))
        .map(|c| (c.name.clone(), row_values(o, more, &c.name)))
        .collect()
}

/// The values to offer for a column: the labels of a choice (from SharePoint), "@Me" then the people of the
/// loaded rows, or the values of the loaded rows. A value that is ticked stays, even when no row has it now.
pub fn values_of(
    o: &Orders,
    more: &More,
    c: &ColDef,
    seen: &BTreeMap<String, Vec<String>>,
) -> Vec<Val> {
    let mut out: Vec<Val> = match c.kind {
        FieldKind::Choice | FieldKind::MultiChoice => {
            c.choices.iter().map(|p| val(&p.label, p.color)).collect()
        }
        FieldKind::Person => {
            let mut v = vec![val(ME, None)];
            v.extend(merged(o, more, c, seen).iter().map(|l| val(l, None)));
            v
        }
        _ => {
            let mut v = merged(o, more, c, seen);
            if matches!(
                c.kind,
                FieldKind::Date | FieldKind::DateTime | FieldKind::Number
            ) {
                v.sort();
            }
            v.iter().map(|l| val(l, None)).collect()
        }
    };
    if let Some(ahw_core::plugin_bang::Filter::Values(ticked)) = o.applied.filter.get(&c.name) {
        let missing: Vec<Val> = (ticked.iter())
            .filter(|t| !out.iter().any(|v| &v.value == *t))
            .map(|t| val(t, None))
            .collect();
        out.extend(missing);
    }
    out
}

/// The first column whose values over the whole list Filters has not asked for yet (not a choice: its
/// labels come with the column; only the columns the table shows, so a list with dozens of system columns
/// does not start dozens of plugin runs).
pub fn pending_values(o: &Orders) -> Option<String> {
    (o.cols.iter())
        .find(|c| {
            !matches!(c.kind, FieldKind::Choice | FieldKind::MultiChoice)
                && filterable(c)
                && o.shown_at(&c.name).is_some()
                && !o.col_values.contains_key(&c.name)
        })
        .map(|c| c.name.clone())
}

/// A column the panel has a section for: the long text has no filter (G14 item 7.2).
fn filterable(c: &ColDef) -> bool {
    !matches!(c.kind, FieldKind::Multiline | FieldKind::Files)
}

/// The initials of a person: first letters of the last two words, capitals.
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let from = words.len().saturating_sub(2);
    (words[from..].iter())
        .filter_map(|w| w.chars().next())
        .flat_map(char::to_uppercase)
        .collect()
}

fn rel_label(r: Rel) -> &'static str {
    match r {
        Rel::Overdue => t("orders.rel_overdue"),
        Rel::Today => t("orders.rel_today"),
        Rel::Week => t("orders.rel_week"),
    }
}

pub(crate) fn chevron(open: bool) -> Element {
    rsx! {
        svg {
            class: format!("h-4 w-4 shrink-0 text-[var(--text-muted)] transition-transform motion-reduce:transition-none {}", if open { "rotate-90" } else { "" }),
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2.2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            path { d: "m9 6 6 6-6 6" }
        }
    }
}

const ROW: &str =
    "flex cursor-pointer items-center gap-2 px-3 py-1 text-sm hover:bg-[var(--hover-bg)]";
const HEAD_BTN: &str = "flex h-7 items-center justify-center text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)] disabled:cursor-not-allowed disabled:opacity-40";

#[component]
pub fn FiltersPanel(
    orders: Orders,
    more: More,
    /// The values seen in this source so far, by column (see `OrdersScreen`).
    #[props(default)]
    seen: BTreeMap<String, Vec<String>>,
    disabled: bool,
    on_change: EventHandler<Query>,
    on_clear: EventHandler<()>,
    on_close: EventHandler<()>,
) -> Element {
    let mut folded: Signal<BTreeSet<String>> = use_signal(BTreeSet::new);
    let mut all: Signal<BTreeSet<String>> = use_signal(BTreeSet::new);
    let cols: Vec<&ColDef> = orders.cols.iter().filter(|c| filterable(c)).collect();
    let on = orders.applied.filters_on();
    let count = orders.total.map_or_else(
        || crate::plugin_bang::data_rows(&orders, &more),
        |n| n as usize,
    );
    let none_open = cols.iter().all(|c| folded().contains(&c.name));
    let names: Vec<String> = cols.iter().map(|c| c.name.clone()).collect();
    rsx! {
        aside {
            class: "flex min-h-0 w-72 shrink-0 flex-col overflow-y-auto rounded-lg border border-[var(--border-c)] bg-[var(--surface)] max-sm:absolute max-sm:right-0 max-sm:top-0 max-sm:z-20 max-sm:max-w-full max-sm:shadow-lg",
            style: "max-height:100%",
            "aria-label": t("orders.filters"),
            "data-role": "orders-filters-panel",
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    on_close.call(());
                }
            },
            // The head is solid and stays on top while the sections scroll under it.
            div { class: "sticky top-0 z-10 flex flex-col gap-1 border-b border-[var(--border-c)] bg-[var(--surface)] px-3 py-2", "data-role": "orders-filters-head",
                div { class: "flex items-center justify-between",
                    h2 { class: "text-sm font-semibold", "Filters" }
                    div { class: "flex items-center gap-1",
                        button {
                            r#type: "button",
                            class: format!("{HEAD_BTN} w-7 rounded-lg"),
                            title: if none_open { "Expand all" } else { "Collapse all" },
                            "aria-label": if none_open { "Expand all" } else { "Collapse all" },
                            "data-role": "orders-filters-fold",
                            onclick: move |_| {
                                if none_open {
                                    folded.set(BTreeSet::new());
                                } else {
                                    folded.set(names.iter().cloned().collect());
                                }
                            },
                            svg {
                                class: "h-4 w-4",
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "2",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                                "aria-hidden": "true",
                                path { d: if none_open { "m7 9 5-5 5 5M7 15l5 5 5-5" } else { "m7 4 5 5 5-5M7 20l5-5 5 5" } }
                            }
                        }
                        button {
                            r#type: "button",
                            class: format!("{HEAD_BTN} w-7 rounded-full"),
                            title: "Close",
                            "aria-label": "Close",
                            "data-role": "orders-filters-close",
                            onmounted: move |e| async move {
                                let _ = e.set_focus(true).await;
                            },
                            onclick: move |_| on_close.call(()),
                            svg {
                                class: "h-4 w-4",
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "2",
                                stroke_linecap: "round",
                                "aria-hidden": "true",
                                path { d: "M18 6 6 18M6 6l12 12" }
                            }
                        }
                    }
                }
                div { class: "flex items-center justify-between text-xs text-[var(--text-muted)]",
                    span { "data-role": "orders-filters-count", "{count} items" }
                    button {
                        r#type: "button",
                        class: "rounded-lg px-1 font-semibold text-[var(--accent-c)] hover:bg-[var(--hover-bg)] disabled:cursor-default disabled:opacity-40",
                        disabled: on == 0 || disabled,
                        "data-role": "orders-filters-clear",
                        onclick: move |_| on_clear.call(()),
                        "Clear"
                    }
                }
            }
            for c in cols.iter() {
                {
                    let open = !folded().contains(&c.name);
                    let see_all = all().contains(&c.name);
                    let vals = values_of(&orders, &more, c, &seen);
                    let rels = matches!(c.kind, FieldKind::Date | FieldKind::DateTime);
                    let hidden = vals.len().saturating_sub(FIRST);
                    let shown: Vec<Val> = if see_all { vals.clone() } else { vals.iter().take(FIRST).cloned().collect() };
                    let name = c.name.clone();
                    let name2 = c.name.clone();
                    let kind = c.kind;
                    rsx! {
                        section { key: "{c.name}", class: "border-b border-[var(--border-c)] pb-1", "data-role": "orders-filter-section", "data-col": c.name.clone(),
                            button {
                                r#type: "button",
                                class: "flex w-full items-center gap-2 px-3 py-2 text-left text-sm font-semibold hover:bg-[var(--hover-bg)]",
                                "aria-expanded": open.to_string(),
                                onclick: move |_| {
                                    let mut f = folded.write();
                                    if !f.remove(&name2) {
                                        f.insert(name2.clone());
                                    }
                                },
                                {chevron(open)}
                                span { class: "min-w-0 flex-1 truncate", "{c.label}" }
                                if orders.applied.filter.contains_key(&c.name) {
                                    span { class: "h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--accent-c)]", "aria-hidden": "true" }
                                }
                            }
                            if open {
                                ul { class: "flex flex-col", "data-role": "orders-filter-values",
                                    if rels {
                                        for r in Rel::ALL {
                                            li { key: "{r.key()}",
                                                label { class: ROW,
                                                    input {
                                                        r#type: "checkbox",
                                                        checked: orders.applied.ticked_rel(&c.name, r),
                                                        disabled,
                                                        "data-rel": r.key(),
                                                        onchange: {
                                                            let (q, n) = (orders.applied.clone(), name.clone());
                                                            move |_| on_change.call(q.toggle_rel(&n, r))
                                                        },
                                                    }
                                                    span { class: "min-w-0 flex-1 truncate", {rel_label(r)} }
                                                }
                                            }
                                        }
                                    }
                                    for v in shown.iter() {
                                        li { key: "{v.value}",
                                            label { class: ROW,
                                                input {
                                                    r#type: "checkbox",
                                                    checked: orders.applied.ticked(&c.name, &v.value),
                                                    disabled,
                                                    "data-value": v.value.clone(),
                                                    onchange: {
                                                        let (q, n, x) = (orders.applied.clone(), name.clone(), v.value.clone());
                                                        move |_| on_change.call(q.toggle_value(&n, &x))
                                                    },
                                                }
                                                if kind == FieldKind::Person {
                                                    span { class: "flex h-6 w-6 shrink-0 items-center justify-center rounded-lg bg-[var(--hover-bg)] text-xs font-semibold text-[var(--text-muted)]", "aria-hidden": "true", "data-role": "orders-avatar",
                                                        {if v.value == ME { "@".to_owned() } else { initials(&v.value) }}
                                                    }
                                                    span { class: "min-w-0 flex-1 truncate", "{v.value}" }
                                                } else if matches!(kind, FieldKind::Choice | FieldKind::MultiChoice) {
                                                    {pill(&v.value, v.color)}
                                                } else {
                                                    span { class: "min-w-0 flex-1 truncate", "{v.value}" }
                                                }
                                            }
                                        }
                                    }
                                    if vals.is_empty() && !rels {
                                        li { class: "px-3 py-1 text-xs text-[var(--text-muted)]", {t("orders.no_values")} }
                                    }
                                    if hidden > 0 {
                                        li {
                                            button {
                                                r#type: "button",
                                                class: "px-3 py-1 text-xs font-semibold text-[var(--accent-c)] hover:underline",
                                                "data-role": "orders-filter-all",
                                                onclick: {
                                                    let n = name.clone();
                                                    move |_| {
                                                        let mut a = all.write();
                                                        if !a.remove(&n) {
                                                            a.insert(n.clone());
                                                        }
                                                    }
                                                },
                                                {if see_all { "See less".to_owned() } else { format!("See all ({})", vals.len()) }}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orders_sample::sample;
    use ahw_core::plugin_tab::Pill;

    #[derive(Props, Clone, PartialEq)]
    struct P {
        o: Orders,
        more: More,
    }

    #[allow(non_snake_case)]
    fn Root(p: P) -> Element {
        rsx! { FiltersPanel { orders: p.o, more: p.more, disabled: false, on_change: |_| {}, on_clear: |()| {}, on_close: |()| {} } }
    }

    fn render(o: Orders, more: More) -> String {
        let mut dom = VirtualDom::new_with_props(Root, P { o, more });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// BG-111: initials and the values a column offers.
    #[test]
    fn bg_111_values_and_initials() {
        assert_eq!(initials("Nguyễn Tuấn Toàn"), "TT");
        assert_eq!(initials("An Bình"), "AB");
        assert_eq!(initials("an"), "A");
        assert_eq!(initials("  "), "");
        let (o, more) = sample(Query::default().toggle_value("NL", "Lê Vắng"));
        let names = |c: &str| {
            let c = o.col(c).unwrap();
            values_of(&o, &more, c, &Default::default())
                .into_iter()
                .map(|v| v.value)
                .collect::<Vec<_>>()
        };
        // A choice offers what SharePoint lists; a person "@Me" first, then the people of the loaded rows,
        // and a ticked value stays even when no loaded row has it.
        assert_eq!(names("TT"), ["Đang check", "Xong"]);
        assert_eq!(names("NL"), ["@Me", "An Bình", "Cao Dũng", "Lê Vắng"]);
        assert!(
            values_of(&o, &more, o.col("TT").unwrap(), &Default::default())[0]
                .color
                .is_some()
        );
        // Values seen before in this source stay, so a filter does not shrink its own options.
        let seen = BTreeMap::from([(
            "NL".to_owned(),
            vec!["Cao Dũng".to_owned(), "Mai Cũ".to_owned()],
        )]);
        let again = values_of(&o, &more, o.col("NL").unwrap(), &seen);
        assert!(again.iter().any(|v| v.value == "Mai Cũ"));
        assert_eq!(again.iter().filter(|v| v.value == "Cao Dũng").count(), 1);
        assert_eq!(collect_seen(&o, &more)["NL"], ["An Bình", "Cao Dũng"]);
        assert!(!collect_seen(&o, &more).contains_key("TT"));
        // A column the table does not show has no loaded value.
        assert!(names("HAN").is_empty() && names("SL").is_empty());
        // A group row is not a value.
        assert!(!names("NL").iter().any(|n| n.contains("(2)")));
    }

    /// BG-112: the panel: 288 px, a solid head that sticks, "Filters", a round close, "N items", Clear dimmed
    /// when nothing is ticked; one section per column but the long text.
    #[test]
    fn bg_112_panel_shape() {
        let (o, more) = sample(Query::default());
        let s = render(o, more);
        for want in [
            "w-72",
            "sticky top-0",
            "bg-[var(--surface)]",
            ">Filters<",
            "183 items",
            "Clear",
            "rounded-full",
            "aria-label=\"Close\"",
            "Collapse all",
        ] {
            assert!(s.contains(want), "missing {want}");
        }
        assert!(
            crate::plugin_bang::tests::tag_of(&s, "orders-filters-clear").contains("disabled=")
        );
        for c in ["TT", "NL", "HAN", "SL"] {
            assert!(s.contains(&format!("data-col=\"{c}\"")), "{c}");
        }
        assert!(!s.contains("data-col=\"CY\""));
        assert_eq!(s.matches("data-role=\"orders-filter-section\"").count(), 4);
        // Only the close button of the panel is round (no ticked column, so no dot).
        assert_eq!(s.matches("rounded-full").count(), 1);
        let (o, more) = sample(Query::default().toggle_value("TT", "Xong"));
        let s = render(o, more);
        assert!(
            !crate::plugin_bang::tests::tag_of(&s, "orders-filters-clear").contains("disabled=")
        );
        assert!(s.contains("checked"));
    }

    /// BG-113: values: a person has an avatar with initials and "@Me" first; a choice is a coloured label;
    /// a date has the three relative items; five values, then "See all".
    #[test]
    fn bg_113_value_rows() {
        let (mut o, more) = sample(Query::default().toggle_rel("HAN", Rel::Today));
        let s = render(o.clone(), more.clone());
        let nl = &s[s.find("data-col=\"NL\"").unwrap()..s.find("data-col=\"HAN\"").unwrap()];
        assert!(nl.find("@Me").unwrap() < nl.find("An Bình").unwrap());
        assert!(
            nl.contains("data-role=\"orders-avatar\"")
                && nl.contains(">AB<")
                && nl.contains(">CD<")
        );
        let tt = &s[s.find("data-col=\"TT\"").unwrap()..s.find("data-col=\"NL\"").unwrap()];
        assert!(tt.contains("Đang check") && tt.contains("background"));
        let han = &s[s.find("data-col=\"HAN\"").unwrap()..s.find("data-col=\"SL\"").unwrap()];
        for rel in ["Quá hạn", "Hôm nay", "7 ngày tới"] {
            assert!(han.contains(rel), "{rel}");
        }
        assert!(han.contains("data-rel=\"hom_nay\"") && han.contains("checked"));
        assert!(!nl.contains("Quá hạn"));
        assert!(!s.contains("See all"));
        // Seven choices: five show, then "See all (7)".
        o.cols[0].choices = (1..=7)
            .map(|i| Pill {
                label: format!("Giá trị {i}"),
                color: None,
            })
            .collect();
        let s = render(o, more);
        assert!(s.contains("Giá trị 5") && !s.contains("Giá trị 6"));
        assert!(s.contains("See all (7)"));
    }

    /// A4: what the plugin listed over the whole list (`gia_tri_cot`) replaces the loaded rows' values; a column
    /// without an answer falls back to them; a column that has no answer yet is asked for.
    #[test]
    fn a4_01_values_over_the_whole_list() {
        let (mut o, more) = sample(Query::default());
        let nl = o.col("NL").unwrap().clone();
        let loaded = values_of(&o, &more, &nl, &Default::default());
        assert!(loaded.iter().any(|v| v.value == "An Bình"));
        assert!(pending_values(&o).is_some());
        o.col_values
            .insert("NL".into(), vec!["Zed Xa".into(), "Yến Ya".into()]);
        let all: Vec<String> = values_of(&o, &more, &nl, &Default::default())
            .into_iter()
            .map(|v| v.value)
            .collect();
        assert_eq!(all, ["@Me", "Zed Xa", "Yến Ya"]);
        // An empty answer (a plugin without `gia_tri_cot`) keeps the fallback and is not asked again.
        o.col_values.insert("NL".into(), vec![]);
        assert_eq!(values_of(&o, &more, &nl, &Default::default()), loaded);
        for c in o.cols.clone() {
            o.col_values.entry(c.name).or_default();
        }
        assert_eq!(pending_values(&o), None);
    }
}
