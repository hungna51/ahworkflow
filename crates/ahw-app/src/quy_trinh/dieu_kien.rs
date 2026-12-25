//! When a process runs: its rules in words, and the box that changes them.

use ahw_core::quy_trinh::dieu_kien::{Book, Col, Filter, Op, Process, Rule, When};
use dioxus::prelude::*;

use super::Env;
use super::hinh::Opening;
use super::trang::Page;
use crate::strings::t;

const WHENS: [(When, &str, &str); 4] = [
    (When::NewOrder, "new_order", "qt.when_order"),
    (When::StatusChange, "status_change", "qt.when_status"),
    (When::Command, "command", "qt.when_command"),
    (When::Clock, "clock", "qt.when_clock"),
];

const DAYS: [&str; 7] = [
    "qt.day_1", "qt.day_2", "qt.day_3", "qt.day_4", "qt.day_5", "qt.day_6", "qt.day_7",
];

fn when_words(w: When) -> &'static str {
    WHENS.iter().find(|x| x.0 == w).map_or("", |x| t(x.2))
}

fn col_words(c: Col) -> &'static str {
    match c {
        Col::Level => t("qt.col_level"),
        Col::Company => t("qt.col_company"),
        Col::Deadline => t("qt.col_deadline"),
        Col::Status => t("qt.col_status"),
        Col::Plates => t("qt.col_plates"),
    }
}

fn op_words(c: Col, o: Op) -> &'static str {
    match (c, o) {
        (Col::Deadline, _) => t("qt.op_days"),
        (_, Op::Is) => t("qt.op_is"),
        (_, Op::IsNot) => t("qt.op_not"),
        (_, Op::From) => t("qt.op_from"),
        (_, Op::UpTo) => t("qt.op_up_to"),
    }
}

fn filters(r: &Rule) -> String {
    let all: Vec<String> = (r.filters.iter())
        .map(|f| format!("{} {} {}", col_words(f.col), op_words(f.col, f.op), f.value))
        .collect();
    all.join(", ")
}

fn days(r: &Rule) -> String {
    if r.days == [true; 7] {
        return t("qt.every_day").to_owned();
    }
    let on: Vec<&str> = (DAYS.iter().zip(r.days))
        .filter(|(_, on)| *on)
        .map(|(d, _)| t(d))
        .collect();
    on.join(" ")
}

/// A rule in one line.
fn rule_words(r: &Rule) -> String {
    let when = if r.when == When::Clock {
        format!("{}, {}", r.time, days(r))
    } else {
        when_words(r.when).to_owned()
    };
    match filters(r).as_str() {
        "" => when,
        f => format!("{when}. {} {f}", t("qt.only_if")),
    }
}

/// All the rules of a process, for the line over its diagram.
pub fn summary(p: &Process) -> String {
    match p.rules.as_slice() {
        [] => t("qt.by_hand").to_owned(),
        [one] => rule_words(one),
        [first, rest @ ..] => {
            let more = t("qt.more_rules").replace("{n}", &rest.len().to_string());
            format!("{} {more}", rule_words(first))
        }
    }
}

/// What the first block of the diagram says.
pub fn opening(p: &Process) -> Opening {
    let Some(r) = p.rules.first() else {
        return Opening {
            title: t("qt.no_rule").into(),
            line: t("qt.by_hand").into(),
            more: String::new(),
        };
    };
    Opening {
        title: when_words(r.when).into(),
        line: if r.when == When::Clock {
            format!("{}, {}", r.time, days(r))
        } else {
            match filters(r) {
                f if f.is_empty() => t("qt.any_order").into(),
                f => f,
            }
        },
        more: if p.rules.len() > 1 {
            t("qt.more_rules").replace("{n}", &(p.rules.len() - 1).to_string())
        } else if r.auto {
            t("qt.auto_on").into()
        } else {
            t("qt.auto_off").into()
        },
    }
}

/// What a trial says: which orders match now.
#[derive(Debug, Clone, PartialEq)]
pub struct Trial {
    pub seen: usize,
    pub codes: Vec<String>,
}

/// Looks at the orders of now with rules that may not be saved yet. Nothing is opened.
#[derive(Clone, Copy, PartialEq)]
pub struct TryRules(pub Callback<Vec<Rule>, Result<Trial, String>>);

#[component]
pub fn Rules(page: Page, skill: String) -> Element {
    let env = use_context::<Env>();
    let trial = try_use_context::<TryRules>();
    let saved = use_memo(use_reactive!(|skill| {
        (page.model.read().process(&skill)).map_or_else(Vec::new, |p| p.rules.clone())
    }));
    let mut rules = use_signal(|| saved.peek().clone());
    let mut said = use_signal(|| None::<Result<String, String>>);
    // Another process, or the rules changed elsewhere.
    use_effect(move || {
        rules.set(saved());
        said.set(None);
    });
    let edited = *rules.read() != *saved.read();
    let mut draft = page.rules_draft;
    let owner = skill.clone();
    use_effect(use_reactive!(|(edited, owner)| {
        draft.set(edited.then_some(owner));
    }));
    use_drop(move || draft.set(None));
    let problem = rules.read().iter().find_map(Rule::problem);
    let now = chrono::Local::now().naive_local();
    let mut change = move |i: usize, f: &dyn Fn(&mut Rule)| {
        if let Some(r) = rules.write().get_mut(i) {
            f(r);
        }
        said.set(None);
    };
    let save = {
        let (env, skill) = (env.clone(), skill.clone());
        move |_| {
            let mut model = page.model;
            let done = Book::load(&env.data_dir).and_then(|old| {
                let mut new = old.clone();
                let p = (new.processes.iter_mut())
                    .find(|p| p.skill == skill)
                    .ok_or_else(|| t("qt.process_gone").to_owned())?;
                p.rules = rules.peek().clone();
                new.save(&env.data_dir, &old, crate::order_beat::now_ms())
            });
            match done {
                Ok(()) => {
                    model.write().refresh(&env);
                    said.set(Some(Ok(t("qt.rules_saved").into())));
                }
                Err(e) => said.set(Some(Err(e))),
            }
        }
    };
    rsx! {
        h3 { {t("qt.when")} }
        p { class: "qt-m", {t("qt.rules_note")} }
        for (i, r) in rules.read().iter().cloned().enumerate() {
            div { key: "{r.id}", class: "qt-rule", "data-role": "qt-rule",
                div { class: "qt-row",
                    b { {t("qt.rule_n").replace("{n}", &(i + 1).to_string())} }
                    button {
                        class: "qt-small qt-end",
                        r#type: "button",
                        onclick: move |_| {
                            rules.write().remove(i);
                            said.set(None);
                        },
                        {t("qt.drop")}
                    }
                }
                select {
                    class: "qt-f",
                    "aria-label": t("qt.when"),
                    onchange: move |e| {
                        if let Some(w) = WHENS.iter().find(|w| w.1 == e.value()) {
                            change(i, &|r| {
                                r.when = w.0;
                                if w.0 == When::Clock && r.time.is_empty() {
                                    r.time = "08:00".into();
                                    r.days = [true, true, true, true, true, false, false];
                                }
                            });
                        }
                    },
                    for (when, value, words) in WHENS {
                        option { value, selected: when == r.when, {t(words)} }
                    }
                }
                if r.when == When::Clock {
                    div { class: "qt-row",
                        input {
                            class: "qt-f",
                            style: "width:120px",
                            r#type: "time",
                            value: "{r.time}",
                            "aria-label": t("qt.rule_time"),
                            onchange: move |e| change(i, &|r| r.time = e.value()),
                        }
                        div { class: "qt-days",
                            for (d, words) in DAYS.into_iter().enumerate() {
                                button {
                                    r#type: "button",
                                    "aria-pressed": if r.days[d] { "true" } else { "false" },
                                    onclick: move |_| change(i, &|r| r.days[d] = !r.days[d]),
                                    {t(words)}
                                }
                            }
                        }
                    }
                }
                for (j, f) in r.filters.iter().cloned().enumerate() {
                    FilterLine {
                        key: "{j}",
                        filter: f,
                        on_change: move |f: Option<Filter>| change(i, &|r| match f.clone() {
                            Some(f) => r.filters[j] = f,
                            None => {
                                r.filters.remove(j);
                            }
                        }),
                    }
                }
                button {
                    class: "qt-link",
                    r#type: "button",
                    onclick: move |_| change(i, &|r| r.filters.push(Filter {
                        col: Col::Level,
                        op: Op::UpTo,
                        value: "3".into(),
                    })),
                    {t("qt.filter_add")}
                }
                label { class: "qt-check",
                    input {
                        r#type: "checkbox",
                        checked: r.auto,
                        onchange: move |e| change(i, &|r| r.auto = e.checked()),
                    }
                    {t("qt.auto")}
                }
                p { class: "qt-m",
                    if !r.auto { {t("qt.auto_off_long")} " " }
                    if let Some(next) = r.next(now) {
                        {t("qt.next").replace("{at}", &next.format("%H:%M ngày %d/%m").to_string())}
                    }
                }
            }
        }
        // Above the buttons: below them it is out of sight when there are several rules.
        if let Some(p) = problem {
            p { class: "qt-w qt-gap", role: "alert", "{p}" }
        }
        match said() {
            Some(Ok(w)) => rsx! { p { class: "qt-m qt-gap", role: "status", "{w}" } },
            Some(Err(w)) => rsx! { p { class: "qt-e qt-gap", role: "alert", "{w}" } },
            None => rsx! {},
        }
        div { class: "qt-row qt-act",
            button {
                r#type: "button",
                "data-role": "qt-rule-add",
                onclick: move |_| {
                    let id = format!("r{}", crate::order_beat::now_ms());
                    rules.write().push(Rule {
                        id,
                        when: When::Clock,
                        time: "08:00".into(),
                        days: [true, true, true, true, true, false, false],
                        filters: Vec::new(),
                        auto: false,
                        since_ms: 0,
                    });
                },
                {t("qt.rule_add")}
            }
            if let Some(TryRules(look)) = trial {
                button {
                    r#type: "button",
                    "data-role": "qt-try",
                    disabled: problem.is_some() || rules.read().is_empty(),
                    onclick: move |_| said.set(Some(look.call(rules.peek().clone()).map(|t| trial_words(&t)))),
                    {t("qt.try")}
                }
            }
            button {
                class: "qt-main",
                r#type: "button",
                "data-role": "qt-rules-save",
                disabled: !edited || problem.is_some(),
                onclick: save,
                {t("qt.save")}
            }
        }
    }
}

fn trial_words(x: &Trial) -> String {
    let words = t("qt.try_said")
        .replace("{seen}", &x.seen.to_string())
        .replace("{n}", &x.codes.len().to_string());
    if x.codes.is_empty() {
        return words;
    }
    let shown = x.codes.iter().take(20).cloned().collect::<Vec<_>>();
    let more = if x.codes.len() > shown.len() {
        "…"
    } else {
        ""
    };
    format!("{words} {}{more}", shown.join(", "))
}

#[component]
fn FilterLine(filter: Filter, on_change: EventHandler<Option<Filter>>) -> Element {
    let name = |c: Col| format!("{c:?}");
    let op_name = |o: Op| format!("{o:?}");
    let bad = filter.problem().is_some();
    let of = filter.clone();
    let with = move |f: &dyn Fn(&mut Filter)| {
        let mut new = of.clone();
        f(&mut new);
        on_change.call(Some(new));
    };
    rsx! {
        div { class: "qt-filter",
            select {
                class: "qt-f",
                "aria-label": t("qt.filter_col"),
                onchange: {
                    let with = with.clone();
                    move |e: FormEvent| {
                        if let Some(c) = Col::ALL.into_iter().find(|c| name(*c) == e.value()) {
                            with(&|f| {
                                f.col = c;
                                f.op = c.ops()[0];
                                f.value = String::new();
                            });
                        }
                    }
                },
                for c in Col::ALL {
                    option { value: name(c), selected: c == filter.col, {col_words(c)} }
                }
            }
            select {
                class: "qt-f",
                "aria-label": t("qt.filter_op"),
                onchange: {
                    let (with, col) = (with.clone(), filter.col);
                    move |e: FormEvent| {
                        if let Some(o) = col.ops().iter().find(|o| op_name(**o) == e.value()) {
                            with(&|f| f.op = *o);
                        }
                    }
                },
                for o in filter.col.ops().iter().copied() {
                    option { value: op_name(o), selected: o == filter.op, {op_words(filter.col, o)} }
                }
            }
            input {
                class: "qt-f",
                value: "{filter.value}",
                "aria-label": t("qt.filter_value"),
                "aria-invalid": if bad { "true" } else { "false" },
                onchange: move |e| with(&|f| f.value = e.value()),
            }
            button {
                class: "qt-small",
                r#type: "button",
                "aria-label": t("qt.filter_drop"),
                onclick: move |_| on_change.call(None),
                {t("qt.drop")}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wf_60_rules_read_as_a_sentence() {
        let book = Book::default();
        assert_eq!(
            summary(&book.processes[0]),
            "Đơn mới giao cho AI. Chỉ khi Độ khó đến 3"
        );
        assert_eq!(summary(&book.processes[1]), "17:00, mỗi ngày");
        assert_eq!(summary(&book.processes[2]), t("qt.by_hand"));
        let mut two = book.processes[0].clone();
        let mut clock = book.processes[1].rules[0].clone();
        clock.days = [true, true, false, false, false, false, false];
        two.rules.insert(0, clock);
        assert!(summary(&two).starts_with("17:00, T2 T3 "));
        let o = opening(&two);
        assert_eq!(
            (o.title.as_str(), o.line.as_str()),
            ("Theo giờ", "17:00, T2 T3")
        );
    }

    #[test]
    fn wf_61_a_trial_says_how_many_orders_match_and_which() {
        let x = Trial {
            seen: 5,
            codes: vec!["1".into(), "2".into()],
        };
        let w = trial_words(&x);
        assert!(w.contains('5') && w.ends_with("1, 2"));
    }
}
