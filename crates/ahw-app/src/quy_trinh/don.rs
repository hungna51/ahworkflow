//! The orders that run and wait, and how far one of them is (spec 6b).

use std::collections::{BTreeMap, BTreeSet};

use ahw_core::quy_trinh::so_do::{self, Kind, Step};
use dioxus::prelude::*;
use serde_json::{Value, json};

use super::bo;
use super::chay::{At, OpenChat, Phase, RunMatch, Spot, Task, TaskNow};
use super::hinh::OPENS;
use super::mo_hinh::Model;
use super::trang::{Page, Panel};
use super::ve::Lit;
use crate::order_ai::service::OpenOrder;
use crate::strings::t;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// They wait for the user.
    Yours,
    Runs,
    /// They wait for their turn.
    Waits,
}

/// A line of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub task: Task,
    pub group: Group,
    /// The name of its process.
    pub process: String,
    /// The place of its step, from 0, when it is known.
    pub step: Option<usize>,
    pub words: String,
}

/// The place of the step a session told of.
pub fn place(at: &At, steps: &[Step]) -> Option<usize> {
    at.place(&so_do::Diagram {
        version: 0,
        skill_hash: String::new(),
        steps: steps.to_vec(),
    })
}

/// "14:31", with the day when it is not today.
fn clock(ms: u64) -> String {
    let at = (chrono::DateTime::from_timestamp_millis(ms as i64).unwrap_or_default())
        .with_timezone(&chrono::Local);
    let today = at.date_naive() == chrono::Local::now().date_naive();
    at.format(if today { "%H:%M" } else { "%H:%M %d/%m" })
        .to_string()
}

fn row(task: Task, process: String, steps: &[Step]) -> Option<Row> {
    let step = place(&task.live.at, steps);
    let at_step = |words: &str| match step {
        Some(i) => t("qt.task_step")
            .replace("{n}", &(i + 1).to_string())
            .replace("{words}", words),
        None => format!("{}, {words}", t("qt.task_unknown")),
    };
    let (group, words) = match &task.phase {
        Phase::Asks(what) => (Group::Yours, at_step(crate::strings::try_t(what)?)),
        Phase::Ended if steps.get(step?)?.kind == Kind::Wait => {
            (Group::Yours, at_step(t("qt.wait_answer")))
        }
        Phase::Ended => return None,
        Phase::Matched(None) => (Group::Yours, t("qt.task_matched").to_owned()),
        Phase::Matched(Some(time)) => (
            Group::Yours,
            t("qt.task_missed").replace("{time}", time.as_str()),
        ),
        Phase::Runs => match step {
            Some(i) => (Group::Runs, at_step(&steps[i].title)),
            None => (Group::Runs, t("qt.task_unknown").to_owned()),
        },
        Phase::Queued(n) => (
            Group::Waits,
            t("qt.task_place").replace("{n}", &n.to_string()),
        ),
        Phase::Later(at) => (
            Group::Waits,
            t("qt.task_later").replace("{time}", &clock(*at)),
        ),
    };
    Some(Row {
        task,
        group,
        process,
        step,
        words,
    })
}

/// The lines of one process, or of all; those that wait for the user first.
pub fn rows(all: &[Task], model: &Model, skill: Option<&str>) -> Vec<Row> {
    let mut out: Vec<Row> = (all.iter())
        .filter(|w| skill.is_none_or(|s| s == w.live.skill))
        .filter_map(|w| {
            let process = model.process(&w.live.skill)?.name.clone();
            row(w.clone(), process, model.told_steps(&w.live.skill))
        })
        .collect();
    out.sort_by_key(|r| r.group);
    out
}

/// The same for the assistant.
pub fn told(rows: &[Row], model: &Model) -> Value {
    let one = |r: &Row| {
        let steps = model.told_steps(&r.task.live.skill);
        let since = r.step.and_then(|i| r.task.begun.get(&(i + 1)));
        json!({
            "order": r.task.live.name,
            "process": r.process,
            "skill": r.task.live.skill,
            "group": t(title(r.group)),
            "state": r.words,
            "step": r.step.map(|i| i + 1),
            "steps": steps.len(),
            "step_title": r.step.map(|i| steps[i].title.as_str()),
            "since": since.map(|ms| clock(*ms)),
        })
    };
    rows.iter().map(one).collect()
}

fn title(group: Group) -> &'static str {
    match group {
        Group::Yours => "qt.task_yours",
        Group::Runs => "qt.task_runs",
        Group::Waits => "qt.task_waits",
    }
}

/// How a step stands for one order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// The session told of it, and went on.
    Done,
    Now,
    /// It lies before the step of now, but the session never told of it.
    Silent,
    Ahead,
}

pub fn marks(row: &Row, count: usize) -> Vec<Mark> {
    marks_at(row.step, &row.task.begun, count)
}

/// The same from the step of now and when each was called out.
pub fn marks_at(step: Option<usize>, begun: &BTreeMap<usize, u64>, count: usize) -> Vec<Mark> {
    (0..count)
        .map(|i| match step {
            Some(now) if i == now => Mark::Now,
            Some(now) if i < now => {
                if begun.contains_key(&(i + 1)) {
                    Mark::Done
                } else {
                    Mark::Silent
                }
            }
            _ => Mark::Ahead,
        })
        .collect()
}

/// Lights the way of one order; the cards and wires that stay bright (spec 24f).
pub fn follow(lit: &mut Lit, row: &Row, steps: &[Step]) -> BTreeSet<String> {
    let mut glow = BTreeSet::new();
    let Some(now) = row.step else { return glow };
    lit.done.insert(OPENS.into());
    for (s, mark) in steps.iter().zip(marks(row, steps.len())) {
        match mark {
            Mark::Done => lit.done.insert(s.id.clone()),
            Mark::Now => lit.now.insert(s.id.clone()),
            Mark::Silent | Mark::Ahead => continue,
        };
    }
    glow.extend(lit.done.iter().chain(&lit.now).cloned());
    let before = steps[..now].iter().map(|s| s.id.as_str());
    glow.extend(([OPENS].into_iter().chain(before)).map(|key| format!("{key}>")));
    glow
}

pub fn use_tasks() -> Vec<Task> {
    try_use_context::<TaskNow>().map_or_else(Vec::new, |l| (l.0)())
}

/// The button that opens the session of a line, or runs it.
#[component]
pub fn Go(row: Row, small: bool) -> Element {
    let order = try_use_context::<OpenOrder>();
    let chat = try_use_context::<OpenChat>();
    let run = try_use_context::<RunMatch>();
    let name = &row.task.live.name;
    if let Some(id) = row.task.fire().map(str::to_owned) {
        return rsx! {
            button {
                class: if small { "go run" } else { "qt-main qt-small" },
                r#type: "button",
                title: t("qt.run_title"),
                "data-role": "qt-task-run",
                "aria-label": t("qt.run_of").replace("{name}", name),
                onclick: move |_| {
                    if let Some(run) = run {
                        run.0.call(id.clone());
                    }
                },
                {t("qt.run")}
            }
        };
    }
    let spot = row.task.spot.clone();
    if spot == Spot::None {
        return rsx! {};
    }
    rsx! {
        button {
            class: if small { "go" } else { "qt-main qt-small" },
            r#type: "button",
            "data-role": "qt-task-open",
            "aria-label": t("qt.task_open_of").replace("{name}", name),
            onclick: move |_| match (&spot, order, chat) {
                (Spot::Order(key), Some(open), _) => open.0.call(key.clone()),
                (Spot::Chat(id), _, Some(open)) => open.0.call(id.clone()),
                _ => {}
            },
            if small { {t("qt.task_open")} } else { {t("qt.run_open")} }
        }
    }
}

/// The list above the details.
#[component]
pub fn Tasks(page: Page, skill: Option<String>) -> Element {
    let all = rows(&use_tasks(), &page.model.read(), skill.as_deref());
    let count = |g: Group| all.iter().filter(|r| r.group == g).count();
    let whole = skill.is_none();
    let running = count(Group::Runs);
    let counts = t("qt.task_count")
        .replace("{n}", &running.to_string())
        .replace("{m}", &(all.len() - running).to_string());
    let mut panel = page.panel;
    let mut order = page.order;
    let desk = bo::use_desk();
    let line = move |i: usize, r: Row| {
        // What it waits for comes first: a narrow line cuts the end.
        let words = if whole {
            format!("{}. {}", r.words, r.process)
        } else {
            r.words.clone()
        };
        let on = !whole && order.read().as_ref() == Some(&r.task.id);
        let (id, of) = (r.task.id.clone(), r.task.live.skill.clone());
        rsx! {
            li { key: "{i}-{r.task.id}",
                button {
                    class: "qt-task",
                    r#type: "button",
                    title: "{words}",
                    "aria-pressed": if on { "true" } else { "false" },
                    onclick: move |_| {
                        if whole {
                            page.go(Some(of.clone()), None);
                        } else {
                            page.show.stop();
                            page.choose(None);
                            panel.set(Panel::Links);
                        }
                        order.set((!on).then(|| id.clone()));
                    },
                    b { "{r.task.live.name}" }
                    span { "{words}" }
                }
                bo::Buttons { at: format!("{}-{i}", r.group as u8), row: r, desk }
            }
        }
    };
    rsx! {
        section { class: "qt-box qt-tasks", "data-role": "qt-tasks", "aria-label": t("qt.task_title"),
            header {
                b { {t("qt.task_title")} }
                if !all.is_empty() {
                    span { class: "qt-m", "{counts}" }
                }
            }
            div { class: "qt-task-list",
                if all.is_empty() {
                    p { class: "qt-m qt-gap", {t(if whole { "qt.task_none_whole" } else { "qt.task_none" })} }
                }
                for g in [Group::Yours, Group::Runs, Group::Waits] {
                    if count(g) > 0 {
                        h4 { {t(title(g))} }
                        ul {
                            for (i, r) in all.iter().filter(|r| r.group == g).cloned().enumerate() {
                                {line(i, r)}
                            }
                        }
                    }
                }
            }
            bo::Said { desk }
        }
    }
}

/// How far one order is, in the box of the details (spec 24g).
#[component]
pub fn Progress(page: Page, row: Row) -> Element {
    let steps = page.model.read().told_steps(&row.task.live.skill).to_vec();
    let marks = marks(&row, steps.len());
    let since = |i: usize| row.task.begun.get(&(i + 1)).map(|ms| clock(*ms));
    let head = match row.step {
        Some(i) => {
            let mut words = t("qt.task_at")
                .replace("{n}", &(i + 1).to_string())
                .replace("{m}", &steps.len().to_string());
            if let Some(time) = since(i) {
                words += &t("qt.task_since").replace("{time}", &time);
            }
            match &row.task.phase {
                Phase::Asks(what) => {
                    words += &format!(", {}", crate::strings::try_t(what).unwrap_or_default())
                }
                Phase::Ended => words += &format!(", {}", t("qt.wait_answer")),
                Phase::Runs => {}
                _ => words += &format!(". {}", row.words),
            }
            words + "."
        }
        None => format!("{}.", row.words),
    };
    rsx! {
        div { class: "qt-row", "data-role": "qt-progress",
            h3 { style: "margin:0 auto 0 0", "{row.task.live.name}" }
            Go { row: row.clone(), small: false }
        }
        p { class: "qt-m qt-gap", "{head}" }
        ul { class: "qt-steps",
            for (i, (s, mark)) in steps.into_iter().zip(marks).enumerate() {
                li { key: "{s.id}",
                    button {
                        class: match mark {
                            Mark::Now => "now",
                            Mark::Done => "",
                            Mark::Silent | Mark::Ahead => "qt-m",
                        },
                        r#type: "button",
                        "aria-current": (mark == Mark::Now).then_some("step"),
                        onclick: {
                            let id = s.id.clone();
                            move |_| page.choose(Some(id.clone()))
                        },
                        span { "aria-hidden": "true",
                            match mark {
                                Mark::Done => "✓",
                                Mark::Now => "●",
                                Mark::Silent => "–",
                                Mark::Ahead => "○",
                            }
                        }
                        span { "{i + 1}. {s.title}" }
                        span { class: "qt-m",
                            match mark {
                                Mark::Done => since(i).unwrap_or_default(),
                                Mark::Now if row.group == Group::Yours => t("qt.task_yours").to_owned(),
                                Mark::Now if row.group == Group::Runs => t("qt.task_now").to_owned(),
                                Mark::Now => since(i).unwrap_or_default(),
                                Mark::Silent => t("qt.task_silent").to_owned(),
                                Mark::Ahead => String::new(),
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
    use super::super::chay::Track;
    use super::*;

    fn steps() -> Vec<Step> {
        let step = |id: &str, kind| Step {
            id: id.into(),
            title: format!("Việc {id}"),
            kind,
            ..Step::default()
        };
        vec![
            step("a", Kind::Main),
            step("b", Kind::Main),
            step("c", Kind::Wait),
            step("d", Kind::Main),
        ]
    }

    fn task(phase: Phase, told: &[(usize, u64)]) -> Task {
        let track = Track {
            skill: "s".into(),
            at: At {
                step: told.last().map(|x| x.0),
                called: Vec::new(),
            },
            begun: told.iter().copied().collect(),
            ..Track::default()
        };
        Task::new("131".into(), track, Spot::Order("k".into()), phase)
    }

    fn shown(phase: Phase, told: &[(usize, u64)]) -> Option<Row> {
        row(task(phase, told), "Làm đơn".into(), &steps())
    }

    #[test]
    fn wf_106_a_line_says_what_the_order_waits_for() {
        let one = |phase, told: &[(usize, u64)]| shown(phase, told).map(|r| (r.group, r.words));
        let (group, words) = one(Phase::Runs, &[(2, 1)]).unwrap();
        assert_eq!((group, words.as_str()), (Group::Runs, "Bước 2, Việc b"));
        // A session that told nothing is not guessed about.
        let (group, words) = one(Phase::Runs, &[]).unwrap();
        assert!(group == Group::Runs && words.contains("Không rõ"));
        let (group, words) = one(Phase::Asks("qt.wait_send"), &[(1, 1)]).unwrap();
        assert!(group == Group::Yours && words.contains(t("qt.wait_send")));
        // A turn that is over waits for the user only at a step that stops there.
        assert_eq!(one(Phase::Ended, &[(3, 1)]).unwrap().0, Group::Yours);
        assert_eq!(one(Phase::Ended, &[(4, 1)]), None);
        assert_eq!(one(Phase::Ended, &[]), None);
        assert_eq!(one(Phase::Matched(None), &[]).unwrap().0, Group::Yours);
        let (group, words) = one(Phase::Queued(3), &[]).unwrap();
        assert!(group == Group::Waits && words.contains('3'));
    }

    #[test]
    fn wf_107_a_step_that_was_not_told_is_not_called_done() {
        let r = shown(Phase::Runs, &[(1, 5), (3, 9)]).unwrap();
        assert_eq!(
            marks(&r, 4),
            [Mark::Done, Mark::Silent, Mark::Now, Mark::Ahead]
        );
        let mut lit = Lit::default();
        let glow = follow(&mut lit, &r, &steps());
        assert!(lit.now.contains("c") && lit.done.contains("a") && !lit.done.contains("b"));
        assert!(glow.contains("a>") && glow.contains("b>") && !glow.contains("c>"));
        assert!(!glow.contains("b") && !glow.contains("d"));

        let queued = shown(Phase::Queued(1), &[]).unwrap();
        assert!(follow(&mut Lit::default(), &queued, &steps()).is_empty());
        assert_eq!(marks(&queued, 4), [Mark::Ahead; 4]);
    }
}
