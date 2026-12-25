//! G18j article 4.3: the bend numbers of 90° as a grid. A line is a thickness, a column a die, and the
//! kind of bend is chosen above it.

use ahw_core::plugin_kho_du::{Row, text};
use dioxus::prelude::*;
use serde_json::Value;

use crate::plugin_kho::SMALL;
use crate::plugin_kho_bang::key_of;
use crate::strings::t;

/// The bend numbers of one kind, laid out: a cell holds every row of its thickness and die.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Lattice {
    pub dies: Vec<String>,
    pub lines: Vec<(String, Vec<Vec<Row>>)>,
}

const USUAL: [&str; 4] = ["SUS", "SS", "AL", "BON"];

/// The words of a column; a number the same way however it was written.
fn of(row: &Row, key: &str) -> String {
    let v = row.get(key).unwrap_or(&Value::Null);
    v.as_f64().map_or_else(|| text(v), |n| n.to_string())
}

/// Orders by the number in the words, such as the one in `V16`; words without one come last.
fn by_size(words: &str) -> (bool, f64, String) {
    let digits: String = (words.chars())
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let n = digits.parse::<f64>().ok();
    (n.is_none(), n.unwrap_or_default(), words.to_owned())
}

fn sizes(rows: &[&Row], key: &str) -> Vec<String> {
    let mut all: Vec<String> = rows.iter().map(|r| of(r, key)).collect();
    all.sort_by(|a, b| by_size(a).partial_cmp(&by_size(b)).unwrap_or(a.cmp(b)));
    all.dedup();
    all
}

/// The kinds of bend in these rows, the usual ones first; empty when a row has none.
pub(crate) fn kinds(rows: &[Row]) -> Vec<String> {
    let mut all: Vec<String> = rows.iter().map(|r| of(r, "loai")).collect();
    let place = |k: &str| USUAL.iter().position(|u| *u == k).unwrap_or(USUAL.len());
    all.sort_by_key(|k| (k.is_empty(), place(k), k.clone()));
    all.dedup();
    all
}

pub(crate) fn lattice(rows: &[Row], kind: &str) -> Lattice {
    let rows: Vec<&Row> = rows.iter().filter(|r| of(r, "loai") == kind).collect();
    let dies = sizes(&rows, "khuon");
    let lines = (sizes(&rows, "do_day").into_iter())
        .map(|thick| {
            let cell = |die: &String| {
                (rows.iter())
                    .filter(|r| of(r, "do_day") == thick && of(r, "khuon") == *die)
                    .map(|r| (*r).clone())
                    .collect()
            };
            let cells = dies.iter().map(cell).collect();
            (thick, cells)
        })
        .collect();
    Lattice { dies, lines }
}

fn or(words: String, key: &'static str) -> String {
    if words.is_empty() {
        t(key).to_owned()
    } else {
        words
    }
}

/// The usual kinds as buttons, the others in a list.
#[component]
pub(crate) fn Kinds(all: Vec<String>, kind: String, on_pick: EventHandler<String>) -> Element {
    let (usual, others): (Vec<String>, Vec<String>) =
        (all.into_iter()).partition(|k| USUAL.contains(&k.as_str()));
    let outside = others.contains(&kind);
    rsx! {
        div { class: "flex flex-wrap items-center gap-1.5", role: "group", "aria-label": t("kho.grid_kinds"),
            for k in usual {
                button {
                    key: "{k}",
                    class: format!("{SMALL} aria-pressed:border-[var(--accent-c)] aria-pressed:text-[var(--accent-c)]"),
                    r#type: "button",
                    "aria-pressed": (k == kind).to_string(),
                    onclick: {
                        let k = k.clone();
                        move |_| on_pick.call(k.clone())
                    },
                    {k.clone()}
                }
            }
            if !others.is_empty() {
                select {
                    class: if outside { "h-7 min-w-0 rounded-lg border border-[var(--accent-c)] bg-[var(--surface)] px-2 text-xs font-semibold text-[var(--accent-c)]" } else { "h-7 min-w-0 rounded-lg border border-[var(--text-muted)] bg-[var(--surface)] px-2 text-xs" },
                    "aria-label": t("kho.grid_other_label"),
                    "data-role": "kho-loai-khac",
                    onchange: move |e| {
                        // The first line is only a heading; a row without a kind has its own one.
                        if let Some(k) = e.value().strip_prefix('=') {
                            on_pick.call(k.to_owned());
                        }
                    },
                    option { value: "", selected: !outside, {t("kho.grid_other")} }
                    for k in others {
                        option { key: "{k}", value: "={k}", selected: k == kind, {or(k.clone(), "kho.grid_blank")} }
                    }
                }
            }
        }
    }
}

#[component]
pub(crate) fn BendGrid(
    rows: Vec<Row>,
    kind: String,
    /// The row whose panel is open.
    picked: Option<String>,
    on_open: EventHandler<Row>,
) -> Element {
    let g = lattice(&rows, &kind);
    let name = |r: &Row| {
        format!(
            "{} {} mm, {}: denta {}, {} {}",
            or(of(r, "loai"), "kho.grid_blank"),
            or(of(r, "do_day"), "kho.grid_none"),
            or(of(r, "khuon"), "kho.grid_die_blank"),
            or(of(r, "denta"), "kho.grid_none"),
            t("kho.grid_l"),
            or(of(r, "l_min"), "kho.grid_none"),
        )
    };
    rsx! {
        table { class: "kt-luoi w-full border-collapse", "data-role": "kho-luoi",
            thead {
                tr {
                    th { scope: "col", {t("kho.grid_thick")} }
                    for die in g.dies {
                        th { key: "{die}", scope: "col", {or(die.clone(), "kho.grid_die_blank")} }
                    }
                }
            }
            tbody {
                for (thick, cells) in g.lines {
                    tr { key: "{thick}",
                        th { scope: "row", {or(thick.clone(), "kho.grid_none")} }
                        for (i, cell) in cells.into_iter().enumerate() {
                            td { key: "{i}",
                                for r in cell {
                                    button {
                                        key: "{key_of(&r)}",
                                        r#type: "button",
                                        "data-k": key_of(&r),
                                        "aria-label": name(&r),
                                        "aria-current": (picked.as_ref() == Some(&key_of(&r))).then_some("true"),
                                        onclick: {
                                            let r = r.clone();
                                            move |_| on_open.call(r.clone())
                                        },
                                        {or(of(&r, "denta"), "kho.grid_unknown")}
                                        small { "L " {or(of(&r, "l_min"), "kho.grid_unknown")} }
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
    use crate::a11y::assert_controls_named;
    use serde_json::{Value, json};

    /// Invented numbers: two rows in one cell, one without a kind, one without a die.
    fn rows() -> Vec<Row> {
        let row = |id: i64, kind: Value, thick: Value, die: Value, denta: Value| {
            let v = json!({ "id": id, "loai": kind, "do_day": thick, "khuon": die, "denta": denta, "l_min": 9 });
            v.as_object().unwrap().clone()
        };
        let s = |s: &str| json!(s);
        vec![
            row(1, s("SS"), json!(2.0), s("V16"), json!(3.4)),
            row(2, s("SUS"), json!(10), s("V80"), json!(16.2)),
            row(3, s("SUS"), json!(1.5), s("V8"), json!(2.6)),
            row(4, s("SUS"), json!(1.5), s("V8"), Value::Null),
            row(5, s("SUS"), json!(1.5), s("V12"), json!(2.9)),
            row(6, s("Thử"), json!(1.5), Value::Null, json!(2.7)),
            row(7, Value::Null, Value::Null, s("V8"), json!(2.8)),
        ]
    }

    #[test]
    fn kn_27_the_cells_of_every_kind_hold_each_row_once() {
        let all = rows();
        assert_eq!(kinds(&all), ["SUS", "SS", "Thử", ""]);
        let mut seen: Vec<String> = vec![];
        for kind in kinds(&all) {
            let g = lattice(&all, &kind);
            for (_, cells) in &g.lines {
                assert_eq!(cells.len(), g.dies.len());
                seen.extend(cells.iter().flatten().map(key_of));
            }
        }
        seen.sort();
        assert_eq!(seen, ["1", "2", "3", "4", "5", "6", "7"]);
    }

    #[test]
    fn dies_and_thicknesses_stand_by_size_not_by_letter() {
        let g = lattice(&rows(), "SUS");
        assert_eq!(g.dies, ["V8", "V12", "V80"]);
        let thick: Vec<&str> = g.lines.iter().map(|l| l.0.as_str()).collect();
        assert_eq!(thick, ["1.5", "10"]);
        assert_eq!(g.lines[0].1[0].len(), 2);
    }

    #[component]
    fn Draw(kind: String) -> Element {
        rsx! { BendGrid { rows: rows(), kind, picked: Some("5".to_owned()), on_open: |_| {} } }
    }

    #[test]
    fn kn_27_each_number_is_a_named_button_and_a_blank_cell_has_none() {
        let draw = |kind: &str| {
            let mut dom = VirtualDom::new_with_props(Draw, DrawProps { kind: kind.into() });
            dom.rebuild_in_place();
            let h = dioxus_ssr::render(&dom);
            assert_controls_named(&h);
            h
        };
        let all = kinds(&rows());
        let buttons: usize = all.iter().map(|k| draw(k).matches("<button").count()).sum();
        assert_eq!(buttons, rows().len());
        let h = draw("SUS");
        for words in [
            "SUS 1.5 mm, V8: denta 2.6, L nhỏ nhất 9",
            "SUS 1.5 mm, V8: denta chưa có, L nhỏ nhất 9",
            "scope=\"row\"",
        ] {
            assert!(h.contains(words), "{words}: {h}");
        }
        assert_eq!(h.matches("aria-current=\"true\"").count(), 1, "{h}");
    }
}
