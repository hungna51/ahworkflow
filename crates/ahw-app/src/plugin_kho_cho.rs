//! G18j article 2c.6: the rows a person has to find or look at evidence for: confirm one or every one
//! that is filtered, propose, and choose between two that disagree.

use ahw_core::plugin_kho::{Kho, fold};
use ahw_core::plugin_kho_bc::{DIFFERS, Fault, LACKS, NO_DATA, PROOF, evidence};
use ahw_core::plugin_kho_du::{
    Clash, DATA, Opens, PAGE, Proof, ProofLine, Row, Source, Wait, Waits, answer, query, text,
};
use dioxus::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

use crate::plugin_kho::{
    BOX, BTN, Field, LABEL, MAIN, MINOR, NOTE, Panel, SMALL, Wrong, focus, focus_row, say,
};
use crate::plugin_kho_bang::{
    Note, Pager, columns_of, facts_of, row_title, toast, use_kept_talk, use_talk,
};
use crate::plugin_kho_bc::{Desk, Evidence, PEOPLE, ProofBox, use_open, use_proof};
use crate::plugin_kho_cap::IdButton;
use crate::plugin_kho_don::{HEAD, TD};
use crate::plugin_kho_ho_so::Go;
use crate::plugin_kho_muc::{Facts, Place, Sec, Spot, TABS, thousands};
use crate::plugin_tab::Run;
use crate::strings::t;

/// Most rows the store sends at once.
pub(crate) const MOST: u64 = 1000;

/// How many words are looked for in one run.
/// shortcut: the store reads every message once for each word, more at a time when it reads them once
/// for all.
const FIND: u64 = 25;

/// Most rows confirmed in one run: the store takes about 50 ms for each, and its client waits 30 s.
pub(crate) const AT_ONCE: usize = 100;

/// The rows of the next run, taken off `left`.
fn part(left: &mut Vec<String>) -> Vec<String> {
    let later = left.split_off(left.len().min(AT_ONCE));
    std::mem::replace(left, later)
}

/// The words the store looks for in the messages of the orders.
const WORDS: &str = "thuat_ngu";

/// The lines with these words, of this table, for this reason; empty takes them all.
fn filtered<'a>(all: &'a [Wait], table: &str, why: &str, find: &str) -> Vec<&'a Wait> {
    let find = fold(find.trim());
    (all.iter())
        .filter(|w| table.is_empty() || w.bang == table)
        .filter(|w| why.is_empty() || w.vi == why)
        .filter(|w| {
            find.is_empty()
                || [&w.ma, &w.dong, &w.nhan, &w.vi, &offered(w)]
                    .iter()
                    .any(|s| fold(s).contains(&find))
        })
        .collect()
}

/// Sheet sizes: the table whose value can be several, or «Không có».
pub(crate) const SHEETS: &str = "kho_vat_lieu";

/// The cell a row that lacks its value waits for.
pub(crate) fn cell(table: &str) -> &'static str {
    if table == SHEETS { "kho" } else { "gia_tri" }
}

/// The value a piece of evidence says this row has; empty when it says none.
fn says(w: &Wait, b: &ProofLine) -> String {
    let v = b.o.get("gia_tri").and_then(|v| v.get(cell(&w.bang)));
    v.map(text).unwrap_or_default()
}

/// The answers for a row without its value that a person can take, each with its value.
pub(crate) fn answers(w: &Wait) -> Vec<(ProofLine, String)> {
    (w.de_nghi.iter())
        .filter(|b| !b.doi_nguon)
        .map(|b| (b.clone(), says(w, b)))
        .filter(|a| !a.1.is_empty())
        .collect()
}

/// What the store or a person offers for a line, in words.
pub(crate) fn offered(w: &Wait) -> String {
    if w.vi == NO_DATA {
        let all = answers(w).into_iter();
        let all = all.map(|(b, v)| format!("{v}: {}", b.goi.unwrap_or_default()));
        return all.collect::<Vec<_>>().join("; ");
    }
    if !w.de_nghi.is_empty() {
        let all: Vec<&str> = w.de_nghi.iter().filter_map(|b| b.goi.as_deref()).collect();
        return all.join("; ");
    }
    if let Some(n) = w.goi_y["so_don"].as_i64() {
        return format!("{} {n} {}", t("kho.found_in"), t("kho.found_orders"));
    }
    match w.goi_y["truong_hop"].as_str() {
        Some(_) => t("kho.found_case").to_owned(),
        None => String::new(),
    }
}

/// The boxes of the evidence on offer; one whose source moved is not offered.
pub(crate) fn offer(w: &Wait) -> Option<Row> {
    if w.vi == NO_DATA {
        // Only an answer nobody disagrees with.
        let all = answers(w);
        let one = all.first().filter(|a| all.iter().all(|b| b.1 == a.1))?;
        return Some(one.0.o.clone());
    }
    let proposed = w.de_nghi.iter().find(|b| !b.doi_nguon).map(|b| {
        let mut o = b.o.clone();
        o.insert("loai".into(), b.loai.as_str().into());
        o
    });
    proposed.or_else(|| w.goi_y["bang_chung"].as_object().cloned())
}

/// The message the store found, as a piece of evidence to read and open.
pub(crate) fn found(w: &Wait) -> Option<ProofLine> {
    let o = w.goi_y["bang_chung"].as_object()?;
    let of = |k: &str| o.get(k).map(text).unwrap_or_default();
    let tin = of("tin");
    Some(ProofLine {
        loai: of("loai"),
        goi: Some(format!(
            "{} {}: «{}»",
            t("kho.c_order"),
            of("don"),
            of("trich")
        )),
        mo: o.get("id_don").map(|id| Source {
            id_don: id.clone(),
            tin: tin.parse().ok(),
            ..Source::default()
        }),
        ..ProofLine::default()
    })
}

/// Every row of these lines once, and how many of each table. Two that disagree are chosen one by one,
/// and one evidence for all is no answer for a row without its value.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Whole {
    pub(crate) ids: Vec<String>,
    tables: Vec<(String, usize)>,
}

pub(crate) fn whole(lines: &[Wait], only_offered: bool) -> Whole {
    // One look at each line: a thousand of them are filtered at every key.
    let mut rows: BTreeMap<&str, (bool, bool)> = BTreeMap::new();
    for w in lines {
        let r = rows.entry(&w.ma).or_default();
        r.0 |= offer(w).is_some();
        r.1 |= w.vi == DIFFERS || (w.vi == NO_DATA && !only_offered);
    }
    let mut g = Whole::default();
    for w in lines {
        match rows.remove(w.ma.as_str()) {
            Some((offered, false)) if offered || !only_offered => {}
            _ => continue,
        }
        g.ids.push(w.ma.clone());
        match g.tables.iter_mut().find(|t| t.0 == w.nhan) {
            Some(t) => t.1 += 1,
            None => g.tables.push((w.nhan.clone(), 1)),
        }
    }
    g
}

/// The record of the row with this ID. Its number is the id of the row.
pub(crate) fn record_of(ma: &str, table: &str, kho: &Kho, facts: &Facts) -> Option<Go> {
    let to = |sec: Sec, id: String| Some((Place::new(sec, Spot::Main), Some(id)));
    let number = || Some(ma.rsplit('-').next()?.parse::<i64>().ok()?.to_string());
    match table {
        "vat_lieu" => {
            let m = kho
                .vat_lieu
                .iter()
                .find(|m| m.ma_id.as_deref() == Some(ma))?;
            to(Sec::Materials, m.ten.clone())
        }
        "khach" | "khach_2" => {
            let mine = |c: &&ahw_core::plugin_kho::Company| {
                c.ma_id.as_deref() == Some(ma) || c.cac_ma.iter().any(|m| m == ma)
            };
            to(Sec::Firms, kho.cong_ty.iter().find(mine)?.id())
        }
        "nhom_ct" => {
            let id = number()?;
            let g = kho.nhom_ct.iter().find(|g| g.id.to_string() == id)?;
            to(Sec::Firms, g.row())
        }
        "don" => to(Sec::Orders, number()?),
        _ => {
            facts.table(table)?;
            let mut all = TABS.iter().flat_map(|p| p.secs().iter().copied());
            to(all.find(|s| facts.records(*s) == Some(table))?, number()?)
        }
    }
}

/// What the panel beside the list is about.
#[derive(Debug, Clone, PartialEq)]
enum Shown {
    Row(String),
    Group,
}

/// The rows that wait, with their filters.
#[component]
pub(crate) fn Waiting(
    kho: Option<Kho>,
    facts: Facts,
    rev: u32,
    disabled: bool,
    run: EventHandler<Run>,
    /// The ID of the row to open first.
    start: String,
    on_go: Callback<Go>,
    on_made: Callback<()>,
    /// Its heading.
    children: Element,
) -> Element {
    let mut typed = use_signal(String::new);
    let table = use_signal(String::new);
    let why = use_signal(String::new);
    let mut from = use_signal(|| 0u64);
    let mut open: Signal<Option<Shown>> =
        use_signal(|| Some(start).filter(|s| !s.is_empty()).map(Shown::Row));
    let said: Signal<Option<String>> = use_signal(|| None);
    let mut lines: Signal<Option<Vec<Wait>>> = use_signal(|| None);
    // What the store found in the messages for each word it looked for; null when nothing.
    let mut found: Signal<BTreeMap<String, Value>> = use_signal(BTreeMap::new);

    let ask = |key: &str, page: u64, more: Value| {
        let mut a = json!({ "hanh_dong": "cho", "tim": "", "gioi_han": MOST, "tu": page * MOST });
        if let (Some(a), Value::Object(more)) = (a.as_object_mut(), more) {
            a.extend(more);
        }
        query(&format!("{key}:{page}"), PROOF, a)
    };
    let total = facts.missing.unwrap_or(0);
    let mut wanted: Vec<Value> = (0..total.div_ceil(MOST).max(1))
        .map(|p| ask("cho", p, json!({})))
        .collect();
    let row = match &*open.read() {
        Some(Shown::Row(ma)) => Some(ma.clone()),
        _ => None,
    };
    if let Some(ma) = &row {
        let a = json!({ "hanh_dong": "xem", "ma": ma });
        wanted.push(query(&format!("bc:{ma}"), PROOF, a));
        let a = json!({ "hanh_dong": "theo-ma", "ma": ma, "moi_trang_thai": true });
        wanted.push(query(&format!("ma:{ma}"), DATA, a));
    }
    // A big group goes in parts: the rows still to send, with the rest of the change.
    let mut left: Signal<(Vec<String>, Value)> = use_signal(Default::default);
    let mut next = use_signal(|| false);
    let close = use_callback(move |()| {
        left.set(Default::default());
        match open.take() {
            Some(Shown::Row(ma)) => focus_row(&ma),
            _ => focus("#kho-khung"),
        }
    });
    let made = use_callback(move |()| {
        if !left.peek().0.is_empty() {
            return next.set(true);
        }
        open.set(None);
        focus("#kho-khung");
        on_made.call(());
    });
    let mut talk = use_kept_talk(wanted, kho.as_ref(), rev, disabled, run, made);
    let send_part = use_callback(move |()| {
        let mut args = left.peek().1.clone();
        args["ma"] = part(&mut left.write().0).into();
        talk.act.call((PROOF, args));
    });
    let confirm_all = use_callback(move |(_, args): (&'static str, Value)| {
        let ids = serde_json::from_value(args["ma"].clone()).unwrap_or_default();
        left.set((ids, args));
        send_part.call(());
    });
    // Refused: the rest of the group is sent only when the person presses again.
    use_effect(move || {
        if talk.refused.read().is_some() {
            left.set(Default::default());
        }
    });
    let ready = !disabled && talk.settled;
    use_effect(use_reactive!(|ready| {
        if ready && next() {
            next.set(false);
            // Closed in the meantime: the rest stays in the list.
            if !left.peek().0.is_empty() {
                send_part.call(());
            }
        }
    }));
    // The list comes first: finding messages for the words takes longer, so it is a run of its own that
    // a change does not repeat.
    let wanted = {
        let lines = lines.read();
        let free = open.read().is_none();
        to_find(
            lines.as_deref().unwrap_or_default(),
            &found.read(),
            row.as_deref(),
            free,
        )
    };
    let unfound = (lines.read().iter().flatten())
        .filter(|w| w.bang == WORDS && w.vi == LACKS && !found.read().contains_key(&w.ma))
        .count();
    let search = use_talk(
        wanted.into_iter().collect(),
        kho.as_ref(),
        rev,
        disabled || !talk.settled,
        run,
        use_callback(|()| ()),
    );
    use_effect(move || {
        let data = search.data.read();
        let new = data.keys().filter_map(|k| answer::<Waits>(&data, k));
        found
            .write()
            .extend(new.flat_map(|a| a.dong).map(|w| (w.ma, w.goi_y)));
    });
    let stuck = (search.lost)() || search.refused.read().is_some();
    let merged = use_memo(move || merge(&talk.data.read(), &found.read()));
    use_effect(move || {
        let next = merged();
        if next.is_some() && *lines.peek() != next {
            lines.set(next);
        }
    });
    let on_open = use_open(on_go, said);
    let mut show = move |what: Shown| {
        talk.refused.set(None);
        left.set(Default::default());
        let mut said = said;
        said.set(None);
        open.set(Some(what));
        focus("#kho-ben-ten");
    };

    let all = lines.read();
    let all: &[Wait] = all.as_deref().unwrap_or_default();
    let list = filtered(all, &table.read(), &why.read(), &typed.read());
    let kept: Vec<Wait> = list.iter().map(|w| (*w).clone()).collect();
    let group: BTreeSet<String> = [true, false]
        .into_iter()
        .flat_map(|offered| whole(&kept, offered).ids)
        .collect();
    let group = group.len();
    let count = |of: fn(&Wait) -> (&str, &str)| {
        let mut n: Vec<(String, String, usize)> = vec![];
        for w in all {
            let (value, words) = of(w);
            match n.iter_mut().find(|x| x.0 == value) {
                Some(x) => x.2 += 1,
                None => n.push((value.to_owned(), words.to_owned(), 1)),
            }
        }
        n
    };
    let tables = count(|w| (&w.bang, &w.nhan));
    let reasons = count(|w| (&w.vi, &w.vi));
    let page: Vec<Wait> = (kept.iter().skip(from() as usize).take(PAGE as usize))
        .cloned()
        .collect();
    let panel = row.as_ref().and_then(|ma| {
        let data = talk.data.read();
        let there = data.get(&format!("ma:{ma}"));
        let mut mine: Vec<Wait> = all.iter().filter(|w| w.ma == *ma).cloned().collect();
        let row = there.and_then(|v| v["dong"].as_object().cloned());
        if mine.is_empty() {
            // It waits for nobody, but its record says that it has no evidence.
            let table = facts.table(there?["bang"].as_str()?);
            mine.push(Wait {
                ma: ma.clone(),
                bang: text(&there?["bang"]),
                nhan: table.map(|b| b.nhan.clone()).unwrap_or_default(),
                dong: match (table, &row) {
                    (Some(b), Some(r)) => row_title(b, r),
                    _ => text(&there?["ten"]),
                },
                vi: LACKS.into(),
                ..Wait::default()
            });
        }
        let to = record_of(ma, &mine[0].bang, kho.as_ref()?, &facts);
        Some((mine, row, answer::<Proof>(&data, &format!("bc:{ma}")), to))
    });
    let picker = "h-8 min-w-0 flex-[1_1_40%] rounded-lg border border-[var(--text-muted)] bg-[var(--surface)] px-2 [@container(min-width:860px)]:flex-none";
    rsx! {
        section { class: "flex min-w-0 flex-1 flex-col gap-2.5",
            {children}
            p { class: NOTE, {t("kho.missing_about")} }
            div { class: "flex shrink-0 flex-wrap items-center gap-2",
                input {
                    class: format!("{BOX} [@container(min-width:860px)]:w-[260px]"),
                    r#type: "search",
                    "data-role": "kho-tim",
                    "aria-label": t("kho.table_find"),
                    placeholder: t("kho.table_find"),
                    value: typed(),
                    oninput: move |e| {
                        typed.set(e.value());
                        from.set(0);
                    },
                }
                for (label, first, options, mut now) in [("kho.of_table", "kho.all_tables", tables, table), ("kho.of_reason", "kho.all_reasons", reasons, why)] {
                    select {
                        key: "{label}",
                        class: picker,
                        "aria-label": t(label),
                        onchange: move |e| {
                            now.set(e.value());
                            from.set(0);
                        },
                        option { value: "", selected: now.read().is_empty(), {t(first)} }
                        for (value, words, n) in options {
                            option { key: "{value}", value: value.clone(), selected: *now.read() == value, "{words} ({thousands(n as u64)})" }
                        }
                    }
                }
                button {
                    class: format!("{BTN} [@container(min-width:860px)]:ml-auto"),
                    r#type: "button",
                    "data-role": "kho-ca-nhom",
                    disabled: group == 0,
                    onclick: move |_| show(Shown::Group),
                    {t("kho.whole")} " ({thousands(group as u64)})"
                }
            }
            div { id: "kho-khung", class: "min-h-0 flex-1 overflow-auto rounded-lg border border-[var(--border-c)] bg-[var(--surface)]", tabindex: "0", "aria-label": t("kho.list"), "aria-busy": (!talk.settled).to_string(),
                if !page.is_empty() {
                    table { class: "w-full border-collapse", "data-role": "kho-bang",
                        thead {
                            tr {
                                for (k, more) in [("kho.c_row", ""), ("kho.c_table", ""), ("kho.c_why", ""), ("kho.c_offered", MINOR)] {
                                    th { key: "{k}", class: format!("{HEAD} {more}"), scope: "col", {t(k)} }
                                }
                            }
                        }
                        tbody {
                            for w in page.iter().cloned() {
                                tr {
                                    key: "{w.ma} {w.vi}",
                                    class: if row.as_ref() == Some(&w.ma) { "cursor-pointer bg-[var(--hover-bg)]" } else { "cursor-pointer hover:bg-[var(--hover-bg)]" },
                                    "data-k": w.ma.clone(),
                                    title: w.ma.clone(),
                                    onclick: {
                                        let ma = w.ma.clone();
                                        move |_| show(Shown::Row(ma.clone()))
                                    },
                                    td { class: TD,
                                        button { class: "py-0.5 text-left font-semibold hover:underline", r#type: "button", {if w.dong.is_empty() { w.ma.clone() } else { w.dong.clone() }} }
                                    }
                                    td { class: TD, {w.nhan.clone()} }
                                    td { class: TD, {w.vi.clone()} }
                                    td { class: format!("{TD} {MINOR}"), {offered(&w)} }
                                }
                            }
                        }
                    }
                } else if !all.is_empty() {
                    Note { words: t("kho.rows_no_match") }
                } else if !talk.settled {
                    Note { words: t("plugintab.loading"), loading: true }
                } else if lines.read().is_some() {
                    Note { words: t("kho.missing_none") }
                } else {
                    Note { words: t("kho.ask_failed"), on_retry: talk.again }
                }
            }
            if unfound > 0 && open.read().is_some() {
                // The search waits for the panel to close.
            } else if unfound > 0 && !stuck {
                p { class: NOTE, {t("kho.finding")} " {thousands(unfound as u64)}." }
            } else if unfound > 0 {
                p { class: "flex shrink-0 flex-wrap items-center gap-2", role: "alert",
                    {t("kho.find_failed")}
                    button { class: SMALL, r#type: "button", disabled, onclick: move |_| search.again.call(()), {t("plugintab.retry")} }
                }
            }
            if !kept.is_empty() {
                Pager { from: from(), shown: page.len(), total: kept.len() as u64, turn: move |to| from.set(to) }
            }
            if let Some(why) = (talk.refused)().filter(|_| panel.is_none() && *open.read() != Some(Shown::Group)) {
                p { class: "shrink-0 text-[var(--err)]", role: "alert", {why} }
            }
        }
        if let Some((mine, row, _, to)) = panel.clone().filter(|p| p.0[0].vi == NO_DATA) {
            FillPanel {
                key: "{mine[0].ma}",
                line: mine[0].clone(),
                facts,
                row,
                refused: (talk.refused)(),
                said: said(),
                disabled,
                act: talk.act,
                close,
                to: to.map(|to| Callback::new(move |()| on_go.call(to.clone()))),
                on_open,
            }
        } else if let Some((mine, row, proof, to)) = panel {
            WaitPanel {
                key: "{mine[0].ma}",
                lines: mine,
                facts,
                row,
                proof,
                refused: (talk.refused)(),
                said: said(),
                disabled,
                act: talk.act,
                close,
                to: to.map(|to| Callback::new(move |()| on_go.call(to.clone()))),
                on_open,
            }
        } else if *open.read() == Some(Shown::Group) {
            // The kinds of evidence go by the table.
            GroupPanel { key: "{table}", lines: kept.clone(), refused: (talk.refused)(), disabled, act: confirm_all, close }
        }
        {toast(talk, disabled)}
    }
}

/// The lines of every page, with what was found for the words; those with something on offer first.
/// `None` until the first page is here.
fn merge(data: &Map<String, Value>, found: &BTreeMap<String, Value>) -> Option<Vec<Wait>> {
    let pages = |key: &str| -> Option<Vec<Wait>> {
        let mut all: Vec<(u64, Waits)> = (data.keys())
            .filter_map(|k| {
                let page = k.strip_prefix(key)?.parse().ok()?;
                Some((page, answer::<Waits>(data, k)?))
            })
            .collect();
        all.sort_by_key(|p| p.0);
        let total = all.first()?.1.tong;
        // The last page of a list that got shorter is still among the answers.
        all.retain(|p| p.0 == 0 || p.0 * MOST < total);
        Some(all.into_iter().flat_map(|p| p.1.dong).collect())
    };
    let mut lines = pages("cho:")?;
    for w in lines.iter_mut().filter(|w| w.vi == LACKS) {
        if let Some(o) = found.get(&w.ma) {
            w.goi_y = o.clone();
        }
    }
    // A row a person reads does not move at every answer: the finds go first once all are in.
    let all = to_find(&lines, found, None, true).is_none();
    lines.sort_by_key(|w| match all {
        true => offered(w).is_empty(),
        false => w.de_nghi.is_empty(),
    });
    Some(lines)
}

/// What to ask the messages next: the word that is open, else the first ones not looked for yet.
/// `None` while another row is open, so that its buttons are not held up, and once all are done.
fn to_find(
    lines: &[Wait],
    found: &BTreeMap<String, Value>,
    open: Option<&str>,
    free: bool,
) -> Option<Value> {
    let mut words: Vec<&Wait> = lines.iter().filter(|w| w.bang == WORDS).collect();
    words.sort_by(|a, b| a.ma.cmp(&b.ma));
    let new = |w: &&Wait| w.vi == LACKS && !found.contains_key(&w.ma);
    let mut args = json!({ "hanh_dong": "cho", "bang": WORDS, "tim": "", "gioi_han": FIND, "tu": 0, "goi_y": true });
    match open.and_then(|ma| words.iter().copied().filter(new).find(|w| w.ma == ma)) {
        Some(w) => args["tim"] = w.ma.as_str().into(),
        None if free => args["tu"] = words.iter().position(new)?.into(),
        None => return None,
    }
    // The same place in a list that got shorter is another question.
    Some(query(&format!("tim:{}", words.len()), PROOF, args))
}

/// One row that waits.
#[component]
fn WaitPanel(
    /// The row, once for each reason it waits for.
    lines: Vec<Wait>,
    facts: Facts,
    /// Its cells and all its evidence; `None` while they are asked for.
    row: Option<Row>,
    proof: Option<Proof>,
    refused: Option<String>,
    said: Option<String>,
    disabled: bool,
    act: Callback<(&'static str, Value)>,
    close: Callback<()>,
    /// To its record.
    to: Option<Callback<()>>,
    on_open: Callback<Opens>,
) -> Element {
    let this = lines.first().cloned().unwrap_or_default();
    let ma = this.ma.clone();
    let form = use_proof("kho-bc", &this.bang);
    // What the boxes were filled with: sent as it is, the store confirms what it has.
    let mut first: Signal<Option<Value>> = use_signal(|| None);
    let on_offer = lines.iter().find_map(offer);
    // Its own evidence, to read again: the source moved, or is not in the store yet.
    let old = (proof.iter().flat_map(|p| &p.bang_chung))
        .find(|b| b.trang_thai != "cu" && (b.doi_nguon || b.chua_doi_chieu))
        .map(|b| {
            let mut o = b.o.clone();
            o.insert("loai".into(), b.loai.as_str().into());
            o
        });
    // Both may come after a person started to type.
    let mut fill = move |offer: Option<Row>, old: Option<Row>| {
        let theirs = offer.is_some();
        if let Some(o) = offer.or(old).filter(|_| form.blank()) {
            form.fill(&o);
            first.set(form.read().ok().filter(|_| theirs));
        }
    };
    use_hook(|| fill(on_offer.clone(), old.clone()));
    let again = old.is_some();
    use_effect(use_reactive!(|(on_offer, old)| fill(on_offer, old)));
    let send = {
        let ma = ma.clone();
        use_callback(move |confirm: bool| {
            let mut args = match confirm {
                true => json!({ "hanh_dong": "xac-nhan", "ma": [ma] }),
                false => json!({ "hanh_dong": "them", "ma": ma }),
            };
            if !form.put(&mut args) {
                return;
            }
            if let Some(o) = args.as_object_mut()
                && confirm
                && o.get("bang_chung") == first.peek().as_ref()
            {
                o.remove("bang_chung");
            }
            act.call((PROOF, args));
        })
    };
    let save = use_callback(move |()| send.call(true));
    let needs = lines.iter().any(|w| w.vi != DIFFERS);
    // The store settles a piece of evidence whole, however many cells it is about.
    let mut clashes: Vec<Vec<Clash>> = vec![];
    for c in lines.iter().flat_map(|w| w.khac_nhau.clone()) {
        match clashes.iter_mut().find(|all| all[0].id == c.id) {
            Some(all) => all.push(c),
            None => clashes.push(vec![c]),
        }
    }
    let said_as = |v: &Value| match text(v) {
        s if s.is_empty() => t("kho.not_yet").to_owned(),
        s => s,
    };
    let joined = |all: &[Clash], of: fn(&Clash) -> &Value| {
        (all.iter().map(|c| said_as(of(c))))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let table = facts.table(&this.bang).cloned();
    let label = |cot: &str| {
        let c = table.iter().flat_map(|b| &b.cot).find(|c| c.ten == cot);
        c.map_or_else(|| cot.to_owned(), |c| c.nhan.clone())
    };
    let have: Vec<ProofLine> = (proof.iter().flat_map(|p| &p.bang_chung))
        .filter(|b| b.trang_thai != "cu")
        .cloned()
        .collect();
    let about = lines.iter().map(offered).find(|s| !s.is_empty());
    let message = lines.iter().find_map(found);
    let facts_here = (table.as_ref().zip(row.as_ref())).map(|(b, r)| columns_of(b, r));
    // The source the store works out, else what the column of the row says, unless it is shown anyway.
    let known = |s: &Option<String>| s.clone().filter(|s| !s.is_empty());
    let own = known(&this.nguon).filter(|s| !facts_here.iter().flatten().any(|f| f.1 == *s));
    let source = (proof.as_ref().and_then(|p| known(&p.tu_dong))).or(own);
    rsx! {
        Panel {
            title: if this.dong.is_empty() { ma.clone() } else { this.dong.clone() },
            wide: true,
            refused: form.left(refused.clone()),
            close,
            foot: rsx! {
                if let Some(to) = to {
                    button { class: format!("mr-auto {BTN}"), r#type: "button", "data-role": "kho-mo-ho-so", onclick: move |_| to.call(()), {t("kho.to_record")} }
                }
                if needs {
                    button { class: BTN, r#type: "button", "data-role": "kho-de-nghi", disabled, onclick: move |_| send.call(false), {t("kho.propose")} }
                    button { class: MAIN, r#type: "button", "data-role": "kho-luu", disabled, onclick: move |_| save.call(()), {t("kho.confirm")} }
                } else {
                    button { class: BTN, r#type: "button", onclick: move |_| close.call(()), {t("kho.back")} }
                }
            },
            div { class: "flex flex-wrap items-center gap-2",
                p { class: NOTE, "{this.nhan}, {ma}" }
                IdButton { ma: ma.clone() }
            }
            div { class: "flex flex-wrap gap-1.5",
                for w in lines.iter() {
                    span { key: "{w.vi}", class: "whitespace-nowrap rounded-md border border-[var(--warn)] px-2 text-xs text-[var(--warn)]", {w.vi.clone()} }
                }
            }
            if let Some(s) = source {
                p { class: "break-words", {t("kho.source_said")} ": {s}" }
            }
            if let Some(all) = facts_here {
                {facts_of(all)}
            }
            for all in clashes {
                section { key: "{all[0].id}", class: "flex flex-col gap-2 rounded-lg border border-[var(--warn)] p-3", "data-role": "kho-khac-nhau",
                    for c in all.iter() {
                        h3 { class: LABEL, {label(&c.cot)} }
                        p { {t("kho.clash_now")} ": " b { {said_as(&c.dang_dung)} } }
                        p { {t("kho.clash_new")} ": " b { {said_as(&c.bang_chung_ghi)} } }
                    }
                    if let Some(s) = &all[0].goi {
                        p { class: format!("break-words {NOTE}"), "{s}" }
                    }
                    div { class: "flex flex-wrap justify-end gap-2",
                        for (keep, role, words, values) in [
                            (true, "kho-giu", "kho.clash_keep", joined(&all, |c| &c.dang_dung)),
                            (false, "kho-lay", "kho.clash_take", joined(&all, |c| &c.bang_chung_ghi)),
                        ] {
                            button {
                                key: "{role}",
                                class: BTN,
                                r#type: "button",
                                "data-role": role,
                                "aria-label": "{t(words)} {values} ({all.iter().map(|c| label(&c.cot)).collect::<Vec<_>>().join(\", \")})",
                                disabled,
                                onclick: {
                                    let id = all[0].id;
                                    move |_| act.call((PROOF, json!({ "hanh_dong": "chon", "id": id, "giu": keep })))
                                },
                                {t(words)} " {values}"
                            }
                        }
                    }
                }
            }
            if !have.is_empty() {
                section { class: "flex flex-col gap-2",
                    h3 { class: LABEL, {t("kho.proof")} }
                    for (i, line) in have.into_iter().enumerate() {
                        Evidence { key: "{i}", line, on_open }
                    }
                }
            }
            if needs {
                if let Some(s) = about {
                    p { "{s}. " {t("kho.found_read")} }
                } else if again {
                    p { {t("kho.look_again")} }
                } else {
                    p { class: "font-semibold text-[var(--warn)]", {t("kho.found_none")} }
                }
                if let Some(line) = message {
                    Evidence { line, on_open }
                }
                ProofBox { proof: form, refused, on_enter: save }
            }
            if let Some(why) = said {
                p { class: "break-words text-[var(--err)]", role: "alert", {why} }
            }
        }
    }
}

/// A row without its value: a person types what someone answered, or takes an answer that waits.
#[component]
fn FillPanel(
    line: Wait,
    facts: Facts,
    /// Its cells; `None` while they are asked for.
    row: Option<Row>,
    refused: Option<String>,
    said: Option<String>,
    disabled: bool,
    act: Callback<(&'static str, Value)>,
    close: Callback<()>,
    /// To its record.
    to: Option<Callback<()>>,
    on_open: Callback<Opens>,
) -> Element {
    let ma = line.ma.clone();
    let cot = cell(&line.bang);
    let sheets = line.bang == SHEETS;
    let table = facts.table(&line.bang).cloned();
    let label = (table.iter().flat_map(|b| &b.cot))
        .find(|c| c.ten == cot)
        .map_or_else(|| cot.to_owned(), |c| c.nhan.clone());
    let waiting = answers(&line);
    // One person's answer goes in the boxes; any other is taken as it stands, with its own evidence.
    let one = match &waiting[..] {
        [a] if a.0.loai == "nguoi" => Some(a.clone()),
        _ => None,
    };
    let in_boxes = one.is_some();
    let of = |k: &str| {
        let o = one.as_ref().and_then(|a| a.0.o.get(k));
        o.map(text).unwrap_or_default()
    };
    let value = use_signal(|| one.as_ref().map(|a| a.1.clone()).unwrap_or_default());
    let who = use_signal(|| of("nguoi"));
    let day = use_signal(|| of("ngay"));
    let wrong: Signal<Wrong> = use_signal(|| None);
    let take = use_callback(move |id: Value| {
        act.call((
            PROOF,
            json!({ "hanh_dong": "chon", "id": id, "giu": false }),
        ))
    });
    // What an answer in the boxes was: sent as it is, the store keeps the evidence it came with.
    let same = one.as_ref().map(|(b, v)| {
        let boxes = [v.clone(), of("nguoi"), of("ngay")];
        (b.o.get("id").cloned(), boxes)
    });
    let send = {
        let label = label.to_lowercase();
        use_callback(move |(action, none): (&'static str, bool)| {
            let typed = match none {
                true => t("kho.fill_none").to_owned(),
                false => value.peek().trim().to_owned(),
            };
            let need = |what: &str| format!("{} {}.", t("kho.fill_need"), what.to_lowercase());
            if typed.is_empty() {
                return say(wrong, "kho-dien-gia-tri", need(&label));
            }
            let boxes = [
                typed.clone(),
                who.peek().trim().to_owned(),
                day.peek().clone(),
            ];
            if let Some((Some(id), was)) = &same
                && action == "dien"
                && *was == boxes
            {
                return take.call(id.clone());
            }
            let [_, name, date] = boxes;
            let of = |k: &str| match k {
                "nguoi" => name.clone(),
                "ngay" => date.clone(),
                "tra_loi" => typed.clone(),
                _ => String::new(),
            };
            let proof = match evidence("nguoi", of, false, None) {
                Ok(v) => v,
                Err((key, fault)) => {
                    let why = match (key, fault) {
                        (_, Fault::Day) => t("kho.bc_bad_day").to_owned(),
                        ("nguoi", _) => need(t("kho.fill_who")),
                        _ => need(t("kho.bc_ngay")),
                    };
                    return say(wrong, format!("kho-dien-{key}"), why);
                }
            };
            // What is no number goes as it is: the store says what is wrong with it.
            let number = typed.replace(',', ".").parse::<f64>();
            let v = match number {
                Ok(n) if !sheets => json!(n),
                _ => json!(typed),
            };
            let mut args = json!({ "hanh_dong": action, "ma": ma, "bang_chung": proof });
            args["gia_tri"] = json!({ cot: v });
            act.call((PROOF, args));
        })
    };
    let save = use_callback(move |()| send.call(("dien", false)));
    // The box a refusal is about shows it; any other stays at the foot.
    let desk = try_use_context::<Desk>();
    let at = refused.as_ref().and_then(|why| {
        let named = desk?.boxes(why);
        [cot, "bang_chung.nguoi", "bang_chung.ngay"]
            .into_iter()
            .find(|k| {
                named
                    .iter()
                    .any(|b| b == k || b.strip_prefix("gia_tri.") == Some(k))
            })
    });
    let refused_at = |k: &str| refused.clone().filter(|_| at == Some(k));
    let choose = !in_boxes;
    let differ = waiting.iter().any(|a| a.1 != waiting[0].1);
    rsx! {
        Panel {
            title: if line.dong.is_empty() { line.ma.clone() } else { line.dong.clone() },
            wide: true,
            refused: refused.clone().filter(|_| at.is_none()),
            close,
            foot: rsx! {
                if let Some(to) = to {
                    button { class: format!("mr-auto {BTN}"), r#type: "button", "data-role": "kho-mo-ho-so", onclick: move |_| to.call(()), {t("kho.to_record")} }
                }
                button { class: BTN, r#type: "button", "data-role": "kho-de-nghi", disabled, onclick: move |_| send.call(("them", false)), {t("kho.propose")} }
                if sheets {
                    button { class: BTN, r#type: "button", "data-role": "kho-khong-co", disabled, onclick: move |_| send.call(("dien", true)), {t("kho.fill_none")} }
                }
                button { class: MAIN, r#type: "button", "data-role": "kho-luu", disabled, onclick: move |_| save.call(()), {t("kho.fill_yes")} }
            },
            div { class: "flex flex-wrap items-center gap-2",
                p { class: NOTE, "{line.nhan}, {line.ma}" }
                IdButton { ma: line.ma.clone() }
            }
            div { class: "flex flex-wrap gap-1.5",
                span { class: "whitespace-nowrap rounded-md border border-[var(--warn)] px-2 text-xs text-[var(--warn)]", {line.vi.clone()} }
            }
            if let Some((b, r)) = table.as_ref().zip(row.as_ref()) {
                {facts_of(columns_of(b, r))}
            }
            if waiting.is_empty() {
                p { {t("kho.fill_why")} }
            } else {
                section { class: "flex flex-col gap-2", "data-role": "kho-tra-loi",
                    h3 { class: LABEL, {t("kho.fill_waiting")} }
                    if differ {
                        p { class: "text-[var(--warn)]", {t("kho.fill_two")} }
                    }
                    for (i, (b, v)) in waiting.into_iter().enumerate() {
                        div { key: "{i}", class: "flex min-w-0 flex-col gap-1.5",
                            p { "{label}: " b { {v.clone()} } }
                            Evidence { line: b.clone(), on_open }
                            if choose {
                                button {
                                    class: format!("self-end {BTN}"),
                                    r#type: "button",
                                    "data-role": "kho-lay",
                                    disabled,
                                    onclick: {
                                        let id = b.o.get("id").cloned().unwrap_or_default();
                                        move |_| take.call(id.clone())
                                    },
                                    {t("kho.fill_yes")} " {v}"
                                }
                            }
                        }
                    }
                }
            }
            section { class: "flex min-w-0 flex-col gap-2.5 border-t border-[var(--border-c)] pt-3",
                Field {
                    id: "kho-dien-gia-tri",
                    label: label.clone(),
                    value,
                    wrong,
                    hint: if sheets { t("kho.fill_sizes") } else { "" },
                    decimal: !sheets,
                    refused: refused_at(cot),
                    on_enter: save,
                }
                Field { id: "kho-dien-nguoi", label: t("kho.fill_who"), value: who, wrong, list: PEOPLE, refused: refused_at("bang_chung.nguoi"), on_enter: save }
                Field { id: "kho-dien-ngay", label: t("kho.bc_ngay"), value: day, wrong, date: true, refused: refused_at("bang_chung.ngay"), on_enter: save }
            }
            if let Some(why) = said {
                p { class: "break-words text-[var(--err)]", role: "alert", {why} }
            }
        }
    }
}

/// Every filtered row at once: it says how many before anything is written.
#[component]
fn GroupPanel(
    lines: Vec<Wait>,
    refused: Option<String>,
    disabled: bool,
    act: Callback<(&'static str, Value)>,
    close: Callback<()>,
) -> Element {
    /// Rows shown before the count of the others.
    const FIRST: usize = 12;
    let (have, every) = (whole(&lines, true), whole(&lines, false));
    let one_table = every.tables.len() == 1;
    let mut own = use_signal(|| have.ids.is_empty() && one_table);
    let table = lines.first().map(|w| w.bang.clone()).unwrap_or_default();
    let form = use_proof("kho-bc", &table);
    let by_hand = own() && one_table;
    let g = if by_hand { every.clone() } else { have.clone() };
    let n = g.ids.len();
    let taken: BTreeSet<&String> = g.ids.iter().collect();
    let rest = every.ids.iter().filter(|ma| !taken.contains(ma)).count();
    let skipped: BTreeSet<&String> = (lines.iter())
        .filter(|w| w.vi == NO_DATA && !taken.contains(&w.ma))
        .map(|w| &w.ma)
        .collect();
    let skipped = skipped.len();
    let of = |ma: &String| {
        (lines.iter().find(|w| w.ma == *ma))
            .cloned()
            .unwrap_or_default()
    };
    let shown: Vec<Wait> = g.ids.iter().take(FIRST).map(of).collect();
    let ids = g.ids.clone();
    let save = use_callback(move |()| {
        let mut args = json!({ "hanh_dong": "xac-nhan", "ma": ids });
        if !by_hand || form.put(&mut args) {
            act.call((PROOF, args));
        }
    });
    rsx! {
        Panel {
            title: t("kho.whole"),
            wide: true,
            refused: if by_hand { form.left(refused.clone()) } else { refused.clone() },
            close,
            foot: rsx! {
                button { class: BTN, r#type: "button", onclick: move |_| close.call(()), {t("kho.cancel")} }
                button { class: MAIN, r#type: "button", "data-role": "kho-luu", disabled: disabled || n == 0, onclick: move |_| save.call(()), {t("kho.confirm")} " {thousands(n as u64)} " {t("kho.whole_rows")} }
            },
            fieldset { class: "min-w-0",
                legend { class: LABEL, {t("kho.proof")} }
                for (typed, words, count) in [(false, "kho.whole_found", have.ids.len()), (true, "kho.whole_typed", every.ids.len())] {
                    label { key: "{words}", class: "flex cursor-pointer items-start gap-2 py-1.5",
                        input { class: "mt-1", "data-o": "true", r#type: "radio", name: "kho-nhom-bc", checked: own() == typed, disabled: typed && !one_table, onchange: move |_| own.set(typed) }
                        span { {t(words)} ": {thousands(count as u64)} " {t("kho.whole_rows")} }
                    }
                }
                if !one_table {
                    p { class: NOTE, {t("kho.whole_one_table")} }
                }
            }
            if n == 0 {
                p { {t("kho.whole_none")} }
            } else {
                p { role: "status",
                    "{thousands(n as u64)} " {t("kho.whole_rows")} " "
                    {t(if by_hand { "kho.whole_all" } else { "kho.whole_have" })}
                    if rest > 0 {
                        " {thousands(rest as u64)} " {t("kho.whole_rows")} " " {t("kho.whole_stay")}
                    }
                }
                p { class: NOTE, {t("kho.whole_ai")} }
                if n > AT_ONCE {
                    p { class: NOTE, {t("kho.whole_parts")} " {AT_ONCE} " {t("kho.whole_parts_left")} }
                }
                ul { class: "break-words",
                    for (words, count) in g.tables {
                        li { key: "{words}", class: "font-semibold", "{words}: {thousands(count as u64)}" }
                    }
                }
                ul { class: "break-words",
                    for w in shown {
                        li { key: "{w.ma}", class: "border-t border-[var(--border-c)] py-1.5 first:border-t-0",
                            {w.dong.clone()}
                            if !by_hand {
                                p { class: NOTE, {offered(&w)} }
                            }
                        }
                    }
                    if n > FIRST {
                        li { class: format!("pt-1.5 {NOTE}"), {t("kho.whole_more")} " {thousands((n - FIRST) as u64)} " {t("kho.whole_more_rows")} }
                    }
                }
            }
            if skipped > 0 {
                p { class: "text-[var(--warn)]", "data-role": "kho-bo-qua", "{thousands(skipped as u64)} " {t("kho.whole_rows")} " " {t("kho.fill_skipped")} }
            }
            if by_hand {
                ProofBox { proof: form, refused, on_enter: save }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::a11y::assert_controls_named;
    use crate::plugin_kho_bc::tests::desk;
    use crate::plugin_kho_muc::tests::{data, kho};
    use ahw_core::plugin_kho_bc::MOVED;
    use serde_json::json;

    /// Invented rows: two words with something on offer, one without, one bend that disagrees.
    fn waits() -> Vec<Wait> {
        let one = |ma: &str, bang: &str, nhan: &str, dong: &str, vi: &str, more: Value| {
            let mut v = json!({ "ma": ma, "bang": bang, "nhan": nhan, "dong": dong, "vi": vi });
            (v.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
            serde_json::from_value::<Wait>(v).unwrap()
        };
        let tin = json!({ "loai": "don", "don": "900112", "id_don": 7, "tin": "4", "trich": "đo lại denta" });
        let mut cho = tin.clone();
        cho["id"] = 31.into();
        cho["goi"] = "Đơn 900113, tin 1: «hình thử»".into();
        cho["trang_thai"] = "de_nghi".into();
        vec![
            one(
                "T-TN-0001",
                "thuat_ngu",
                "Thuật ngữ",
                "Denta",
                LACKS,
                json!({ "goi_y": { "so_don": 11, "bang_chung": tin } }),
            ),
            one(
                "T-TN-0002",
                "thuat_ngu",
                "Thuật ngữ",
                "Hình thử",
                LACKS,
                json!({ "de_nghi": [cho] }),
            ),
            one(
                "T-TN-0003",
                "thuat_ngu",
                "Thuật ngữ",
                "Từ lạ",
                LACKS,
                json!({ "goi_y": { "truong_hop": "D-TH-0001" } }),
            ),
            one(
                "T-CD-0002",
                "cong_doan",
                "Công đoạn",
                "Khoan",
                LACKS,
                json!({}),
            ),
            one(
                "T-CD-0002",
                "cong_doan",
                "Công đoạn",
                "Khoan",
                MOVED,
                json!({}),
            ),
            one(
                "D-B90-0005",
                "be_90",
                "Bẻ 90°",
                "SUS · 2 · V12",
                DIFFERS,
                json!({ "khac_nhau": [{ "id": 44, "cot": "denta", "dang_dung": 3.4, "bang_chung_ghi": 3.6, "goi": "Đơn 900112, tin 9" }] }),
            ),
        ]
    }

    fn ids(all: Vec<&Wait>) -> Vec<&str> {
        all.into_iter().map(|w| w.ma.as_str()).collect()
    }

    #[test]
    fn the_list_is_filtered_by_table_reason_and_words() {
        let all = waits();
        assert_eq!(filtered(&all, "", "", "").len(), 6);
        assert_eq!(ids(filtered(&all, "cong_doan", "", "")), ["T-CD-0002"; 2]);
        assert_eq!(ids(filtered(&all, "", MOVED, "")), ["T-CD-0002"]);
        assert_eq!(ids(filtered(&all, "", "", "HÌNH  thử")), ["T-TN-0002"]);
        assert_eq!(ids(filtered(&all, "", "", "b90-0005")), ["D-B90-0005"]);
        // The words of what is on offer are looked in too.
        assert_eq!(ids(filtered(&all, "", "", "900113")), ["T-TN-0002"]);
    }

    /// Three pages of answers: two of the list, one of what was found for the words.
    #[test]
    fn the_pages_of_the_list_come_together_with_what_was_found() {
        let line = |n: u64, bang: &str| json!({ "ma": format!("T-{n}"), "bang": bang, "dong": n.to_string(), "vi": LACKS });
        let page = |from: u64, to: u64| json!({ "tong": 1002, "dong": (from..to).map(|n| line(n, if n < 900 { "be_90" } else { WORDS })).collect::<Vec<_>>() });
        let mut data = Map::new();
        let mut seen = BTreeMap::new();
        assert_eq!(merge(&data, &seen), None);
        data.insert("cho:1".into(), page(1000, 1002));
        data.insert("cho:0".into(), page(0, 1000));
        let all = merge(&data, &seen).unwrap();
        assert_eq!((all.len(), all[1001].ma.as_str()), (1002, "T-1001"));
        // The row stays where it is until every word was looked for; then what has something comes first.
        seen.insert("T-1001".to_owned(), json!({ "so_don": 3 }));
        let all = merge(&data, &seen).unwrap();
        assert_eq!(
            (all[0].ma.as_str(), offered(&all[1001]).is_empty()),
            ("T-0", false)
        );
        for w in &all {
            seen.entry(w.ma.clone()).or_default();
        }
        assert_eq!(merge(&data, &seen).unwrap()[0].ma, "T-1001");
        // Two rows were confirmed: the second page is an old answer now.
        data.insert(
            "cho:0".into(),
            json!({ "tong": 1000, "dong": page(0, 1000)["dong"] }),
        );
        assert_eq!(merge(&data, &seen).unwrap().len(), 1000);
    }

    #[test]
    fn a_big_group_goes_in_parts() {
        let mut left: Vec<String> = (0..250).map(|n| n.to_string()).collect();
        let sent: Vec<usize> = (0..4).map(|_| part(&mut left).len()).collect();
        assert_eq!(sent, [100, 100, 50, 0]);
        let mut left = vec!["a".to_owned(), "b".to_owned()];
        assert_eq!(
            (part(&mut left), left.len()),
            (vec!["a".to_owned(), "b".to_owned()], 0)
        );
    }

    /// The store orders the words by ID, whatever order the screen shows.
    #[test]
    fn the_words_are_looked_for_a_few_at_a_time_and_never_twice() {
        let line = |n: u64, vi: &str| Wait {
            ma: format!("T-TN-{n:04}"),
            bang: WORDS.into(),
            vi: vi.into(),
            ..Wait::default()
        };
        let mut lines: Vec<Wait> = (1..=60).rev().map(|n| line(n, LACKS)).collect();
        lines.push(line(1, DIFFERS));
        lines.push(Wait {
            ma: "D-B9-0001".into(),
            bang: "be_90".into(),
            vi: LACKS.into(),
            ..Wait::default()
        });
        let mut seen = BTreeMap::new();
        let from = |q: Option<Value>| q.map(|q| q["args"]["tu"].as_u64().unwrap());
        assert_eq!(from(to_find(&lines, &seen, None, true)), Some(0));
        for n in 1..=25 {
            seen.insert(format!("T-TN-{n:04}"), Value::Null);
        }
        // Word 1 has two lines there.
        let next = to_find(&lines, &seen, None, true);
        assert_eq!(from(next.clone()), Some(26));
        assert_eq!(next.unwrap()["args"]["gioi_han"], json!(FIND));
        // A panel is open: only its own word, once.
        assert_eq!(to_find(&lines, &seen, None, false), None);
        assert_eq!(to_find(&lines, &seen, Some("D-B9-0001"), false), None);
        assert_eq!(to_find(&lines, &seen, Some("T-TN-0009"), false), None);
        let one = to_find(&lines, &seen, Some("T-TN-0040"), false).unwrap();
        assert_eq!(one["args"]["tim"], json!("T-TN-0040"));
        for w in &lines {
            seen.entry(w.ma.clone()).or_default();
        }
        assert_eq!(to_find(&lines, &seen, None, true), None);
    }

    #[test]
    fn a_line_says_what_was_found_for_it() {
        let words: Vec<String> = waits().iter().map(offered).collect();
        assert!(words[0].contains("11 đơn"), "{words:?}");
        assert!(words[1].contains("hình thử"), "{words:?}");
        assert!(words[2].contains("trường hợp"), "{words:?}");
        assert_eq!(words[3], "");
        // A case names no message: nothing to confirm it with.
        let can: Vec<bool> = waits().iter().map(|w| offer(w).is_some()).collect();
        assert_eq!(can, [true, true, false, false, false, false]);
    }

    #[test]
    fn a_whole_group_holds_each_row_once_and_no_disagreement() {
        let g = whole(&waits(), true);
        assert_eq!(g.ids, ["T-TN-0001", "T-TN-0002"]);
        let g = whole(&waits(), false);
        assert_eq!(g.ids, ["T-TN-0001", "T-TN-0002", "T-TN-0003", "T-CD-0002"]);
        let tables = [("Thuật ngữ".to_owned(), 3), ("Công đoạn".to_owned(), 1)];
        assert_eq!(g.tables, tables);
    }

    #[test]
    fn a_row_leads_to_its_record() {
        let (kho, facts) = (kho(), Facts::read(&data()));
        let to = |ma: &str, b: &str| {
            let (place, id) = record_of(ma, b, &kho, &facts)?;
            Some((format!("{:?}", place.sec), id))
        };
        let some = |s: &str, id: &str| Some((s.to_owned(), Some(id.to_owned())));
        assert_eq!(to("D-KN-0002", "khuon"), some("Dies", "2"));
        assert_eq!(to("T-VL-0001", "vat_lieu"), some("Materials", "SUS304 2B"));
        assert_eq!(to("T-NCT-0003", "nhom_ct"), some("Firms", "nhom:3"));
        assert_eq!(to("D-DON-0007", "don"), some("Orders", "7"));
        assert_eq!(to("T-VL-0999", "vat_lieu"), None);
    }

    fn holds(h: &str, all: &[&str]) {
        for words in all {
            assert!(h.contains(words), "{words}: {h}");
        }
    }

    fn panel(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        h
    }

    fn one(ma: &str, proof: Value) -> Element {
        desk("An");
        let lines: Vec<Wait> = waits().into_iter().filter(|w| w.ma == ma).collect();
        let act = use_callback(|_: (&'static str, Value)| {});
        let close = use_callback(|()| {});
        let on_open = use_callback(|_: Opens| {});
        let proof = serde_json::from_value::<Proof>(proof).ok();
        rsx! { WaitPanel { lines, facts: Facts::read(&data()), row: None, proof, refused: None, said: None, disabled: false, act, close, to: close, on_open } }
    }

    /// The column "Nguồn" of the row is evidence to look for: it is shown when the store worked out none.
    #[test]
    fn a_row_that_waits_shows_what_its_own_source_says() {
        fn with(proof: Value) -> Element {
            desk("An");
            let mut lines: Vec<Wait> = waits();
            lines.retain(|w| w.ma == "T-CD-0002");
            for l in &mut lines {
                l.nguon = Some("Sổ tay xưởng".into());
            }
            let act = use_callback(|_: (&'static str, Value)| {});
            let close = use_callback(|()| {});
            let on_open = use_callback(|_: Opens| {});
            let proof = serde_json::from_value::<Proof>(proof).ok();
            rsx! { WaitPanel { lines, facts: Facts::read(&data()), row: None, proof, refused: None, said: None, disabled: false, act, close, to: close, on_open } }
        }
        let h = panel(|| with(json!({ "co": false })));
        holds(&h, &["Nguồn đang ghi: Sổ tay xưởng"]);
        let h = panel(|| with(json!({ "co": false, "tu_dong": "Bảng cũ" })));
        assert!(
            h.contains("Nguồn đang ghi: Bảng cũ") && !h.contains("Sổ tay"),
            "{h}"
        );
    }

    #[test]
    fn kn_33_a_word_shows_what_was_found_and_can_be_confirmed_or_proposed() {
        let h = panel(|| one("T-TN-0001", json!({ "co": false })));
        holds(
            &h,
            &[
                "11 đơn",
                "value=\"900112\"",
                "đo lại denta",
                "Mở tin",
                "kho-de-nghi",
                "kho-luu",
                "kho-mo-ho-so",
            ],
        );
        let h = panel(|| {
            one(
                "T-CD-0002",
                json!({ "co": true, "tu_dong": "Bảng cũ", "bang_chung": [{ "loai": "don", "don": "900112", "tin": "4", "goi": "Đơn 900112, tin 4 (Nguồn đã đổi)", "trang_thai": "du", "doi_nguon": true }] }),
            )
        });
        holds(
            &h,
            &[
                "Bảng cũ",
                "Nguồn đã đổi",
                "Đơn 900112, tin 4</p>",
                t("kho.look_again"),
                "value=\"900112\"",
            ],
        );
        let h = panel(|| one("T-CD-0002", json!({ "co": false })));
        holds(&h, &[t("kho.found_none")]);
    }

    #[test]
    fn two_that_disagree_are_shown_side_by_side() {
        let h = panel(|| one("D-B90-0005", json!({ "co": true })));
        holds(
            &h,
            &["3.4", "3.6", "Đơn 900112, tin 9", "kho-giu", "kho-lay"],
        );
        // Nothing is missing: there is no evidence to type.
        assert!(!h.contains("kho-bc-don"), "{h}");
    }

    /// The store settles a piece of evidence whole: every cell it says another value for.
    #[test]
    fn one_evidence_about_two_cells_is_settled_once() {
        fn app() -> Element {
            desk("An");
            let clash = |cot: &str, now: Value, new: f64| json!({ "id": 152, "cot": cot, "dang_dung": now, "bang_chung_ghi": new, "goi": "Đơn Z-008, tệp ban-ve.txt" });
            let line = json!({ "ma": "D-B90-0005", "bang": "be_90", "dong": "SUS · 3", "vi": DIFFERS, "khac_nhau": [clash("l_min", Value::Null, 9.0), clash("denta", json!(3.4), 3.6)] });
            let lines = vec![serde_json::from_value(line).unwrap()];
            let act = use_callback(|_: (&'static str, Value)| {});
            let close = use_callback(|()| {});
            let on_open = use_callback(|_: Opens| {});
            rsx! { WaitPanel { lines, facts: Facts::read(&data()), row: None, proof: None, refused: None, said: None, disabled: false, act, close, on_open } }
        }
        let h = panel(app);
        assert_eq!(h.matches("\"kho-lay\"").count(), 1, "{h}");
        assert_eq!(h.matches("\"kho-giu\"").count(), 1, "{h}");
        holds(&h, &["9.0, 3.6", t("kho.not_yet")]);
    }

    /// Invented sheets without a size: nobody answered, one answered, two do not agree, two agree.
    fn blanks() -> Vec<Wait> {
        let says = |id: u64, name: &str, kho: &str| {
            json!({ "id": id, "loai": "nguoi", "nguoi": name, "ngay": "2026-01-05", "tra_loi": kho,
                "goi": format!("{name} xác nhận"), "trang_thai": "de_nghi", "gia_tri": { "kho": kho } })
        };
        let one = |n: u64, all: Vec<Value>| {
            serde_json::from_value::<Wait>(
                json!({ "ma": format!("D-KT-{n:04}"), "bang": SHEETS, "nhan": "Khổ tấm",
                "dong": format!("THÉP-A · {n} · có sẵn"), "vi": NO_DATA, "de_nghi": all }),
            )
            .unwrap()
        };
        vec![
            one(1, vec![]),
            one(2, vec![says(41, "Bình", "5x10")]),
            one(3, vec![says(42, "Bình", "5x10"), says(43, "Chi", "4x8")]),
            one(4, vec![says(44, "Bình", "5x10"), says(45, "Chi", "5x10")]),
        ]
    }

    /// TD-8 on the screen: a group holds only the rows with one answer, and one evidence for all fills
    /// none of them.
    #[test]
    fn td_8_a_group_takes_only_the_blanks_with_one_answer_and_says_how_many_it_skips() {
        fn app() -> Element {
            desk("An");
            let act = use_callback(|_: (&'static str, Value)| {});
            let close = use_callback(|()| {});
            rsx! { GroupPanel { lines: blanks(), refused: None, disabled: false, act, close } }
        }
        assert_eq!(whole(&blanks(), true).ids, ["D-KT-0002", "D-KT-0004"]);
        assert_eq!(whole(&blanks(), false).ids, Vec::<String>::new());
        let h = panel(app);
        holds(
            &h,
            &[
                "Xác nhận 2 dòng",
                "2 dòng Thiếu dữ liệu bỏ qua",
                "5x10: Bình",
            ],
        );
        // The other reasons keep both ways, with no word of blanks.
        let mixed: Vec<Wait> = waits().into_iter().chain(blanks()).collect();
        assert_eq!(whole(&mixed, true).ids.len(), 4);
        assert_eq!(whole(&mixed, false).ids.len(), 4);
    }

    fn fill(n: usize) -> String {
        fn app(n: usize) -> Element {
            desk("An");
            let act = use_callback(|_: (&'static str, Value)| {});
            let close = use_callback(|()| {});
            let on_open = use_callback(|_: Opens| {});
            rsx! { FillPanel { line: blanks()[n].clone(), facts: Facts::read(&data()), row: None, refused: None, said: None, disabled: false, act, close, to: None, on_open } }
        }
        let mut dom = VirtualDom::new_with_props(app, n);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        h
    }

    #[test]
    fn a_blank_asks_for_the_value_who_answered_and_the_day() {
        let h = fill(0);
        holds(
            &h,
            &[
                "kho-dien-gia-tri",
                "Người trả lời",
                "kho-dien-ngay",
                "Không có",
                "Duyệt",
                "Kho không đoán",
            ],
        );
        assert!(!h.contains("kho-lay"), "{h}");
        // The one answer is in the boxes already.
        let h = fill(1);
        holds(
            &h,
            &["value=\"5x10\"", "value=\"Bình\"", "value=\"2026-01-05\""],
        );
        assert!(!h.contains("kho-lay"), "{h}");
        // Two that differ: a person takes one.
        let h = fill(2);
        assert_eq!(h.matches("\"kho-lay\"").count(), 2, "{h}");
        holds(&h, &["Duyệt 5x10", "Duyệt 4x8", t("kho.fill_two")]);
        assert!(!fill(3).contains(t("kho.fill_two")));
    }

    #[test]
    fn a_group_says_how_many_rows_before_it_is_confirmed() {
        fn app() -> Element {
            desk("An");
            let act = use_callback(|_: (&'static str, Value)| {});
            let close = use_callback(|()| {});
            rsx! { GroupPanel { lines: waits(), refused: None, disabled: false, act, close } }
        }
        let h = panel(app);
        holds(
            &h,
            &["2 dòng", "Xác nhận 2 dòng", "Denta", "Hình thử", "4 dòng"],
        );
    }
}
