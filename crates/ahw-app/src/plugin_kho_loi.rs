//! G26: the tab "Lỗi" of the knowledge store: every error with its own 8D sheet, the common groups,
//! the checklist and the standards with who checks each of them, and the form that reports an error.

use std::collections::BTreeSet;

use ahw_core::plugin_kho::Kho;
use ahw_core::plugin_kho_du::{DATA, text};
use ahw_core::plugin_kho_loi::{
    CHECKED_RULES, CHECKLIST, CheckLine, CheckedRule, FAULTS, FEW, Fault, FaultGroup, FaultSheet,
    Faults, Filled, Lack, REPORTERS, Report, RuleSieve, STEPS, SheetLine, SheetStep, Sieve,
    add_line, alike, chains, change_line, drop_line, faults_query, is_called, kinds, move_fault,
    read_rows, reply, sheet_query, take_fault, take_line,
};
use dioxus::prelude::*;
use serde_json::{Map, Value};

use crate::plugin_kho::{
    Act, BOX, BTN, Choice, Field, LABEL, MAIN, MINOR, NOTE, Panel, SMALL, Wrong, focus, say,
};
use crate::plugin_kho_bang::{Note, toast, use_kept_talk};
use crate::plugin_kho_bc::{Ask, AskBox, use_ask};
use crate::plugin_kho_cap::IdButton;
use crate::plugin_kho_don::{OK_TAG, PLAIN_TAG, WARN_TAG, when_day};
use crate::plugin_kho_ho_so::{Go, use_aim};
use crate::plugin_kho_muc::{Facts, Place, Sec, Spot, thousands};
use crate::plugin_tab::Run;
use crate::strings::t;

/// Lines put on the page at a time.
const SHOWN: usize = 60;
/// Earlier errors shown beside a new one.
const ALIKE: usize = 5;
/// The order the checklist is worked through in.
const TIMES: [&str; 5] = ["Đọc đơn", "Vẽ", "Bẻ", "Repeat", "Trước khi nộp"];
const WAYS: [&str; 4] = ["Máy kiểm", "Máy + AI", "AI kiểm", "Tham khảo"];
const BLUE_TAG: &str = "inline-block whitespace-nowrap rounded-md border border-[var(--accent-c)] px-2 text-xs text-[var(--accent-c)]";
const WARN: &str = "text-[var(--warn)]";

/// How far a report is: the error itself, then line after line of its sheet. The store takes one
/// change at a time.
#[derive(Debug, Clone, PartialEq, Default)]
enum Stage {
    #[default]
    Idle,
    Adding(Box<Report>),
    /// The ID of the new error, and the lines not written yet; the first is on its way.
    Lines(String, Vec<Value>),
    /// The offers of a step a person takes at once; the first is on its way.
    Taking(Vec<SheetLine>),
}

/// The line of a sheet that is being written: its step, and the old line when it is not a new one.
#[derive(Debug, Clone, PartialEq)]
struct Editing {
    step: String,
    line: Option<SheetLine>,
}

#[component]
pub(crate) fn FaultsView(
    place: Place,
    kho: Option<Kho>,
    facts: Facts,
    /// The store has said which tables it has.
    asked: bool,
    /// Goes up when another part of the screen changed the store.
    stamp: u32,
    rev: u32,
    disabled: bool,
    run: EventHandler<Run>,
    /// The chosen error or group; without one the first of the list.
    pick: Signal<Option<String>>,
    /// On a narrow screen the sheet covers the list.
    cover: Signal<bool>,
    on_go: Callback<Go>,
    on_table: Callback<()>,
    on_made: Callback<()>,
) -> Element {
    let sec = place.sec;
    let (mut pick, mut cover) = (pick, cover);
    let there = facts.has_sheets();
    let sieve = use_signal(Sieve::default);
    let shown = use_signal(|| SHOWN);
    let mut report = use_signal(|| false);
    let mut edit: Signal<Option<Editing>> = use_signal(|| None);
    let mut stage = use_signal(Stage::default);
    let mut next: Signal<Option<Value>> = use_signal(|| None);
    let mut said: Signal<Option<String>> = use_signal(|| None);
    let mut wrote = use_signal(|| 0u32);
    let ask = use_ask();
    // The questions depend on what was answered before: which error is the first, say.
    let mut answers = use_signal(Map::new);
    let all = use_memo(move || reply::<Faults>(&answers.read(), &faults_query()));

    let now = Sieve {
        group: match &place.spot {
            Spot::Branch(b) => Some(b.clone()),
            _ => None,
        },
        ..sieve()
    };
    let faults = all.read().clone().and_then(Result::ok).unwrap_or_default();
    let list: Vec<Fault> = (faults.loi.iter())
        .filter(|f| now.takes(f))
        .cloned()
        .collect();
    let id = pick();
    let fault = (sec == Sec::Faults).then(|| {
        let named = |id: &String| faults.loi.iter().find(|f| f.is_called(id));
        (id.as_ref().and_then(named).or(list.first())).cloned()
    });
    let fault = fault.flatten();
    let group = (sec == Sec::Common).then(|| {
        let named = |id: &String| faults.nhom.iter().find(|g| key_of(g, id));
        (id.as_ref().and_then(named).or(faults.nhom.first())).cloned()
    });
    let group = group.flatten();
    let ma = (fault.as_ref().map(|f| f.ma_id.clone()))
        .or_else(|| group.as_ref().and_then(|g| g.ma_id.clone()));

    let mut wanted = vec![];
    if there {
        if matches!(sec, Sec::Faults | Sec::Common) || report() {
            wanted.push(faults_query());
        }
        wanted.extend(ma.as_deref().map(sheet_query));
    }
    let nothing_to_ask = wanted.is_empty();
    let made = use_callback(move |()| {
        edit.set(None);
        wrote += 1;
    });
    let talk = use_kept_talk(wanted, kho.as_ref(), rev, disabled, run, made);
    let settled = nothing_to_ask || talk.settled;
    use_effect(move || answers.set(talk.data.read().clone()));
    use_effect(use_reactive!(|stamp| {
        if stamp > 0 {
            talk.again.call(());
        }
    }));

    // A report goes on with its next line once the last change was made.
    let end = use_callback(move |ma: Option<String>| {
        on_made.call(());
        on_go.call((Place::new(Sec::Faults, Spot::Main), ma));
    });
    use_effect(move || {
        if wrote() == 0 {
            return;
        }
        let (ma, rest) = match stage.take() {
            Stage::Idle => return on_made.call(()),
            Stage::Adding(r) => {
                report.set(false);
                let ma = (talk.done.peek().as_ref()).map_or_else(String::new, |d| d.ma_id.clone());
                let rest = r.lines(&ma);
                if ma.is_empty() {
                    if !rest.is_empty() {
                        said.set(Some(unwritten(t("kho.f_no_id"), &rest, "")));
                    }
                    return end.call(None);
                }
                (ma, rest)
            }
            Stage::Lines(ma, rest) => (ma, rest.into_iter().skip(1).collect()),
            Stage::Taking(rest) => {
                let rest: Vec<SheetLine> = rest.into_iter().skip(1).collect();
                return match rest.first().map(|l| take_line(&l.id)) {
                    None => on_made.call(()),
                    Some(line) => {
                        stage.set(Stage::Taking(rest));
                        next.set(Some(line));
                    }
                };
            }
        };
        match rest.first().cloned() {
            None => end.call(Some(ma)),
            Some(line) => {
                stage.set(Stage::Lines(ma, rest));
                next.set(Some(line));
            }
        }
    });
    let ready = !disabled && settled;
    use_effect(use_reactive!(|ready| {
        if ready && let Some(line) = next() {
            next.set(None);
            talk.act.call((DATA, line));
        }
    }));
    let failed = (talk.refused)().or_else(|| (talk.lost)().then(|| t("kho.ask_failed").to_owned()));
    let why_not = failed.clone();
    use_effect(use_reactive!(|failed| {
        let Some(why) = failed else { return };
        match stage.take() {
            // The error is there; what its sheet lacks is said, so that nobody has to remember it.
            Stage::Lines(ma, rest) => {
                next.set(None);
                said.set(Some(unwritten(t("kho.f_half"), &rest, &why)));
                end.call(Some(ma));
            }
            Stage::Taking(rest) => {
                next.set(None);
                said.set(Some(left_words(&rest, &why)));
                on_made.call(());
            }
            Stage::Idle | Stage::Adding(_) => {}
        }
    }));
    // Between two changes of one press nothing else may be pressed.
    let disabled = disabled || next.read().is_some();
    let act = use_callback(move |v: Value| {
        stage.set(Stage::Idle);
        said.set(None);
        talk.act.call((DATA, v));
    });
    let take_all = use_callback(move |all: Vec<SheetLine>| {
        let Some(first) = all.first().map(|l| take_line(&l.id)) else {
            return;
        };
        said.set(None);
        stage.set(Stage::Taking(all));
        talk.act.call((DATA, first));
    });
    let add = use_callback(move |r: Report| {
        said.set(None);
        let first = r.add();
        stage.set(Stage::Adding(Box::new(r)));
        talk.act.call((DATA, first));
    });

    use_aim(ma.is_some());
    let choose = use_callback(move |id: String| {
        pick.set(Some(id));
        edit.set(None);
        ask.forget();
        cover.set(true);
        focus("#kho-ve-ds");
    });
    let shut = use_callback(move |()| {
        report.set(false);
        focus("#kho-bao-loi");
    });
    let confirmed = use_callback(move |(_, v, _): Act| act.call(v));
    if !there {
        let old = !facts.tables.is_empty();
        let has_list = facts.table(FAULTS).is_some();
        return rsx! {
            section { class: "flex min-w-0 flex-1 flex-col items-center justify-center gap-2 px-5 py-12 text-center",
                if old {
                    div { class: "flex flex-col items-center gap-2", role: "status", "data-role": "kho-loi-ban-cu",
                        h3 { class: "text-base font-semibold", {t("kho.f_old")} }
                        p { class: "max-w-[52ch] text-[var(--text-muted)]", {t("kho.f_old_why")} }
                        if has_list {
                            button { class: BTN, r#type: "button", "data-role": "kho-bang-loi-cu", onclick: move |_| on_go.call((Place { as_table: true, ..Place::new(Sec::Faults, Spot::Main) }, None)), {t("kho.f_old_table")} }
                        }
                    }
                } else {
                    p { class: "text-[var(--text-muted)]", role: "status", {t(if asked { "kho.ask_failed" } else { "plugintab.loading" })} }
                }
            }
        };
    }
    let buttons = rsx! {
        div { class: "flex flex-wrap gap-2 [@container(min-width:860px)]:ml-auto",
            button { class: BTN, r#type: "button", "data-role": "kho-dang-bang", onclick: move |_| on_table.call(()), {t("kho.as_table")} }
            button { id: "kho-bao-loi", class: MAIN, r#type: "button", "aria-expanded": report().to_string(), onclick: move |_| {
                report.set(true);
                focus("#kho-ben [data-o]");
            }, {t("kho.f_report")} }
        }
    };
    let sheet = (ma.as_deref()).and_then(|m| reply::<FaultSheet>(&answers.read(), &sheet_query(m)));
    let names: Vec<String> = (faults.nhom.iter())
        .filter(|g| g.ma_id.is_some())
        .map(|g| g.ten.clone())
        .collect();
    let none = !matches!(*all.read(), Some(Ok(_)));
    let unread = matches!(*all.read(), Some(Err(_)));
    let refused = (talk.refused)();
    let page = rsx! {
        article {
            class: if cover() { "kt-hs kt-mo" } else { "kt-hs" },
            "aria-label": t("kho.f_sheet"),
            "data-role": "kho-phieu",
            button { id: "kho-ve-ds", class: format!("kt-ve {SMALL}"), r#type: "button", onclick: move |_| {
                cover.set(false);
                focus("#kho-khung [aria-current=\"true\"] button, #kho-khung [aria-current=\"true\"]");
            }, {t("kho.to_list")} }
            if let Some(f) = fault.clone() {
                FaultHead { key: "{f.ma_id}", fault: f, groups: names.clone(), disabled, act, ask, on_go }
            } else if let Some(g) = group.clone() {
                {group_head(&g, &faults, sheet.as_ref().and_then(|s| s.as_ref().ok()), on_go)}
            }
            AskBox { ask, disabled, act: confirmed }
            if let Some(why) = refused.clone().filter(|_| sheet.is_some() && edit.read().is_none() && said.read().is_none()) {
                p { class: "break-words text-[var(--err)]", role: "alert", "data-role": "kho-loi", {why} }
            }
            if let Some(why) = said() {
                p { class: "whitespace-pre-line break-words text-[var(--err)]", role: "alert", "data-role": "kho-chua-ghi", {why} }
            }
            match (sheet, &ma) {
                (Some(Err(_)), Some(_)) => rsx! { Note { words: t("kho.f_unread"), on_retry: talk.again } },
                (Some(Ok(s)), Some(m)) => rsx! {
                    Sheet { key: "{m}", sheet: s, fault: fault.clone(), edit, refused: refused.clone(), disabled, act, take_all, ask, on_go }
                },
                (None, Some(_)) if settled => rsx! { Note { words: (talk.refused)().unwrap_or_else(|| t("kho.ask_failed").to_owned()), on_retry: talk.again } },
                (None, Some(_)) => rsx! { Note { words: t("plugintab.loading"), loading: true } },
                (_, None) => rsx! {
                    if !none {
                        p { class: NOTE, {t(if group.is_some() { "kho.f_no_sheet" } else { "kho.pick_one" })} }
                    }
                },
            }
        }
    };
    let waits = rsx! {
        if unread {
            Note { words: t("kho.f_unread"), on_retry: talk.again }
        } else if none && settled {
            Note { words: (talk.refused)().unwrap_or_else(|| t("kho.ask_failed").to_owned()), on_retry: talk.again }
        } else if none {
            Note { words: t("plugintab.loading"), loading: true }
        }
    };
    rsx! {
        match sec {
            Sec::Checklist => rsx! {
                CheckView { read: read_rows::<CheckLine>(facts.rows(CHECKLIST)), loading: !asked, pick: id, {buttons} }
            },
            Sec::Checks => rsx! {
                RulesView { read: read_rows::<CheckedRule>(facts.rows(CHECKED_RULES)), loading: !asked, pick: id, {buttons} }
            },
            Sec::Common => rsx! {
                section { class: "kt-ds kl-nhom", "aria-label": sec.title(),
                    {buttons}
                    div { id: "kho-khung", class: "min-h-0 flex-1 overflow-auto", tabindex: "-1", "aria-label": t("kho.list"), "aria-busy": (!settled).to_string(),
                        {waits}
                        {group_list(&faults, group.as_ref(), choose)}
                    }
                }
                if !report() {
                    {page}
                }
            },
            _ => rsx! {
                section { class: "kl-ds", "aria-label": sec.title(),
                    {filters(&faults, &now, sieve, shown, pick, on_go)}
                    div { class: "flex shrink-0 flex-wrap items-center gap-2",
                        p { class: NOTE, role: "status", "data-role": "kho-so-loi", {count_words(&list, &faults, none)} }
                        {buttons}
                    }
                    div { id: "kho-khung", class: "kd-bang kd-cuon", tabindex: "0", "aria-label": t("kho.list"), "aria-busy": (!settled).to_string(),
                        {waits}
                        if !none {
                            FaultTable { empty: faults.loi.is_empty(), list, now: ma.clone(), shown, on_pick: choose, on_go }
                        }
                    }
                }
                if !report() {
                    {page}
                }
            },
        }
        if report() {
            ReportPanel { groups: names, all: faults.loi.clone(), refused: why_not, disabled, on_save: add, close: shut }
        }
        {toast(talk, disabled)}
    }
}

/// Whether a group is the one this ID or name stands for.
fn key_of(g: &FaultGroup, id: &str) -> bool {
    g.ten == id || g.ma_id.as_deref().is_some_and(|m| is_called(m, id))
}

/// What a report could not write, with the words that were typed.
fn unwritten(head: &str, rest: &[Value], why: &str) -> String {
    let mut all = vec![format!("{head} {why}").trim().to_owned()];
    all.extend(rest.iter().map(|v| {
        format!(
            "{}: {}",
            text(&v["dong"]["loai"]),
            text(&v["dong"]["noi_dung"])
        )
    }));
    all.join("\n")
}

/// The offers that were not taken, and why the store stopped.
fn left_words(rest: &[SheetLine], why: &str) -> String {
    let mut all = vec![why.to_owned(), t("kho.f_take_left").to_owned()];
    all.extend(rest.iter().map(|l| format!("{}: {}", l.loai, l.noi_dung)));
    all.join("\n")
}

/// `3 lỗi. Khách báo 2, Nội bộ 1. 1 lỗi chờ nhận.`
fn count_words(list: &[Fault], all: &Faults, none: bool) -> String {
    if none {
        return String::new();
    }
    let counted: Vec<&Fault> = list.iter().filter(|f| !f.cho_nhan).collect();
    let by = |name: &str| counted.iter().filter(|f| f.bao == name).count() as u64;
    // Whoever else the store names comes after the three it always has.
    let named = REPORTERS
        .into_iter()
        .chain((all.bao.keys().map(String::as_str)).filter(|n| !REPORTERS.contains(n)));
    let parts: Vec<String> = named
        .map(|n| (n, by(n)))
        .filter(|(_, n)| *n > 0)
        .map(|(name, n)| format!("{name} {}", thousands(n)))
        .collect();
    let mut words = format!("{} {}.", thousands(counted.len() as u64), t("kho.f_unit"));
    if !parts.is_empty() {
        words = format!("{words} {}.", parts.join(", "));
    }
    match list.len() - counted.len() {
        0 => words,
        n => format!("{words} {n} {}.", t("kho.f_waiting")),
    }
}

/// A list to choose from, with its name for those who cannot see it.
fn select_box(
    id: &'static str,
    label: &'static str,
    value: &str,
    options: Vec<(String, String)>,
    on: Callback<String>,
) -> Element {
    let value = value.to_owned();
    rsx! {
        select {
            id,
            class: "h-8 min-w-0 max-w-full flex-[1_1_40%] rounded-lg border border-[var(--text-muted)] bg-[var(--surface)] px-2 [@container(min-width:860px)]:max-w-[210px] [@container(min-width:860px)]:flex-none",
            "data-role": id,
            "aria-label": t(label),
            onchange: move |e| on.call(e.value()),
            for (v, words) in options {
                option { key: "{v}", value: v.clone(), selected: v == value, {words} }
            }
        }
    }
}

fn pairs(all: &[(&str, &'static str)]) -> Vec<(String, String)> {
    (all.iter())
        .map(|(v, k)| ((*v).to_owned(), t(k).to_owned()))
        .collect()
}

/// The value of the choice that stands for the errors without a group.
const NO_GROUP: &str = "-";

fn filters(
    all: &Faults,
    now: &Sieve,
    mut sieve: Signal<Sieve>,
    mut shown: Signal<usize>,
    mut pick: Signal<Option<String>>,
    on_go: Callback<Go>,
) -> Element {
    // Another list begins at its top, with its first error open.
    let mut change = move |f: &dyn Fn(&mut Sieve)| {
        f(&mut sieve.write());
        shown.set(SHOWN);
        pick.set(None);
    };
    let mut groups = pairs(&[("", "kho.f_any_group")]);
    groups.extend((all.nhom.iter()).map(|g| match g.ma_id {
        Some(_) => (g.ten.clone(), g.ten.clone()),
        None => (NO_GROUP.to_owned(), t("kho.f_no_group").to_owned()),
    }));
    let group = match now.group.as_deref() {
        None => "",
        Some("") => NO_GROUP,
        Some(g) => g,
    };
    let mut from = pairs(&[("", "kho.f_any_from")]);
    from.extend(REPORTERS.map(|r| (r.to_owned(), r.to_owned())));
    let lacks = pairs(&[
        ("", "kho.f_any_lack"),
        ("nn", "kho.f_lack_cause"),
        ("sua", "kho.f_lack_fix"),
        ("nhan", "kho.f_lack_offer"),
    ]);
    let lack = match now.lack {
        Lack::Nothing => "",
        Lack::Cause => "nn",
        Lack::Fix => "sua",
        Lack::Offer => "nhan",
    };
    let to_group = Callback::new(move |v: String| {
        shown.set(SHOWN);
        let spot = match v.as_str() {
            "" => Spot::Main,
            NO_GROUP => Spot::Branch(String::new()),
            _ => Spot::Branch(v),
        };
        on_go.call((Place::new(Sec::Faults, spot), None));
    });
    let to_from = Callback::new(move |v: String| change(&|s| s.from = v.clone()));
    let to_lack = Callback::new(move |v: String| {
        let lack = match v.as_str() {
            "nn" => Lack::Cause,
            "sua" => Lack::Fix,
            "nhan" => Lack::Offer,
            _ => Lack::Nothing,
        };
        change(&|s| s.lack = lack);
    });
    rsx! {
        div { class: "flex shrink-0 flex-wrap items-center gap-2",
            input {
                class: format!("{BOX} [@container(min-width:860px)]:w-[210px]"),
                r#type: "search",
                "data-role": "kho-tim",
                "aria-label": t("kho.f_find"),
                placeholder: t("kho.f_find"),
                value: now.find.clone(),
                oninput: move |e| change(&|s| s.find = e.value()),
            }
            {select_box("kho-f-nhom", "kho.f_group", group, groups, to_group)}
            {select_box("kho-f-bao", "kho.f_from", &now.from, from, to_from)}
            {select_box("kho-f-thieu", "kho.f_lack", lack, lacks, to_lack)}
        }
    }
}

/// Eight small boxes, D1 to D8, filled as far as each step is written.
fn eight(steps: [Filled; 8]) -> Element {
    let of = |f: Filled| {
        let all: Vec<String> = (1..=8)
            .zip(steps)
            .filter(|s| s.1 == f)
            .map(|(i, _)| format!("D{i}"))
            .collect();
        (!all.is_empty()).then(|| format!("{}: {}", f.words(), all.join(", ")))
    };
    let words: Vec<String> = [Filled::Whole, Filled::Part, Filled::Blank]
        .into_iter()
        .filter_map(of)
        .collect();
    rsx! {
        span { class: "kl-o8", role: "img", "aria-label": words.join(". "),
            for (i, f) in steps.into_iter().enumerate() {
                i { class: tone(f), title: "D{i + 1}, {STEPS[i]}: {f.words()}" }
            }
        }
    }
}

fn tone(f: Filled) -> &'static str {
    match f {
        Filled::Blank => "kl-trong",
        Filled::Part => "kl-mot",
        Filled::Whole => "kl-du",
    }
}

/// The place of the order of an error; `None` when the store does not have it.
fn order_of(f: &Fault) -> Option<Go> {
    let id = Some(text(&f.id_don)).filter(|s| !s.is_empty())?;
    Some((Place::new(Sec::Orders, Spot::Main), Some(id)))
}

#[component]
fn FaultTable(
    list: Vec<Fault>,
    /// The store has no error at all.
    empty: bool,
    now: Option<String>,
    shown: Signal<usize>,
    on_pick: Callback<String>,
    on_go: Callback<Go>,
) -> Element {
    let mut shown = shown;
    let more = list.len().saturating_sub(shown());
    if list.is_empty() {
        return rsx! {
            p { class: "kd-trong", "data-role": "kho-trong", {t(if empty { "kho.f_empty" } else { "kho.f_none" })} }
        };
    }
    rsx! {
        table { class: "w-full border-collapse", "data-role": "kho-bang",
            thead {
                tr {
                    th { class: MINOR, scope: "col", {t("kho.f_day")} }
                    th { scope: "col", {t("kho.c_order")} }
                    th { scope: "col", {t("kho.f_fault")} }
                    th { class: MINOR, scope: "col", "8D" }
                }
            }
            tbody {
                for f in list.into_iter().take(shown()) {
                    tr {
                        key: "{f.ma_id}",
                        class: "cursor-pointer hover:bg-[var(--hover-bg)]",
                        "data-k": f.ma_id.clone(),
                        "data-role": "kho-chon-{f.ma_id}",
                        "aria-current": (now.as_ref() == Some(&f.ma_id)).then_some("true"),
                        onclick: {
                            let id = f.ma_id.clone();
                            move |_| on_pick.call(id.clone())
                        },
                        td { class: format!("{MINOR} whitespace-nowrap tabular-nums"), {day(&f.ngay)} }
                        td { class: "whitespace-nowrap tabular-nums",
                            {order_code(&f, on_go)}
                            p { class: format!("{NOTE} [@container(min-width:860px)]:hidden"), {day(&f.ngay)} }
                        }
                        td { class: "min-w-0",
                            button { class: "break-words text-left hover:underline", r#type: "button", {what(&f)} }
                            p { class: NOTE,
                                {f.nhom.clone().unwrap_or_else(|| t("kho.f_no_group").to_owned())}
                                if !f.bao.is_empty() {
                                    " · {f.bao}"
                                }
                                if f.cho_nhan {
                                    " "
                                    span { class: WARN_TAG, {t("kho.f_to_take")} }
                                }
                            }
                            // A phone has no room for a column of them.
                            div { class: "mt-1 [@container(min-width:860px)]:hidden", {eight(f.steps())} }
                        }
                        td { class: MINOR, {eight(f.steps())} }
                    }
                }
            }
        }
        if more > 0 {
            button { class: format!("{BTN} m-2"), r#type: "button", "data-role": "kho-loi-them", onclick: move |_| shown += SHOWN,
                {t("dl.more")} " {more.min(SHOWN)} " {t("kho.f_unit")}
            }
        }
    }
}

fn day(s: &str) -> String {
    match when_day(s) {
        d if d.is_empty() => t("dl.unwritten").to_owned(),
        d => d,
    }
}

/// The words of an error, or its kind when nobody wrote any.
fn what(f: &Fault) -> String {
    let all = [&f.noi_dung, &f.loai];
    let words = all.into_iter().find(|s| !s.is_empty());
    words.cloned().unwrap_or_else(|| t("kho.blank").to_owned())
}

/// The code of the order; it opens the order when the store has it.
fn order_code(f: &Fault, on_go: Callback<Go>) -> Element {
    let code = f.don.clone();
    match order_of(f) {
        Some(to) => rsx! {
            button { class: "kt-lien", r#type: "button", "data-role": "kho-mo-don-{f.ma_id}", title: t("dl.open_order"), onclick: move |e| {
                e.stop_propagation();
                on_go.call(to.clone());
            }, {code} }
        },
        None => rsx! { span { class: "font-semibold", {code} } },
    }
}

/// The top of the sheet of one error: whose it is, its group, whether it is corrected.
#[component]
fn FaultHead(
    fault: Fault,
    groups: Vec<String>,
    disabled: bool,
    act: Callback<Value>,
    ask: Ask,
    on_go: Callback<Go>,
) -> Element {
    let f = fault;
    let id = f.id.clone();
    let group = f.nhom.clone().unwrap_or_default();
    let mut options = pairs(&[("", "kho.f_no_group")]);
    options.retain(|_| group.is_empty());
    options.extend(groups.into_iter().map(|g| (g.clone(), g)));
    let to_group = {
        let id = id.clone();
        Callback::new(move |v: String| {
            if !v.is_empty() {
                act.call(move_fault(&id, &v));
            }
        })
    };
    rsx! {
        header {
            h2 { id: "kho-ho-so-ten", tabindex: "-1", {t("kho.f_sheet_of")} " {f.don}" }
            span { class: if f.ro_ban_sua { OK_TAG } else { WARN_TAG }, {t(if f.ro_ban_sua { "kho.f_fix_known" } else { "kho.f_lack_fix" })} }
            IdButton { ma: f.ma_id.clone() }
            if let Some(to) = order_of(&f) {
                button { class: BTN, r#type: "button", "data-role": "kho-mo-don", onclick: move |_| on_go.call(to.clone()), {t("dl.open_order")} }
            }
        }
        if f.cho_nhan {
            div { class: "flex flex-wrap items-center gap-2 rounded-lg border border-[var(--warn)] px-3 py-2", "data-role": "kho-loi-cho",
                p { class: "min-w-0 flex-1", {t("kho.f_wait_why")} }
                button { class: BTN, r#type: "button", disabled, onclick: {
                    let id = id.clone();
                    move |_| {
                        let v = serde_json::json!({ "hanh_dong": "bo", "bang": FAULTS, "id": id });
                        ask.first(t("kho.f_drop_sure"), vec![], (DATA, v, None));
                    }
                }, {t("kho.f_drop")} }
                button { class: MAIN, r#type: "button", "data-role": "kho-nhan-loi", disabled, onclick: {
                    let id = id.clone();
                    move |_| act.call(take_fault(&id))
                }, {t("kho.f_take_fault")} }
            }
        }
        div { class: "flex flex-wrap items-center gap-2",
            label { class: LABEL, r#for: "kho-f-doi-nhom", {t("kho.f_group")} }
            select {
                id: "kho-f-doi-nhom",
                class: format!("{BOX} max-w-[260px]"),
                disabled,
                onchange: move |e| to_group.call(e.value()),
                for (v, words) in options {
                    option { key: "{v}", value: v.clone(), selected: v == group, {words} }
                }
            }
            if order_of(&f).is_none() {
                span { class: NOTE, {t("kho.f_order_gone")} }
            }
        }
    }
}

/// The top of the sheet of a group: how many, who reported them, how many lately.
fn group_head(
    g: &FaultGroup,
    all: &Faults,
    sheet: Option<&FaultSheet>,
    on_go: Callback<Go>,
) -> Element {
    let offered =
        sheet.is_some_and(|s| (s.buoc.iter().flat_map(|b| &b.dong)).any(SheetLine::is_offered));
    let share = (g.so * 100 + all.tong / 2)
        .checked_div(all.tong)
        .unwrap_or(0);
    let to = match g.ma_id {
        Some(_) => g.ten.clone(),
        None => String::new(),
    };
    rsx! {
        header {
            h2 { id: "kho-ho-so-ten", tabindex: "-1", {g.ten.clone()} }
            if g.ma_id.is_some() {
                if !g.co_phieu {
                    span { class: PLAIN_TAG, {t("kho.f_not_open")} }
                } else if offered {
                    span { class: WARN_TAG, {t("kho.f_draft")} }
                }
            }
            IdButton { ma: g.ma_id.clone().unwrap_or_default() }
            button { class: BTN, r#type: "button", "data-role": "kho-xem-loi-nhom", onclick: move |_| on_go.call((Place::new(Sec::Faults, Spot::Branch(to.clone())), None)), {t("kho.f_see_faults")} }
        }
        div { class: "flex flex-col gap-1",
            p { class: "tabular-nums", "data-role": "kho-so-nhom",
                "{thousands(g.so)} " {t("kho.f_unit")} ", {share}% " {t("kho.f_of_all")} ". " {t("kho.f_customers")} " {thousands(g.khach)}. "
                {late_words(g, &all.gan_day_tu)}
            }
            p { class: NOTE, {t("kho.f_no_rate")} }
        }
    }
}

/// `Từ 01/07/2026: 3 (số nhỏ).`
fn late_words(g: &FaultGroup, since: &str) -> String {
    let small = if g.gan_day < FEW {
        format!(" ({})", t("kho.f_few"))
    } else {
        String::new()
    };
    format!(
        "{} {}: {}{small}.",
        t("kho.f_since"),
        day(since),
        thousands(g.gan_day)
    )
}

fn group_list(all: &Faults, now: Option<&FaultGroup>, pick: Callback<String>) -> Element {
    let most = all.nhom.iter().map(|g| g.so).max().unwrap_or(0).max(1);
    rsx! {
        for g in all.nhom.iter() {
            button {
                key: "{g.ten}",
                class: "kt-dong",
                r#type: "button",
                "data-role": "kho-nhom-{g.ten}",
                "aria-current": (now == Some(g)).to_string(),
                onclick: {
                    let id = g.ma_id.clone().unwrap_or_else(|| g.ten.clone());
                    move |_| pick.call(id.clone())
                },
                span { b { {g.ten.clone()} }
                    small { {t("kho.f_customers")} " {g.khach} · " {late_words(g, &all.gan_day_tu)} }
                }
                span { class: "kt-so", {thousands(g.so)} }
                span { class: "kl-thanh", "aria-hidden": "true", i { style: "width: {g.so * 100 / most}%" } }
            }
        }
    }
}

/// D1 to D8, all of them open.
#[component]
fn Sheet(
    sheet: FaultSheet,
    /// `None`: the sheet of a group.
    fault: Option<Fault>,
    edit: Signal<Option<Editing>>,
    refused: Option<String>,
    disabled: bool,
    act: Callback<Value>,
    take_all: Callback<Vec<SheetLine>>,
    ask: Ask,
    on_go: Callback<Go>,
) -> Element {
    let mut edit = edit;
    let ma = sheet.ma.clone();
    let of_group = fault.is_none();
    let group = (sheet.nhom.as_ref()).map_or_else(String::new, |g| g.ten.clone());
    let writer = Writer {
        edit,
        disabled,
        act,
        ask,
    };
    let steps = sheet.steps();
    rsx! {
        div { class: "flex flex-col gap-2.5", "data-role": "kho-8d",
            for s in steps {
                section { key: "{s.ma}", class: format!("kl-buoc {}", tone(Filled::of(&s.tinh_trang))), "data-role": "kho-buoc-{s.ma}", "aria-label": "{s.ma}. {s.ten}",
                    h3 {
                        i { {s.ma.clone()} }
                        {s.ten.clone()}
                        span { {Filled::of(&s.tinh_trang).words()} }
                    }
                    if s.offers().len() > 1 {
                        div { class: "flex flex-wrap items-center gap-2",
                            button { class: SMALL, r#type: "button", "data-role": "kho-nhan-het-{s.ma}", "aria-label": "{t(\"kho.f_take_all\")} {s.ma}", disabled, onclick: {
                                let all = s.offers();
                                move |_| take_all.call(all.clone())
                            }, {t("kho.f_take_all")} }
                            span { class: NOTE, "{s.offers().len()} " {t("kho.f_take_all_why")} }
                        }
                    }
                    if let Some(f) = fault.as_ref().filter(|_| s.ma == "D2") {
                        {told(f)}
                    }
                    if let Some(g) = sheet.nhom.as_ref().filter(|_| of_group && s.ma == "D2") {
                        if !g.mo_ta.is_empty() {
                            p { class: "break-words", {g.mo_ta.clone()} }
                        }
                        p { class: NOTE, "{thousands(g.so)} " {t("kho.f_unit")} ". " {t("kho.f_customers")} " {thousands(g.khach)}." }
                    }
                    if of_group && s.ma == "D4" {
                        {causes(&s, writer)}
                    } else {
                        for l in s.dong.iter() {
                            {line_view(&s.ma, l, writer)}
                        }
                    }
                    // The counts of a group and the checklist are words of these two steps too.
                    if let Some(words) = s.reminder(of_group).filter(|_| !(of_group && s.ma == "D2" || s.ma == "D7" && !sheet.checklist.is_empty())) {
                        p { class: WARN, {words} }
                    }
                    if s.ma == "D7" {
                        for c in sheet.checklist.iter() {
                            div { key: "{c.ma_id}", class: "kl-muc",
                                p { {how_tag(&c.cach)} " " {c.noi_dung.clone()} }
                                {who_checks(c, "")}
                            }
                        }
                    }
                    if !s.goi_y.is_empty() {
                        {hints(&s, &group, &ma, writer)}
                    }
                    if let Some(e) = edit().filter(|e| e.step == s.ma) {
                        LineForm {
                            key: "{e:?}",
                            ma: ma.clone(),
                            of_group,
                            step: s.ma.clone(),
                            line: e.line,
                            refused: refused.clone(),
                            disabled,
                            act,
                            close: move |()| edit.set(None),
                        }
                    } else {
                        div { class: "flex flex-wrap items-center gap-2",
                            button { class: SMALL, r#type: "button", "data-role": "kho-them-{s.ma}", "aria-label": "{t(\"kho.f_add\")} {s.ma}", disabled, onclick: {
                                let step = s.ma.clone();
                                move |_| {
                                    edit.set(Some(Editing { step: step.clone(), line: None }));
                                    focus("#kho-y-loai");
                                }
                            }, {t("kho.f_add")} }
                            if s.chi_nguoi {
                                span { class: NOTE, {t("kho.f_person_only")} }
                            }
                        }
                    }
                }
            }
            if !sheet.giong.is_empty() {
                section { class: "kl-buoc", "data-role": "kho-giong",
                    h3 { {t("kho.f_alike")} }
                    ul { class: "flex flex-col gap-1",
                        for f in sheet.giong.iter() {
                            li { key: "{f.ma_id}",
                                button { class: "kt-lien break-words", r#type: "button", onclick: {
                                    let to = (Place::new(Sec::Faults, Spot::Main), Some(f.ma_id.clone()));
                                    move |_| on_go.call(to.clone())
                                }, "{day(&f.ngay)}, {f.don}" }
                                " {what(f)}"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// What the lines of a sheet need to change themselves.
#[derive(Clone, Copy, PartialEq)]
struct Writer {
    edit: Signal<Option<Editing>>,
    disabled: bool,
    act: Callback<Value>,
    ask: Ask,
}

/// What the list itself says about the error.
fn told(f: &Fault) -> Element {
    let known = [
        ("kho.c_order", f.don.clone()),
        ("kho.f_store_order", f.don_kho.clone()),
        ("kho.f_day", day(&f.ngay)),
        ("kho.f_from", f.bao.clone()),
        ("kho.f_fault", what(f)),
        ("kho.f_old_kind", f.loai.clone()),
        ("kho.c_plate", text(&f.tam)),
        ("kho.f_source", f.nguon.clone()),
    ];
    rsx! {
        dl { class: "kt-dl",
            for (name, words) in known.into_iter().filter(|k| !k.1.is_empty()) {
                dt { {t(name)} }
                dd { {words} }
            }
        }
    }
}

/// One written line, with what a person can do to it.
fn line_view(step: &str, l: &SheetLine, w: Writer) -> Element {
    let mut edit = w.edit;
    let link = l.loai == "Mắt xích";
    let name = match (l.loai.as_str(), l.vi_tri.as_str()) {
        ("Mắt xích" | "Ứng viên", at) if !at.is_empty() => format!("{} {at}", l.loai),
        ("Biện pháp", at) if !at.is_empty() => {
            format!("{} ({} {at})", l.loai, t("kho.f_breaks"))
        }
        ("Cải tiến", _) => format!("{} ({})", l.loai, t("kho.f_no_measure")),
        _ => l.loai.clone(),
    };
    // A link without evidence says so: it is not left out.
    let proof = |words: &str| match words {
        "" => rsx! { span { class: WARN, {t("kho.f_no_proof")} } },
        s => rsx! { {s} },
    };
    let from = [l.nguon.clone(), l.nguoi.clone(), when_day(&l.ngay)];
    let from: Vec<String> = from.into_iter().filter(|s| !s.is_empty()).collect();
    let (id, line, step) = (l.id.clone(), l.clone(), step.to_owned());
    let about = format!("{name} {}", l.noi_dung);
    rsx! {
        div { key: "{l.ma_id}", class: "kl-y",
            p { class: "break-words",
                if !name.is_empty() {
                    b { "{name}: " }
                }
                {l.noi_dung.clone()}
            }
            if link || !l.thuan.is_empty() {
                p { class: "break-words", {t("kho.f_for")} ": " {proof(&l.thuan)} }
            }
            if link || !l.chong.is_empty() {
                p { class: "break-words", {t("kho.f_against")} ": " {proof(&l.chong)} }
            }
            div { class: "flex flex-wrap items-center gap-x-3 gap-y-1",
                if l.is_offered() {
                    span { class: WARN_TAG, {t("kho.f_offered")} }
                    button { class: SMALL, r#type: "button", "data-role": "kho-nhan-{text(&l.id)}", "aria-label": "{t(\"kho.f_take\")}: {about}", disabled: w.disabled, onclick: {
                        let id = id.clone();
                        move |_| w.act.call(take_line(&id))
                    }, {t("kho.f_take")} }
                }
                if !from.is_empty() {
                    span { class: format!("{NOTE} min-w-0 break-words"), {from.join(" · ")} }
                }
                button { class: "kt-lien text-xs", r#type: "button", "data-role": "kho-sua-{text(&l.id)}", "aria-label": "{t(\"kho.f_edit\")}: {about}", disabled: w.disabled, onclick: move |_| {
                    edit.set(Some(Editing { step: step.clone(), line: Some(line.clone()) }));
                    focus("#kho-y-noi-dung");
                }, {t("kho.f_edit")} }
                button { class: "kt-lien text-xs", r#type: "button", "aria-label": "{t(\"kho.remove\")}: {about}", disabled: w.disabled, onclick: move |_| w.ask.first(t("kho.sure_remove"), vec![], (DATA, drop_line(&id), None)), {t("kho.remove")} }
            }
        }
    }
}

/// The causes of a group: each with its links under it, then what would prove it right or wrong.
fn causes(s: &SheetStep, w: Writer) -> Element {
    let (all, rest) = chains(&s.dong);
    rsx! {
        for (i, c) in all.into_iter().enumerate() {
            div { key: "{i}", class: "kl-uv", "data-role": "kho-ung-vien",
                if let Some(l) = c.cause {
                    {line_view(&s.ma, l, w)}
                }
                div { class: "kl-chuoi",
                    for l in c.links {
                        {line_view(&s.ma, l, w)}
                    }
                }
                for l in c.tests {
                    {line_view(&s.ma, l, w)}
                }
            }
        }
        for l in rest {
            {line_view(&s.ma, l, w)}
        }
    }
}

/// What the sheet of the group says. It is not known to be so for this error.
fn hints(s: &SheetStep, group: &str, ma: &str, w: Writer) -> Element {
    // A measure can be chosen as it is; a cause has to be found for each error.
    let can_choose = s.ma == "D5";
    let source = format!("{} {group}", t("kho.f_hint_source"));
    rsx! {
        div { class: "kl-goi", "data-role": "kho-goi-y",
            p { class: LABEL, {t("kho.f_hint")} " «{group}»" }
            p { class: NOTE, {t("kho.f_hint_why")} }
            ul { class: "flex flex-col gap-1",
                for l in s.hints() {
                    li { key: "{l.ma_id}", class: "break-words",
                        if !l.loai.is_empty() {
                            "{l.loai}: "
                        }
                        {l.noi_dung.clone()}
                        if can_choose {
                            " "
                            button { class: "kt-lien text-xs", r#type: "button", "data-role": "kho-chon-goi-{text(&l.id)}", "aria-label": "{t(\"kho.f_use\")}: {l.noi_dung}", disabled: w.disabled, onclick: {
                                // The number is of a chain of the group: this error has none.
                                let line = SheetLine { loai: l.loai.clone(), noi_dung: l.noi_dung.clone(), nguon: source.clone(), ..SheetLine::default() };
                                let v = add_line(ma, &s.ma, &line);
                                move |_| w.act.call(v.clone())
                            }, {t("kho.f_use")} }
                        }
                    }
                }
            }
        }
    }
}

/// The boxes of one line.
#[component]
fn LineForm(
    ma: String,
    of_group: bool,
    step: String,
    line: Option<SheetLine>,
    refused: Option<String>,
    disabled: bool,
    act: Callback<Value>,
    close: Callback<()>,
) -> Element {
    let old = line.clone().unwrap_or_default();
    let new = line.is_none();
    let mut options: Vec<String> = kinds(&step, of_group)
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    if !new && !options.contains(&old.loai) {
        options.insert(0, old.loai.clone());
    }
    let first = if new {
        options[0].clone()
    } else {
        old.loai.clone()
    };
    let loai = use_signal(|| first);
    let noi_dung = use_signal(|| old.noi_dung.clone());
    let vi_tri = use_signal(|| old.vi_tri.clone());
    let thuan = use_signal(|| old.thuan.clone());
    let chong = use_signal(|| old.chong.clone());
    let nguon = use_signal(|| old.nguon.clone());
    let wrong: Signal<Wrong> = use_signal(|| None);
    let mut same = use_signal(|| false);
    let numbered = of_group && matches!(step.as_str(), "D4" | "D5");
    let chained = of_group && step == "D4";
    let save = {
        let step = step.clone();
        use_callback(move |()| {
            if noi_dung.peek().trim().is_empty() {
                return say(wrong, "kho-y-noi-dung", t("kho.f_need_words"));
            }
            let now = SheetLine {
                loai: loai(),
                noi_dung: noi_dung(),
                vi_tri: vi_tri(),
                thuan: thuan(),
                chong: chong(),
                nguon: nguon(),
                ..old.clone()
            };
            if new {
                return act.call(add_line(&ma, &step, &now));
            }
            match change_line(&old, &now) {
                Some(v) => act.call(v),
                None => same.set(true),
            }
        })
    };
    rsx! {
        div {
            class: "flex flex-col gap-2.5 rounded-lg border border-[var(--accent-c)] p-3",
            role: "group",
            "aria-label": format!("{} {step}", t(if new { "kho.f_add" } else { "kho.f_edit" })),
            "data-role": "kho-y",
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    close.call(());
                }
            },
            Choice { id: "kho-y-loai", label: t("kho.f_kind"), value: loai, options: options.into_iter().map(|o| (o.clone(), o)).collect::<Vec<_>>() }
            Field { id: "kho-y-noi-dung", label: t("kho.c_content"), value: noi_dung, wrong, tall: true }
            if numbered {
                Field { id: "kho-y-vi-tri", label: t("kho.f_number"), value: vi_tri, wrong, hint: t("kho.f_number_hint"), on_enter: save }
            }
            if chained {
                Field { id: "kho-y-thuan", label: t("kho.f_for"), value: thuan, wrong, on_enter: save }
                Field { id: "kho-y-chong", label: t("kho.f_against"), value: chong, wrong, on_enter: save }
            }
            Field { id: "kho-y-nguon", label: t("kho.f_source"), value: nguon, wrong, hint: t("kho.f_source_hint"), on_enter: save }
            if same() {
                p { class: NOTE, role: "status", {t("kho.nothing_changed")} }
            }
            if let Some(why) = refused {
                p { class: "break-words text-[var(--err)]", role: "alert", "data-role": "kho-loi", {why} }
            }
            div { class: "flex justify-end gap-2",
                button { class: BTN, r#type: "button", onclick: move |_| close.call(()), {t("kho.cancel")} }
                button { class: MAIN, r#type: "button", "data-role": "kho-y-luu", disabled, onclick: move |_| save.call(()), {t("kho.save")} }
            }
        }
    }
}

/// How something is checked, in the colour it has everywhere.
fn how_tag(how: &str) -> Element {
    let class = match how {
        "Máy kiểm" => OK_TAG,
        "Máy + AI" => BLUE_TAG,
        "AI kiểm" => WARN_TAG,
        _ => PLAIN_TAG,
    };
    rsx! {
        if !how.is_empty() {
            span { class, {how} }
        }
    }
}

/// What the machine compares and with which script, then what the AI looks at and has to write.
fn who_checks(c: &CheckLine, missing: &str) -> Element {
    let ends = |s: &str| s.trim().trim_end_matches('.').to_owned();
    let machine = [&*c.may, &c.script, &c.can_viet, missing]
        .iter()
        .any(|s| !s.is_empty());
    rsx! {
        if machine {
            p { class: "kl-dong",
                b { {t("kho.f_machine")} ": " }
                if !c.may.is_empty() {
                    "{ends(&c.may)}. "
                }
                if !c.script.is_empty() {
                    {t("kho.f_script")} " "
                    code { {c.script.clone()} }
                    ". "
                }
                if !c.can_viet.is_empty() {
                    span { class: WARN, {t("kho.f_to_write")} ": {ends(&c.can_viet)}. " }
                }
                if !missing.is_empty() {
                    span { class: WARN, {t("kho.f_missing")} ": {ends(missing)}." }
                }
            }
        }
        if !c.ai.is_empty() {
            p { class: "kl-dong", b { {t("kho.f_ai")} ": " } {c.ai.clone()} }
        }
    }
}

/// Buttons that narrow a list, each with how many it leaves.
fn pills(
    label: &'static str,
    now: &str,
    all: Vec<(String, String, usize)>,
    on: Callback<String>,
) -> Element {
    rsx! {
        div { class: "kd-phan max-w-full shrink-0", role: "group", "aria-label": t(label),
            for (v, words, n) in all {
                button {
                    key: "{v}",
                    r#type: "button",
                    "data-role": "{label}-{v}",
                    "aria-pressed": (v == now).to_string(),
                    onclick: move |_| on.call(v.clone()),
                    {words}
                    span { class: "kt-so", " {n}" }
                }
            }
        }
    }
}

/// `2 dòng không đọc được.`: they are missing from the list below.
fn unread_rows(bad: usize) -> Element {
    rsx! {
        if bad > 0 {
            p { class: WARN, role: "alert", "data-role": "kho-dong-hong", "{bad} " {t("kho.f_unread_rows")} }
        }
    }
}

/// Puts the line a link leads to in view.
fn use_picked(pick: Option<String>) {
    use_effect(use_reactive!(|pick| {
        if pick.is_some() {
            focus("#kho-khung [aria-current=\"true\"]");
        }
    }));
}

/// The checklist, by when each line is done. The ticks are for the person who looks now.
#[component]
fn CheckView(
    /// The lines, and how many could not be read.
    read: (Vec<CheckLine>, usize),
    loading: bool,
    pick: Option<String>,
    children: Element,
) -> Element {
    let (rows, bad) = read;
    let mut how = use_signal(String::new);
    let mut ticks = use_signal(BTreeSet::<String>::new);
    use_picked(pick.clone());
    let count = |w: &str| (rows.iter().filter(|c| w.is_empty() || c.cach == w)).count();
    let mut ways = vec![(String::new(), t("kho.f_all").to_owned(), rows.len())];
    ways.extend((WAYS.iter()).map(|w| ((*w).to_owned(), (*w).to_owned(), count(w))));
    ways.retain(|w| w.0.is_empty() || w.2 > 0);
    // A time the list above lacks comes last, under its own name.
    let mut times: Vec<String> = TIMES.map(str::to_owned).into();
    for c in &rows {
        if !times.contains(&c.luc) {
            times.push(c.luc.clone());
        }
    }
    let left: Vec<&CheckLine> = (rows.iter())
        .filter(|c| how.read().is_empty() || c.cach == *how.read())
        .collect();
    rsx! {
        section { class: "kl-trang", "aria-label": t("kho.f_checklist"), "data-role": "kho-checklist",
            div { class: "flex shrink-0 flex-wrap items-center gap-2",
                {pills("kho.f_how", &how.read(), ways, Callback::new(move |v| how.set(v)))}
                {children}
            }
            p { class: NOTE, {t("kho.f_ticks")} }
            {unread_rows(bad)}
            div { id: "kho-khung", class: "kd-cuon", tabindex: "0", "aria-label": t("kho.list"),
                if rows.is_empty() {
                    Note { words: t(if loading { "plugintab.loading" } else { "kho.list_none" }), loading }
                }
                for time in times {
                    if left.iter().any(|c| c.luc == time) {
                        h3 { key: "{time}", class: "kd-h4", {if time.is_empty() { t("kho.f_no_time").to_owned() } else { time.clone() }} }
                        for c in left.iter().filter(|c| c.luc == time) {
                            div {
                                key: "{c.ma_id}",
                                class: "kl-muc",
                                tabindex: "-1",
                                "aria-current": (pick.as_ref().is_some_and(|p| is_called(&c.ma_id, p))).then_some("true"),
                                label { class: "flex items-start gap-2",
                                    input {
                                        r#type: "checkbox",
                                        class: "mt-1",
                                        checked: ticks.read().contains(&c.ma_id),
                                        onchange: {
                                            let id = c.ma_id.clone();
                                            move |e: FormEvent| {
                                                if e.checked() {
                                                    ticks.write().insert(id.clone());
                                                } else {
                                                    ticks.write().remove(&id);
                                                }
                                            }
                                        },
                                    }
                                    span { class: "min-w-0", {how_tag(&c.cach)} " " b { {c.noi_dung.clone()} } }
                                }
                                div { class: "pl-6",
                                    {who_checks(c, "")}
                                    if !c.nhom.is_empty() {
                                        p { class: NOTE, {t("kho.f_stops")} ": {c.nhom}" }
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

/// The standards, and who checks each of them.
#[component]
fn RulesView(
    /// The standards, and how many could not be read.
    read: (Vec<CheckedRule>, usize),
    loading: bool,
    pick: Option<String>,
    children: Element,
) -> Element {
    let (rows, bad) = read;
    let mut sieve = use_signal(RuleSieve::default);
    let mut shown = use_signal(|| SHOWN);
    use_picked(pick.clone());
    let mut change = move |f: &dyn Fn(&mut RuleSieve)| {
        f(&mut sieve.write());
        shown.set(SHOWN);
    };
    let now = sieve();
    // Each row of buttons counts what is left of the others' choices.
    let group = |of: fn(&CheckedRule) -> &String, open: RuleSieve, first: &'static str| {
        let left: Vec<&CheckedRule> = rows.iter().filter(|r| open.takes(r)).collect();
        let mut all = vec![(String::new(), t(first).to_owned(), left.len())];
        for r in &rows {
            let v = of(r);
            if !v.is_empty() && !all.iter().any(|a| a.0 == *v) {
                let n = left.iter().filter(|l| of(l) == v).count();
                all.push((v.clone(), v.clone(), n));
            }
        }
        all
    };
    let kinds = group(
        |r| &r.loai,
        RuleSieve {
            kind: String::new(),
            ..now.clone()
        },
        "kho.f_any_source",
    );
    let ways = group(
        |r| &r.kiem.cach,
        RuleSieve {
            how: String::new(),
            ..now.clone()
        },
        "kho.f_any_how",
    );
    let machines = group(
        |r| &r.phan_may,
        RuleSieve {
            machine: String::new(),
            ..now.clone()
        },
        "kho.f_any_machine",
    );
    let firms: BTreeSet<&String> = (rows.iter().map(|r| &r.rieng_cho))
        .filter(|f| !f.is_empty())
        .collect();
    let mut firm_options = pairs(&[("", "kho.f_any_firm")]);
    firm_options.extend(firms.into_iter().map(|f| (f.clone(), f.clone())));
    let is_picked = |r: &CheckedRule| (pick.as_ref()).is_some_and(|p| is_called(&r.kiem.ma_id, p));
    let mut left: Vec<&CheckedRule> = (rows.iter())
        .filter(|r| now.takes(r) || is_picked(r))
        .collect();
    left.sort_by_key(|r| !is_picked(r));
    let more = left.len().saturating_sub(shown());
    rsx! {
        section { class: "kl-trang", "aria-label": t("kho.f_checks"), "data-role": "kho-quy-chuan",
            {pills("kho.f_source_of", &now.kind, kinds, Callback::new(move |v: String| change(&|s| s.kind = v.clone())))}
            {pills("kho.f_how", &now.how, ways, Callback::new(move |v: String| change(&|s| s.how = v.clone())))}
            {pills("kho.f_machine_state", &now.machine, machines, Callback::new(move |v: String| change(&|s| s.machine = v.clone())))}
            div { class: "flex shrink-0 flex-wrap items-center gap-2",
                input {
                    class: format!("{BOX} [@container(min-width:860px)]:w-[240px]"),
                    r#type: "search",
                    "data-role": "kho-tim",
                    "aria-label": t("kho.f_find_rule"),
                    placeholder: t("kho.f_find_rule"),
                    value: now.find.clone(),
                    oninput: move |e| change(&|s| s.find = e.value()),
                }
                {select_box("kho-f-cong-ty", "kho.c_company", &now.firm, firm_options, Callback::new(move |v: String| change(&|s| s.firm = v.clone())))}
                span { class: NOTE, role: "status", "data-role": "kho-so-qc", "{thousands(left.len() as u64)} " {t("kho.f_rules_unit")} }
                {children}
            }
            {unread_rows(bad)}
            div { id: "kho-khung", class: "kd-cuon", tabindex: "0", "aria-label": t("kho.list"),
                if left.is_empty() {
                    Note { words: t(if loading && rows.is_empty() { "plugintab.loading" } else if rows.is_empty() { "kho.list_none" } else { "kho.f_no_rule" }), loading: loading && rows.is_empty() }
                }
                for r in left.into_iter().take(shown()) {
                    div {
                        key: "{r.kiem.ma_id}",
                        class: "kl-muc",
                        tabindex: "-1",
                        "aria-current": is_picked(r).then_some("true"),
                        p { class: "break-words",
                            {how_tag(&r.kiem.cach)}
                            " "
                            if !r.phan_may.is_empty() {
                                span { class: if r.phan_may == "Kiểm được ngay" { OK_TAG } else { WARN_TAG }, {r.phan_may.clone()} }
                                " "
                            }
                            b { {r.kiem.noi_dung.clone()} }
                        }
                        p { class: format!("{NOTE} break-words"), {[&r.ma_goc, &r.loai, &r.muc_luc, &r.rieng_cho, &r.nguon].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · ")} }
                        {who_checks(&r.kiem, &r.con_thieu)}
                    }
                }
                if more > 0 {
                    button { class: format!("{BTN} my-2"), r#type: "button", "data-role": "kho-qc-them", onclick: move |_| shown += SHOWN,
                        {t("dl.more")} " {more.min(SHOWN)} " {t("kho.f_rules_unit")}
                    }
                }
            }
        }
    }
}

/// Today at this machine, as the store writes a day.
fn today(offset_min: i32) -> String {
    let ms = crate::order_beat::now_ms() as i64 + i64::from(offset_min) * 60_000;
    chrono::DateTime::from_timestamp_millis(ms)
        .map_or_else(String::new, |d| d.date_naive().to_string())
}

/// The form of a new error. Choosing its group shows what was wrong before.
#[component]
fn ReportPanel(
    groups: Vec<String>,
    all: Vec<Fault>,
    refused: Option<String>,
    disabled: bool,
    on_save: Callback<Report>,
    close: Callback<()>,
) -> Element {
    let offset = crate::display::use_display().offset_min;
    let don = use_signal(String::new);
    let tam = use_signal(String::new);
    let ngay = use_signal(|| today(offset));
    let bao = use_signal(String::new);
    let nhom = use_signal(String::new);
    let noi_dung = use_signal(String::new);
    let nguon = use_signal(String::new);
    let yeu_cau = use_signal(String::new);
    let thuc_te = use_signal(String::new);
    let so_tam = use_signal(String::new);
    let o_dau = use_signal(String::new);
    let vi_sao = use_signal(String::new);
    let mut wrong: Signal<Wrong> = use_signal(|| None);
    let choices = |first: &'static str, all: Vec<String>| {
        let mut o = pairs(&[("", first)]);
        o.extend(all.into_iter().map(|g| (g.clone(), g)));
        o
    };
    let before = alike(&all, &nhom.read(), &don.read());
    let save = use_callback(move |()| {
        wrong.set(None);
        let r = Report {
            don: don(),
            tam: tam(),
            ngay: ngay(),
            nhom: nhom(),
            bao: bao(),
            noi_dung: noi_dung(),
            nguon: nguon(),
            y: [yeu_cau(), thuc_te(), so_tam(), o_dau(), vi_sao()],
        };
        match r.missing() {
            Some(k) => say(wrong, format!("kho-bl-{k}"), t("kho.f_need")),
            None => on_save.call(r),
        }
    });
    // The two lists have no place of their own for what is wrong with them.
    let unchosen = |id: &'static str| {
        let why = wrong
            .read()
            .as_ref()
            .filter(|w| w.0 == id)
            .map(|w| w.1.clone());
        rsx! {
            if let Some(why) = why {
                p { class: "text-xs text-[var(--err)]", role: "alert", {why} }
            }
        }
    };
    rsx! {
        Panel {
            title: t("kho.f_report"),
            wide: true,
            refused,
            close,
            foot: rsx! {
                button { class: BTN, r#type: "button", onclick: move |_| close.call(()), {t("kho.cancel")} }
                button { class: MAIN, r#type: "button", "data-role": "kho-bl-luu", disabled, onclick: move |_| save.call(()), {t("kho.f_send")} }
            },
            Field { id: "kho-bl-don", label: t("kho.c_order"), value: don, wrong, on_enter: save }
            Field { id: "kho-bl-tam", label: t("kho.f_plate"), value: tam, wrong, hint: t("kho.f_plate_hint"), on_enter: save }
            Field { id: "kho-bl-ngay", label: t("kho.f_day"), value: ngay, wrong, date: true, on_enter: save }
            Choice { id: "kho-bl-bao", label: t("kho.f_from"), value: bao, options: choices("kho.f_choose", REPORTERS.map(str::to_owned).into()) }
            {unchosen("kho-bl-bao")}
            Choice { id: "kho-bl-nhom", label: t("kho.f_group"), value: nhom, options: choices("kho.f_choose", groups) }
            {unchosen("kho-bl-nhom")}
            if !nhom.read().is_empty() {
                div { class: "kl-goi", role: "status", "data-role": "kho-bl-giong",
                    p { class: LABEL, {t("kho.f_alike")} " ({before.len()})" }
                    if before.is_empty() {
                        p { class: NOTE, {t("kho.f_alike_none")} }
                    }
                    ul { class: "flex flex-col gap-1",
                        for f in before.iter().take(ALIKE) {
                            li { key: "{f.ma_id}", class: "break-words", span { class: NOTE, "{day(&f.ngay)}, {f.don}: " } {what(f)} }
                        }
                    }
                }
            }
            Field { id: "kho-bl-noi_dung", label: t("kho.f_what"), value: noi_dung, wrong, tall: true }
            Field { id: "kho-bl-yeu-cau", label: t("kho.f_asked"), value: yeu_cau, wrong, hint: t("kho.f_asked_hint"), on_enter: save }
            Field { id: "kho-bl-thuc-te", label: t("kho.f_done"), value: thuc_te, wrong, on_enter: save }
            Field { id: "kho-bl-so-tam", label: t("kho.f_plates"), value: so_tam, wrong, decimal: true, on_enter: save }
            Field { id: "kho-bl-o-dau", label: t("kho.f_where"), value: o_dau, wrong, hint: t("kho.f_where_hint"), on_enter: save }
            Field { id: "kho-bl-vi-sao", label: t("kho.f_why"), value: vi_sao, wrong, on_enter: save }
            Field { id: "kho-bl-nguon", label: t("kho.f_source"), value: nguon, wrong, hint: t("kho.f_source_hint"), on_enter: save }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use ahw_core::plugin_kho::Done;
    use serde_json::json;

    use super::*;
    use crate::a11y::assert_controls_named;
    use crate::hands::Page;
    use crate::plugin_kho::KhoScreen;
    use crate::plugin_kho_muc::tests::data;
    use crate::plugin_tab::Target;

    thread_local! {
        static SENT: RefCell<Vec<Value>> = const { RefCell::new(vec![]) };
        static ADDED: RefCell<Vec<Value>> = const { RefCell::new(vec![]) };
        static OLD: Cell<bool> = const { Cell::new(false) };
        /// The store answers in another shape.
        static BROKEN: Cell<bool> = const { Cell::new(false) };
        static NO_ID: Cell<bool> = const { Cell::new(false) };
        /// The changes are refused from this one on.
        static REFUSED_FROM: Cell<usize> = const { Cell::new(usize::MAX) };
    }

    const DUPLICATE: &str = "Lỗi này đã có trong kho: D-LOI-0003.";

    /// Invented tables of a store with the 8D sheets.
    fn tables() -> Map<String, Value> {
        let mut all = data();
        if OLD.get() {
            return all;
        }
        let mut names = all["ds"]["bang"].as_array().unwrap().clone();
        // Some wait for another reason than an AI: they are in the list all the same.
        for b in names.iter_mut().filter(|b| b["ten"] == "loi_don") {
            b["so_can_xac_nhan"] = 4.into();
        }
        for (ten, so) in [
            ("nhom_loi", 2),
            ("phieu_8d", 4),
            ("checklist", 3),
            ("quy_chuan_kiem", 2),
        ] {
            names.push(
                json!({ "ten": ten, "nhan": ten, "muc": "tri_thuc", "so_dong": so, "cot": [] }),
            );
        }
        all.insert("ds".into(), json!({ "bang": names }));
        all.insert("rows:checklist:0".into(), json!({ "dong": [
            { "id": 1, "ma_id": "L-MCL-0001", "luc": "Trước khi nộp", "noi_dung": "Đủ tệp", "cach": "Máy kiểm", "may": "Đếm tệp trong gói", "script": "dem.py", "nhom": "Lỗ thử" },
            { "id": 2, "ma_id": "L-MCL-0002", "luc": "Vẽ", "noi_dung": "So đường kính", "cach": "Máy + AI", "may": "Đo lỗ", "script": "lo.py", "can_viet": "đọc lỗ dài", "ai": "Ghi trang và số đo" },
            { "id": 3, "ma_id": "L-MCL-0003", "luc": "Đọc đơn", "noi_dung": "Đọc chữ viết tay", "cach": "AI kiểm", "ai": "Ghi nguyên văn" },
            { "id": 4, "ma_id": "L-MCL-0004", "luc": "Vẽ", "noi_dung": 5 }] }));
        all.insert("rows:quy_chuan_kiem:0".into(), json!({ "dong": [
            { "id": 1, "ma_id": "L-QCK-0001", "ma_goc": "A-1", "loai": "Quy chuẩn chung", "noi_dung": "Khổ bàn cắt", "cach": "Máy kiểm", "may": "So X, Y", "script": "qc.py", "phan_may": "Kiểm được ngay" },
            { "id": 2, "ma_id": "L-QCK-0002", "ma_goc": "B-1", "loai": "Riêng công ty", "rieng_cho": "Khách A", "noi_dung": "Khe hở khi hàn", "cach": "Máy + AI", "may": "So khe", "con_thieu": "số khe", "ai": "Ghi khe ở bản vẽ", "phan_may": "Thiếu số liệu" }] }));
        all
    }

    fn faults() -> Value {
        let mut loi = vec![
            json!({ "id": 3, "ma_id": "D-LOI-0003", "don": "900001", "ngay": "2026-12-01", "bao": "Khách báo", "nhom": "Lỗ thử", "noi_dung": "Đường kính sai", "de_nghi": 1, "id_don": 7, "buoc": [0, 2, 1, 0, 0, 0, 1, 0], "ro_ban_sua": true }),
            json!({ "id": 2, "ma_id": "D-LOI-0002", "don": "900002", "ngay": "2026-11-01", "bao": "OHTA báo", "nhom": "Tấm thử", "noi_dung": "Thừa một tấm", "id_don": null, "buoc": [0, 1, 0, 0, 0, 0, 1, 0] }),
            json!({ "id": 1, "ma_id": "D-LOI-0001", "don": "900003", "ngay": "2026-10-01", "bao": "Khách báo", "nhom": "Lỗ thử", "noi_dung": "Thiếu lỗ", "cho_nhan": true, "id_don": null, "buoc": [0, 1, 0, 0, 0, 0, 1, 0] }),
        ];
        ADDED.with_borrow(|a| {
            for row in a.iter().filter(|v| v["bang"] == "loi_don") {
                let mut f = row["dong"].clone();
                f["id"] = 4.into();
                f["ma_id"] = "D-LOI-0004".into();
                loi.insert(0, f);
            }
        });
        json!({ "tong": loi.len() - 1, "cho_nhan": 1, "gan_day_tu": "2026-07-01", "bao": { "Khách báo": 1, "OHTA báo": 1 },
            "nhom": [{ "ma_id": "T-NL-0001", "ten": "Lỗ thử", "so": 12, "khach": 9, "gan_day": 3, "co_phieu": true },
                { "ma_id": "T-NL-0002", "ten": "Tấm thử", "so": 1, "khach": 0, "gan_day": 1, "co_phieu": false }],
            "loi": loi })
    }

    fn sheet(ma: &str) -> Value {
        let step = |i: usize, state: &str, dong: Value, goi_y: Value| {
            json!({ "ma": format!("D{i}"), "ten": STEPS[i - 1], "tinh_trang": state, "chi_nguoi": matches!(i, 1 | 6 | 8),
                "goi": "Chưa ai ghi ý nào của lỗi này.", "dong": dong, "goi_y": goi_y })
        };
        let blank = |i: usize| step(i, "Còn trống", json!([]), json!([]));
        let mut all: Vec<Value> = (1..=8).map(blank).collect();
        if ma.starts_with("T-") {
            let line = |id: i64, loai: &str, at: &str, words: &str, thuan: Value| json!({ "id": id, "ma_id": format!("D-P8D-{id}"), "loai": loai, "vi_tri": at, "noi_dung": words, "thuan": thuan, "tinh_trang": "Đề nghị" });
            all[3] = step(
                4,
                "Có một phần",
                json!([
                    line(21, "Ứng viên", "1", "Không đo lại", Value::Null),
                    line(
                        22,
                        "Mắt xích",
                        "1.1",
                        "Không có bước đo",
                        "Biên bản thử".into()
                    ),
                    line(23, "Đúng khi", "1", "Đo lại thì hết", Value::Null)
                ]),
                json!([]),
            );
            return json!({ "ma": ma, "kieu": "nhom", "nhom": { "ma_id": ma, "ten": "Lỗ thử" }, "buoc": all });
        }
        if ma == "D-LOI-0003" {
            all[2] = step(
                3,
                "Có một phần",
                json!([{ "id": 9, "ma_id": "D-P8D-0009", "loai": "Bản sửa", "noi_dung": "Gửi lại tệp", "nguon": "chat thử", "tinh_trang": "Đề nghị" }]),
                json!([]),
            );
            all[4] = step(
                5,
                "Còn trống",
                json!([]),
                json!([{ "id": 30, "ma_id": "D-P8D-0030", "vi_tri": "1.1", "loai": "Biện pháp", "noi_dung": "Đo lại từng lỗ" }]),
            );
        }
        json!({ "ma": ma, "kieu": "loi", "loi": {}, "nhom": { "ma_id": "T-NL-0001", "ten": "Lỗ thử" }, "buoc": all,
            "checklist": [{ "id": 2, "ma_id": "L-MCL-0002", "noi_dung": "So đường kính", "cach": "Máy + AI", "may": "Đo lỗ", "script": "lo.py", "ai": "Ghi trang và số đo" }],
            "giong": [{ "ma_id": "D-LOI-0001", "don": "900003", "ngay": "2026-10-01", "noi_dung": "Thiếu lỗ" }] })
    }

    /// The knowledge store in front of a plugin that answers at once.
    #[component]
    fn Shown() -> Element {
        let mut kho = use_signal(Kho::default);
        let mut rev = use_signal(|| 0u32);
        let run = move |r: Run| {
            let Target::Query(stdin) = r.target else {
                return;
            };
            let mut k = Kho::default();
            let change = &stdin["lenh"]["args"];
            if change.is_object() {
                let n = SENT.with_borrow(|s| s.iter().filter(|v| v["lenh"].is_object()).count());
                if n >= REFUSED_FROM.get() {
                    k.loi = Some(DUPLICATE.into());
                } else {
                    if change["hanh_dong"] == "them" {
                        ADDED.with_borrow_mut(|a| a.push(change.clone()));
                    }
                    k.xong = Some(Done {
                        ban: 0,
                        viec: "ghi thử".into(),
                        su: 5,
                        ma_id: match NO_ID.get() {
                            false if change["hanh_dong"] == "them" => "D-LOI-0004".into(),
                            _ => String::new(),
                        },
                    });
                }
            }
            let known = tables();
            let said = (stdin["hoi"].as_array().unwrap().iter()).map(|q| {
                let (name, a) = (q["khoa"].as_str().unwrap(), &q["args"]);
                let v = match a["hanh_dong"].as_str().unwrap_or_default() {
                    "loi" | "phieu-loi" if BROKEN.get() => json!({ "tong": "nhiều", "buoc": 8 }),
                    "loi" => faults(),
                    "phieu-loi" => sheet(a["ma"].as_str().unwrap()),
                    _ => known.get(name).cloned().unwrap_or(Value::Null),
                };
                (name.to_owned(), v)
            });
            k.hoi = Some(said.collect());
            SENT.with_borrow_mut(|all| all.push(stdin));
            kho.set(k);
            rev += 1;
        };
        rsx! { KhoScreen { title: "Kho", kho: kho(), lost: None, run, on_retry: |()| {}, disabled: false, rev: rev(), first: 2 } }
    }

    fn page(old: bool) -> Page {
        OLD.set(old);
        REFUSED_FROM.set(usize::MAX);
        NO_ID.set(false);
        BROKEN.set(false);
        SENT.with_borrow_mut(Vec::clear);
        ADDED.with_borrow_mut(Vec::clear);
        Page::new(|| rsx! { Shown {} })
    }

    /// The changes sent so far, without who sent them.
    fn changes() -> Vec<Value> {
        SENT.with_borrow(|all| {
            (all.iter().filter(|s| s["lenh"].is_object()))
                .map(|s| {
                    let mut a = s["lenh"]["args"].clone();
                    a.as_object_mut().unwrap().remove("dau_vet");
                    a
                })
                .collect()
        })
    }

    fn asked(action: &str) -> bool {
        SENT.with_borrow(|all| {
            (all.iter().filter_map(|s| s["hoi"].as_array()).flatten())
                .any(|q| q["args"]["hanh_dong"] == action)
        })
    }

    /// The first change asks who is there.
    fn say_name(p: &mut Page) {
        crate::company::SIGNED_IN.set("An".to_owned());
        p.press("kho-ai-doc");
    }

    fn holds(h: &str, all: &[&str]) {
        for words in all {
            assert!(h.contains(words), "{words}: {h}");
        }
    }

    #[test]
    fn the_tab_stands_after_the_orders_and_opens_with_the_list() {
        let h = page(false).html();
        assert_controls_named(&h);
        let at = |s: &str| h.find(s).unwrap_or_else(|| panic!("{s}: {h}"));
        assert!(at("kho-tab-kh") < at("kho-tab-loi") && at("kho-tab-loi") < at("kho-tab-gia"));
        assert!(at("kho-muc-Faults") < at("kho-muc-Common"));
        assert!(at("kho-muc-Checklist") < at("kho-muc-Checks"));
        assert!(
            h.contains("Danh sách<span class=\"kt-so\"> 7</span>"),
            "{h}"
        );
        holds(
            &h,
            &[
                "Đường kính sai",
                "01/12/2026",
                "Lỗ thử · Khách báo",
                "2 lỗi. Khách báo 1, OHTA báo 1. 1 lỗi chờ nhận.",
                "Đã ghi: D2. Có một phần: D3, D7. Còn trống: D1, D4, D5, D6, D8",
            ],
        );
    }

    #[test]
    fn a_fault_shows_all_eight_steps_and_says_which_are_empty() {
        let mut p = page(false);
        let h = p.html();
        assert_eq!(h.matches("data-role=\"kho-buoc-D").count(), 8, "{h}");
        assert_eq!(h.matches("<span>Còn trống</span>").count(), 7, "{h}");
        holds(
            &h,
            &[
                "8D của lỗi ở đơn 900001",
                "Đã rõ bản sửa",
                "Gửi lại tệp",
                "Gợi ý của nhóm «Lỗ thử»",
                "chưa phải kết luận cho lỗi này",
                "Đo lại từng lỗ",
                "Ghi trang và số đo",
                "Lỗi giống trước đây",
            ],
        );
        p.press("kho-chon-D-LOI-0002");
        let h = p.html();
        assert_controls_named(&h);
        holds(&h, &["8D của lỗi ở đơn 900002", "Chưa rõ bản sửa"]);
        assert_eq!(h.matches("data-role=\"kho-buoc-D").count(), 8, "{h}");
        assert!(!h.contains("Gửi lại tệp") && h.contains("Đơn này chưa có trong kho"));
    }

    #[test]
    fn the_list_is_found_by_words_and_an_order_opens_from_its_code() {
        let mut p = page(false);
        p.write("kho-tim", "900002");
        let h = p.html();
        assert!(!h.contains("kho-chon-D-LOI-0003"), "{h}");
        holds(&h, &["kho-chon-D-LOI-0002", "8D của lỗi ở đơn 900002"]);
        p.write("kho-tim", "không có chữ này");
        holds(&p.html(), &["Không có lỗi nào khớp"]);
        p.write("kho-tim", "");
        p.press("kho-mo-don-D-LOI-0003");
        let sent = SENT.with_borrow(|all| all.last().unwrap().to_string());
        holds(&sent, &["kho-don", "\"id\":7"]);
        assert!(!p.html().contains("kho-chon-D-LOI-0003"));
    }

    #[test]
    fn a_line_is_taken_changed_and_chosen_on_the_sheet() {
        let mut p = page(false);
        p.press("kho-nhan-9");
        say_name(&mut p);
        p.press("kho-sua-9");
        p.write("kho-y-noi-dung", "Gửi lại hai tệp");
        assert_controls_named(&p.html());
        p.press("kho-y-luu");
        assert!(!p.html().contains("data-role=\"kho-y\""));
        p.press("kho-chon-goi-30");
        p.choose("kho-f-doi-nhom", "Tấm thử");
        p.press("kho-them-D6");
        p.write("kho-y-noi-dung", "2026-12-30");
        p.press("kho-y-luu");
        assert_eq!(
            changes(),
            [
                json!({ "hanh_dong": "sua", "bang": "phieu_8d", "id": 9, "dong": { "tinh_trang": "Đã nhận" } }),
                json!({ "hanh_dong": "sua", "bang": "phieu_8d", "id": 9, "dong": { "noi_dung": "Gửi lại hai tệp" } }),
                json!({ "hanh_dong": "them", "bang": "phieu_8d", "dong": { "cua": "D-LOI-0003", "buoc": "D5", "loai": "Biện pháp",
                    "noi_dung": "Đo lại từng lỗ", "nguon": "Gợi ý của nhóm Lỗ thử", "tinh_trang": "Đã nhận" } }),
                json!({ "hanh_dong": "sua", "bang": "loi_don", "id": 3, "dong": { "nhom": "Tấm thử" } }),
                json!({ "hanh_dong": "them", "bang": "phieu_8d", "dong": { "cua": "D-LOI-0003", "buoc": "D6", "loai": "Ngày áp dụng",
                    "noi_dung": "2026-12-30", "tinh_trang": "Đã nhận" } }),
            ]
        );
    }

    #[test]
    fn a_fault_an_ai_reported_is_taken_by_a_person() {
        let mut p = page(false);
        p.press("kho-chon-D-LOI-0001");
        holds(&p.html(), &["Lỗi này do AI báo"]);
        p.press("kho-nhan-loi");
        say_name(&mut p);
        assert_eq!(
            changes(),
            [json!({ "hanh_dong": "xac-nhan", "bang": "loi_don", "id": 1 })]
        );
    }

    /// Fills the form as far as the group, which only a list can choose.
    fn typed(p: &mut Page) {
        p.press("kho-bao-loi");
        assert_controls_named(&p.html());
        p.write("kho-bl-don", "900009");
        p.write("kho-bl-noi_dung", "Lỗ lệch");
        p.write("kho-bl-yeu-cau", "Ø10, trang 1");
        p.write("kho-bl-vi-sao", "Đọc nhầm số");
        p.choose("kho-bl-bao", "Nội bộ");
        p.press("kho-bl-luu");
        holds(&p.html(), &["Chưa điền ô này."]);
        assert!(changes().is_empty());
        p.choose("kho-bl-nhom", "Lỗ thử");
        holds(
            &p.html(),
            &["Lỗi giống trước đây (2)", "01/12/2026, 900001: "],
        );
    }

    #[test]
    fn a_report_adds_the_error_then_each_line_of_its_sheet() {
        let mut p = page(false);
        typed(&mut p);
        p.press("kho-bl-luu");
        say_name(&mut p);
        let all = changes();
        assert_eq!(all.len(), 3, "{all:?}");
        assert_eq!(all[0]["bang"], "loi_don");
        assert_eq!(all[0]["dong"]["nhom"], "Lỗ thử");
        let lines: Vec<_> = all[1..]
            .iter()
            .map(|c| (text(&c["dong"]["cua"]), text(&c["dong"]["loai"])))
            .collect();
        let id = || "D-LOI-0004".to_owned();
        assert_eq!(
            lines,
            [
                (id(), "Khách yêu cầu".to_owned()),
                (id(), "Vì sao làm sai".to_owned())
            ]
        );
        let h = p.html();
        holds(&h, &["8D của lỗi ở đơn 900009"]);
        assert!(
            !h.contains("kho-bl-luu") && !h.contains("kho-chua-ghi"),
            "{h}"
        );
    }

    #[test]
    fn a_refused_report_keeps_what_was_typed_and_says_why() {
        let mut p = page(false);
        typed(&mut p);
        REFUSED_FROM.set(0);
        p.press("kho-bl-luu");
        say_name(&mut p);
        let h = p.html();
        holds(&h, &[DUPLICATE, "kho-bl-luu", "Ø10, trang 1"]);
        assert_eq!(changes().len(), 1);
    }

    #[test]
    fn a_line_the_store_refused_is_shown_with_its_words() {
        let mut p = page(false);
        typed(&mut p);
        REFUSED_FROM.set(1);
        p.press("kho-bl-luu");
        say_name(&mut p);
        let h = p.html();
        holds(
            &h,
            &[
                "8D của lỗi ở đơn 900009",
                "Đã ghi lỗi, nhưng các ý sau chưa ghi được",
                DUPLICATE,
                "Khách yêu cầu: Ø10, trang 1",
                "Vì sao làm sai: Đọc nhầm số",
            ],
        );
        assert_eq!(changes().len(), 2);
    }

    #[test]
    fn a_group_shows_its_counts_its_chain_and_the_way_to_its_faults() {
        let mut p = page(false);
        p.press("kho-muc-Common");
        let h = p.html();
        assert_controls_named(&h);
        holds(
            &h,
            &[
                "Khách báo 9. Từ 01/07/2026: 3 (số nhỏ).",
                "Bản nháp, chờ duyệt",
                "Ứng viên 1: ",
                "Mắt xích 1.1: ",
                "Thuận: Biên bản thử",
                "Chưa có bằng chứng",
                "Đúng khi: ",
                "Chưa ai ghi ý nào của nhóm này.",
            ],
        );
        // Six steps are blank; the second has the counts, the fourth its lines.
        assert_eq!(h.matches("Chưa ai ghi ý nào").count(), 6, "{h}");
        assert_eq!(h.matches("data-role=\"kho-buoc-D").count(), 8, "{h}");
        p.press("kho-nhom-Tấm thử");
        holds(&p.html(), &["Chưa mở 8D"]);
        p.press("kho-xem-loi-nhom");
        let h = p.html();
        holds(&h, &["kho-chon-D-LOI-0002"]);
        assert!(!h.contains("kho-chon-D-LOI-0003"), "{h}");
    }

    #[test]
    fn the_checklist_says_what_the_machine_and_the_ai_do() {
        let mut p = page(false);
        p.press("kho-muc-Checklist");
        let h = p.html();
        assert_controls_named(&h);
        let at = |s: &str| h.find(s).unwrap_or_else(|| panic!("{s}: {h}"));
        assert!(at("Đọc chữ viết tay") < at("So đường kính") && at("So đường kính") < at("Đủ tệp"));
        holds(
            &h,
            &[
                "không được lưu",
                "lo.py",
                "Phải viết thêm: đọc lỗ dài",
                "Ghi trang và số đo",
            ],
        );
        p.press("kho.f_how-AI kiểm");
        let h = p.html();
        assert!(
            h.contains("Đọc chữ viết tay") && !h.contains("Đủ tệp"),
            "{h}"
        );
    }

    #[test]
    fn the_standards_are_narrowed_and_say_what_is_missing() {
        let mut p = page(false);
        p.press("kho-muc-Checks");
        let h = p.html();
        assert_controls_named(&h);
        holds(&h, &["Khổ bàn cắt", "Còn thiếu: số khe", "2 quy chuẩn"]);
        p.press("kho.f_machine_state-Thiếu số liệu");
        let h = p.html();
        assert!(
            h.contains("Khe hở khi hàn") && !h.contains("Khổ bàn cắt"),
            "{h}"
        );
        p.choose("kho-f-cong-ty", "Khách A");
        holds(&p.html(), &["Khe hở khi hàn", "1 quy chuẩn"]);
    }

    /// The list does not say which sheets wait for a person: the lines are asked for.
    #[test]
    fn the_faults_with_an_offer_are_known_from_the_list() {
        let mut p = page(false);
        p.choose("kho-f-thieu", "nhan");
        let h = p.html();
        holds(&h, &["kho-chon-D-LOI-0003", "kho-chon-D-LOI-0001"]);
        assert!(!h.contains("kho-chon-D-LOI-0002"), "{h}");
    }

    #[test]
    fn a_whole_step_is_taken_line_by_line_and_a_refusal_names_what_is_left() {
        let mut p = page(false);
        // One offer has its own button only.
        assert!(!p.html().contains("kho-nhan-het-D3"));
        p.press("kho-muc-Common");
        let h = p.html();
        assert_controls_named(&h);
        holds(&h, &["Nhận cả bước", "3 đề nghị chờ nhận", "kho-nhan-21"]);
        p.press("kho-nhan-het-D4");
        say_name(&mut p);
        let take = |id: i64| json!({ "hanh_dong": "sua", "bang": "phieu_8d", "id": id, "dong": { "tinh_trang": "Đã nhận" } });
        assert_eq!(changes(), [take(21), take(22), take(23)]);
        assert!(!p.html().contains("kho-chua-ghi"));
        REFUSED_FROM.set(4);
        p.press("kho-nhan-het-D4");
        assert_eq!(changes().len(), 5);
        let h = p.html();
        let said = &h[h.find("kho-chua-ghi").unwrap()..];
        let said = &said[..said.find("</p>").unwrap()];
        holds(
            said,
            &[
                DUPLICATE,
                "Chưa nhận hết",
                "Mắt xích: Không có bước đo",
                "Đúng khi: Đo lại thì hết",
            ],
        );
        assert!(!said.contains("Không đo lại"), "{said}");
    }

    #[test]
    fn a_store_that_gives_no_id_still_keeps_the_report() {
        let mut p = page(false);
        NO_ID.set(true);
        typed(&mut p);
        p.press("kho-bl-luu");
        say_name(&mut p);
        assert_eq!(changes().len(), 1);
        let h = p.html();
        holds(&h, &["kho không trả mã", "Khách yêu cầu: Ø10, trang 1"]);
        assert!(!h.contains("kho-bl-luu"), "{h}");
    }

    #[test]
    fn an_answer_nobody_can_read_is_said_and_can_be_asked_again() {
        let mut p = page(false);
        assert!(!p.html().contains("Không đọc được"));
        BROKEN.set(true);
        p.press("kho-chon-D-LOI-0002");
        let h = p.html();
        // The list was read before; only this sheet is not.
        holds(
            &h,
            &["kho-chon-D-LOI-0003", "Không đọc được câu trả lời của kho."],
        );
        assert!(!h.contains("data-role=\"kho-buoc-D"), "{h}");
        let mut p = page(false);
        BROKEN.set(true);
        p.press("kho-nhan-9");
        say_name(&mut p);
        let h = p.html();
        holds(&h, &["Không đọc được câu trả lời của kho.", "Thử lại"]);
        assert!(!h.contains("kho-chon-") && !h.contains("Đang tải"), "{h}");
    }

    #[test]
    fn rows_nobody_can_read_are_counted() {
        let mut p = page(false);
        p.press("kho-muc-Checklist");
        holds(&p.html(), &["1 dòng không đọc được"]);
        p.press("kho-muc-Checks");
        assert!(!p.html().contains("kho-dong-hong"));
    }

    #[test]
    fn an_older_store_is_told_to_be_renewed_and_asked_nothing_new() {
        let mut p = page(true);
        for part in ["Faults", "Common", "Checklist", "Checks"] {
            p.press(&format!("kho-muc-{part}"));
            let h = p.html();
            assert_controls_named(&h);
            holds(&h, &["Kho cần bản mới", "Cập nhật kho"]);
        }
        assert!(!asked("loi") && !asked("phieu-loi"));
        // What it did have is still there to read.
        p.press("kho-bang-loi-cu");
        let h = p.html();
        assert!(!h.contains("Kho cần bản mới"), "{h}");
        holds(&h, &["Lỗi đã gặp"]);
    }
}
