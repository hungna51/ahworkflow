//! G14 v2 A6 (item 14): choosing orders of the Orders table and the "Sửa N đơn" box. The box is the G13
//! form over the columns the table shows; a column whose value differs between the orders shows
//! "Nhiều giá trị", and only a column the user touched is written (`tab sua-nhieu`).

use std::collections::BTreeSet;

use ahw_core::plugin_bang::{Edited, Orders, many_stdin};
use ahw_core::plugin_tab::{
    Cell, Field, FieldKind, FieldValue, Form, FormChoice, FormCommand, FormGroup, FormIcon, More,
};
use chrono::{NaiveDate, NaiveDateTime};
use dioxus::prelude::*;
use serde_json::Value;

use crate::plugin_form::{Edit, FormEdit, FormView};
use crate::strings::t;

/// `sua-nhieu` takes 1 to 500 orders (contract).
pub const MAX_PICK: usize = 500;

/// The orders chosen, by `ID`, and the one a Shift-click counts from.
#[derive(Clone, Copy, PartialEq)]
pub struct Pick {
    pub ids: Signal<BTreeSet<String>>,
    pub anchor: Signal<Option<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tri {
    None,
    Some,
    All,
}

/// Is none, some or all of `shown` (the IDs of the rows on screen) chosen?
pub fn tri(shown: &[String], chosen: &BTreeSet<String>) -> Tri {
    let n = shown.iter().filter(|i| chosen.contains(*i)).count();
    match n {
        0 => Tri::None,
        n if n == shown.len() => Tri::All,
        _ => Tri::Some,
    }
}

/// A click on the circle of `id`: with Shift it chooses or leaves the whole stretch from the anchor.
pub fn click(shown: &[String], pick: &mut Pick, id: &str, shift: bool) {
    let on = !pick.ids.peek().contains(id);
    let from = pick.anchor.peek().clone();
    let span = from.filter(|_| shift).and_then(|a| {
        let (x, y) = (
            shown.iter().position(|i| *i == a)?,
            shown.iter().position(|i| i == id)?,
        );
        Some(shown[x.min(y)..=x.max(y)].to_vec())
    });
    let mut ids = pick.ids.write();
    for i in span.unwrap_or_else(|| vec![id.to_owned()]) {
        if on {
            ids.insert(i);
        } else {
            ids.remove(&i);
        }
    }
    drop(ids);
    pick.anchor.set(Some(id.to_owned()));
}

/// The circle of the header: all the rows on screen, or none when they all are chosen already.
pub fn click_all(shown: &[String], pick: &mut Pick) {
    let all = tri(shown, &pick.ids.peek()) == Tri::All;
    let mut ids = pick.ids.write();
    for i in shown {
        if all {
            ids.remove(i);
        } else {
            ids.insert(i.clone());
        }
    }
}

/// What a cell holds as the value of a column of `kind`; `None` when it cannot be told.
fn value_of(kind: FieldKind, cell: Option<&Cell>, text: &str) -> Option<FieldValue> {
    let labels = || match cell {
        Some(Cell::Pills { items, hidden }) | Some(Cell::People { items, hidden }) => {
            (*hidden == 0).then(|| items.iter().map(|p| p.label.clone()).collect::<Vec<_>>())
        }
        _ => Some(
            text.split(", ")
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect(),
        ),
    };
    let text = text.trim();
    Some(match kind {
        FieldKind::MultiChoice => FieldValue::Many(labels()?),
        FieldKind::Choice => match labels()?.into_iter().next() {
            Some(l) => FieldValue::Text(l),
            None => FieldValue::Empty,
        },
        _ if text.is_empty() => FieldValue::Empty,
        FieldKind::Number => FieldValue::Number(text.parse().ok()?),
        FieldKind::Date => FieldValue::Date(NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()?),
        FieldKind::DateTime => FieldValue::DateTime(
            NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M")
                .or_else(|_| NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M"))
                .ok()?,
        ),
        _ => FieldValue::Text(text.to_owned()),
    })
}

fn icon_of(k: FieldKind) -> FormIcon {
    match k {
        FieldKind::Multiline => FormIcon::Multiline,
        FieldKind::Number => FormIcon::Number,
        FieldKind::Date => FormIcon::Calendar,
        FieldKind::DateTime => FormIcon::Clock,
        FieldKind::Choice => FormIcon::Choice,
        FieldKind::MultiChoice => FormIcon::Tags,
        _ => FormIcon::Text,
    }
}

/// The form of the box: each shown column that can be written here, with the value all the chosen orders
/// share, or empty with the placeholder "Nhiều giá trị". People, links and files are not offered
/// (the table has no list of people to choose from).
pub fn edit_form(o: &Orders, more: &More, ids: &[String]) -> Form {
    let rows: Vec<usize> = ids
        .iter()
        .filter_map(|id| more.row_ids.iter().position(|r| r == id))
        .collect();
    let fields = (o.cols.iter())
        .filter(|c| {
            // The code of the order is the key of the list, not something to write on many orders.
            !matches!(
                c.kind,
                FieldKind::Person | FieldKind::Link | FieldKind::Files
            ) && !["Title", "LinkTitle"].contains(&c.name.as_str())
        })
        .filter_map(|c| {
            let k = o.shown_at(&c.name)?;
            let values: Vec<Option<FieldValue>> = rows
                .iter()
                .map(|&r| {
                    let text = o
                        .rows
                        .get(r)
                        .and_then(|v| v.get(k))
                        .map_or("", String::as_str);
                    value_of(c.kind, more.cells.get(r).and_then(|v| v.get(k)), text)
                })
                .collect();
            let same = values
                .first()
                .cloned()
                .flatten()
                .filter(|f| values.iter().all(|v| v.as_ref() == Some(f)));
            let mixed = same.is_none();
            Some(Field {
                name: c.name.clone(),
                label: c.label.clone(),
                kind: c.kind,
                value: same.unwrap_or(FieldValue::Empty),
                choices: (c.choices.iter())
                    .map(|p| FormChoice {
                        value: p.label.clone(),
                        label: p.label.clone(),
                        color: p.color,
                    })
                    .collect(),
                editable: true,
                required: false,
                // A many-choice column that differs replaces the whole set of every order when touched.
                placeholder: match (mixed, c.kind) {
                    (true, FieldKind::MultiChoice) => t("orders.many_set"),
                    (true, _) => t("orders.many"),
                    _ => "—",
                }
                .to_owned(),
                icon: icon_of(c.kind),
                open: None,
            })
        })
        .collect();
    Form {
        header: None,
        groups: vec![FormGroup {
            title: o.source.clone(),
            fields,
        }],
        save: Some(FormCommand {
            label: t("orders.save").to_owned(),
            command: vec![],
        }),
        truncated: false,
    }
}

/// The box "Sửa N đơn" over the table.
#[component]
pub fn EditDialog(
    orders: Orders,
    more: More,
    ids: Vec<String>,
    /// A command of this box runs.
    busy: bool,
    /// What the plugin said about the last write, and the error of a run that failed.
    edited: Option<Edited>,
    notice: Option<String>,
    on_save: EventHandler<Value>,
    on_close: EventHandler<()>,
) -> Element {
    let form = edit_form(&orders, &more, &ids);
    let n = ids.len();
    let mut edit = use_signal(FormEdit::default);
    let title = t("orders.edit_title").replace("{n}", &n.to_string());
    let (source, f2) = (orders.source.clone(), form.clone());
    let none = form.groups.iter().all(|g| g.fields.is_empty());
    rsx! {
        div {
            class: "fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4",
            onclick: move |_| on_close.call(()),
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    on_close.call(());
                }
            },
            div {
                class: "flex max-h-[85vh] w-full max-w-lg flex-col gap-3 overflow-y-auto rounded-lg border border-[var(--border-c)] bg-[var(--surface)] p-4 shadow-lg",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": title.clone(),
                "data-role": "orders-edit-dialog",
                // The focus goes in, so that Esc closes the box.
                tabindex: "-1",
                onmounted: move |e| async move {
                    let _ = e.set_focus(true).await;
                },
                onclick: move |e| e.stop_propagation(),
                div { class: "flex items-center justify-between gap-2",
                    h3 { class: "text-base font-semibold", "data-role": "orders-edit-title", {title.clone()} }
                    button {
                        r#type: "button",
                        class: "h-8 rounded-lg border border-[var(--border-c)] px-3 text-sm hover:bg-[var(--hover-bg)]",
                        "data-role": "orders-edit-close",
                        onclick: move |_| on_close.call(()),
                        {t("orders.close")}
                    }
                }
                if n > MAX_PICK {
                    p { class: "text-sm text-[var(--text-muted)]", role: "status", {t("orders.edit_max")} }
                } else if none {
                    p { class: "text-sm text-[var(--text-muted)]", role: "status", {t("orders.edit_none")} }
                } else {
                    FormView {
                        form,
                        edit: edit(),
                        busy: busy.then(|| crate::plugin_tab::Run {
                            section: None,
                            target: crate::plugin_tab::Target::Save(Value::Null),
                            values: vec![],
                        }),
                        on_edit: move |what: Edit| match what {
                            Edit::Cancel => on_close.call(()),
                            Edit::Save => {
                                let mut e = edit();
                                let inputs = e.inputs(&f2);
                                edit.set(e);
                                if let Some(v) = inputs.filter(|v| v.as_object().is_some_and(|o| !o.is_empty())) {
                                    on_save.call(many_stdin(&source, &ids, &v));
                                }
                            }
                            other => edit.write().apply(&f2, other),
                        },
                    }
                }
                if let Some(why) = notice {
                    p { class: "break-words text-sm text-[var(--err)]", "data-role": "orders-edit-error", "{why}" }
                }
                if let Some(e) = edited {
                    div { class: "flex flex-col gap-1 text-sm", role: "status", "data-role": "orders-edit-result",
                        if e.unsure {
                            p { {t("orders.edit_unsure")} }
                        } else {
                            p { {t("orders.edit_done").replace("{n}", &e.done.len().to_string())} }
                        }
                        if !e.failed.is_empty() {
                            p { class: "font-semibold", {t("orders.edit_failed")} }
                            ul { class: "flex flex-col gap-0.5 text-[var(--text-muted)]",
                                for (id, why) in e.failed.iter() {
                                    li { key: "{id}", "{id}: {why}" }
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

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn bg_136_tri_state() {
        let shown = ids(&["1", "2", "3"]);
        let set = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<BTreeSet<_>>();
        assert_eq!(tri(&shown, &set(&[])), Tri::None);
        assert_eq!(tri(&shown, &set(&["2", "9"])), Tri::Some);
        assert_eq!(tri(&shown, &set(&["1", "2", "3"])), Tri::All);
    }

    #[test]
    fn bg_137_values_of_cells() {
        let text = |s: &str| Some(FieldValue::Text(s.into()));
        assert_eq!(value_of(FieldKind::Text, None, " a "), text("a"));
        assert_eq!(value_of(FieldKind::Text, None, ""), Some(FieldValue::Empty));
        assert_eq!(value_of(FieldKind::Number, None, "x"), None);
        assert_eq!(
            value_of(FieldKind::Date, None, "2099-01-05"),
            Some(FieldValue::Date(
                NaiveDate::from_ymd_opt(2099, 1, 5).unwrap()
            ))
        );
        assert_eq!(
            value_of(FieldKind::MultiChoice, None, "A, B"),
            Some(FieldValue::Many(ids(&["A", "B"])))
        );
    }

    /// A column that differs between the chosen orders is empty with "Nhiều giá trị"; one they share keeps its value.
    #[test]
    fn bg_138_the_form_shares_or_marks_many() {
        let (o, more) = sample(Default::default());
        let all: Vec<String> = more
            .row_ids
            .iter()
            .filter(|i| !i.is_empty())
            .cloned()
            .collect();
        assert!(all.len() >= 2, "{all:?}");
        let f = edit_form(&o, &more, &all);
        let fields = &f.groups[0].fields;
        assert!(!fields.is_empty());
        assert!(fields.iter().all(|f| f.kind != FieldKind::Person));
        let one = edit_form(&o, &more, &all[..1]);
        let n = |f: &Form| {
            f.groups[0]
                .fields
                .iter()
                .filter(|f| f.placeholder == t("orders.many"))
                .count()
        };
        assert!(n(&f) >= n(&one));
        assert_eq!(n(&one), 0, "one order has no mixed column");
    }
}
