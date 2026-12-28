//! What the Lịch tab shows: the board of people and days, the hours of meetings, a month, the
//! staff, and the two boxes at the side.

use std::collections::BTreeSet;

use ahw_core::calendar::{
    AI, AI_NAME, Alert, Calendar, Day, Meeting, Person, Plan, Status, Task, Totals, monday, short,
    week,
};
use chrono::{Datelike, Local, NaiveDate, Timelike};
use dioxus::prelude::*;

use super::{
    Book, Desk, Form, Shared, View, day_words, faded, first, hours, new_meeting, new_task, weekday,
};
use crate::strings::t;

/// Pixels of one hour in the week of meetings; `lich.css` draws its lines by it.
const HOUR: f64 = 54.0;

fn dot(status: Status) -> &'static str {
    match status {
        Status::Todo => "",
        Status::Doing => "lc-doing",
        Status::Check => "lc-check",
        Status::Done => "lc-done",
    }
}

fn percent(part: u32, of: u32) -> u32 {
    match of {
        0 if part == 0 => 0,
        0 => 100,
        _ => (u64::from(part) * 100 / u64::from(of)).min(100) as u32,
    }
}

/// How full a day is; the width moves by itself when it changes.
#[component]
fn Bar(part: u32, of: u32) -> Element {
    rsx! {
        div { class: "lc-bar", "aria-hidden": "true",
            i { class: if part > of { "lc-over-full" } else { "" }, style: "width:{percent(part, of)}%" }
        }
    }
}

/// `part`: which of its days this is, of how many, and the minutes of that day.
#[component]
fn TaskCard(task: Task, part: Option<(usize, usize, u32)>, late: bool, find: String) -> Element {
    let desk = use_context::<Desk>();
    let minutes = part.map_or(task.minutes, |p| p.2);
    let count = part
        .filter(|p| p.1 > 1)
        .map_or(String::new(), |p| format!(" ({}/{})", p.0, p.1));
    let due = task.due.map_or(String::new(), |d| {
        let word = if late { t("lc.late") } else { t("lc.due") };
        format!("{word} {}, ", short(d))
    });
    let class = format!(
        "lc-card{}{}",
        if late { " lc-late" } else { "" },
        faded(&find, &task.title)
    );
    let hint = format!("{}. {}", task.title, task.status.words());
    rsx! {
        button {
            class,
            r#type: "button",
            title: hint,
            "data-key": "v:{task.id}",
            "data-role": "lc-task",
            onclick: {
                let task = task.clone();
                move |e: MouseEvent| {
                    e.stop_propagation();
                    desk.open(Form::Task(task.clone()));
                }
            },
            b { i { class: format!("lc-dot {}", dot(task.status)), "aria-hidden": "true" } "{task.title}{count}" }
            span { "{due}{hours(minutes)} h" }
        }
    }
}

#[component]
fn MeetingCard(meeting: Meeting, #[props(default)] style: String, find: String) -> Element {
    let desk = use_context::<Desk>();
    let when = format!(
        "{}–{}",
        meeting.from.format("%H:%M"),
        meeting.to.format("%H:%M")
    );
    rsx! {
        button {
            class: format!("lc-card lc-meet{}", faded(&find, &meeting.title)),
            r#type: "button",
            style,
            title: "{meeting.title}, {when}",
            "data-key": "h:{meeting.id}",
            "data-role": "lc-meeting",
            onclick: {
                let meeting = meeting.clone();
                move |e: MouseEvent| {
                    e.stop_propagation();
                    desk.open(Form::Meeting(meeting.clone()));
                }
            },
            b { {meeting.title.as_str()} }
            span { "{when}" }
        }
    }
}

/// Who is not there as on other days.
#[component]
fn Away(c: Book, date: NaiveDate) -> Element {
    let desk = use_context::<Desk>();
    rsx! {
        for (p, day) in c.unusual(date) {
            button {
                key: "{p.id}",
                class: "lc-away",
                r#type: "button",
                "data-role": "lc-away",
                onclick: { let id = p.id.clone(); move |_| desk.open(Form::Day(id.clone(), date)) },
                "{p.name} {day_words(day)}"
            }
        }
    }
}

#[component]
fn DayHead(c: Book, date: NaiveDate, now: NaiveDate) -> Element {
    let under = if date == now {
        t("lc.today")
    } else {
        c.holiday(date).unwrap_or_default()
    };
    rsx! {
        div { class: if date == now { "lc-head lc-now" } else { "lc-head" }, role: "columnheader",
            "{weekday(date)} {short(date)}"
            small { {under.to_owned()} }
            Away { c: c.clone(), date }
        }
    }
}

fn cards(
    c: &Calendar,
    plan: &Plan,
    person: &str,
    date: NaiveDate,
    now: NaiveDate,
    find: &str,
) -> Element {
    let found: Vec<_> = (plan.of(person, date).iter())
        .filter_map(|(i, minutes)| {
            let task = c.tasks.get(*i)?;
            let days = c.days_of(task);
            let k = days.iter().position(|d| *d == date)? + 1;
            Some((
                task.clone(),
                (k, days.len(), *minutes),
                c.is_late(task, now),
            ))
        })
        .collect();
    rsx! {
        for m in c.meetings_on(Some(person), date) {
            MeetingCard { key: "h{m.id}", meeting: m.clone(), find }
        }
        for (task, part, late) in found {
            TaskCard { key: "v{task.id}", task: task.clone(), part, late, find }
        }
    }
}

#[component]
pub fn Board(c: Book, at: NaiveDate, now: NaiveDate, find: String) -> Element {
    let desk = use_context::<Desk>();
    let week = week(at);
    let plan = Shared::new(c.plan(week[0], week[6]));
    let people: Vec<Person> = c.present(week[0]).into_iter().cloned().collect();
    rsx! {
        div { class: "lc-grid", role: "table", "data-role": "lc-grid",
            div { class: "lc-head lc-who", role: "columnheader",
                {t("lc.person")}
                button { class: "lc-link", r#type: "button", onclick: move |_| desk.open(Form::Person(Person::default())), {t("lc.add")} }
            }
            for date in week { DayHead { key: "{date}", c: c.clone(), date, now } }
            div { class: "lc-who", role: "rowheader", {t("lc.company")} small { {count(people.len())} } }
            for date in week {
                div { key: "all{date}", class: "lc-all", "data-role": "lc-company",
                    {company(c.totals_in(&plan, date))}
                }
            }
            div { class: "lc-who", role: "rowheader", {AI_NAME} small { {t("lc.built_in")} } }
            for date in week {
                div {
                    key: "ai{date}",
                    class: "lc-cell",
                    "data-drop": "{AI}|{date}",
                    onclick: move |_| desk.open(new_task(Some(AI), Some(date))),
                    if !plan.of(AI, date).is_empty() {
                        span { class: "lc-hours", {t("lc.n_tasks").replace("{n}", &plan.of(AI, date).len().to_string())} }
                    }
                    {cards(&c, &plan, AI, date, now, &find)}
                }
            }
            for p in people {
                div { key: "{p.id}", class: "lc-who", role: "rowheader",
                    button { class: "lc-name", r#type: "button", onclick: { let p = p.clone(); move |_| desk.open(Form::Person(p.clone())) }, {p.name.as_str()} }
                    small { {p.role.as_str()} }
                }
                for date in week {
                    Cell { key: "{p.id}{date}", c: c.clone(), plan: plan.clone(), id: p.id.clone(), date, now, find: find.clone() }
                }
            }
        }
        if c.people.iter().all(|p| p.gone.is_some()) {
            div { class: "lc-empty", "data-role": "lc-empty",
                p { {t("lc.no_people")} }
                button { class: "lc-main", r#type: "button", onclick: move |_| desk.open(Form::Person(Person::default())), {t("lc.add_person")} }
            }
        }
    }
}

fn count(people: usize) -> String {
    t("lc.n_people").replace("{n}", &people.to_string())
}

fn company(all: Totals) -> Element {
    if all.capacity == 0 && all.booked == 0 {
        return rsx! { {t("lc.closed")} };
    }
    rsx! {
        b { class: if all.free() < 0 { "lc-e" } else { "" }, "{hours(all.booked)}/{hours(all.capacity)} h" }
        Bar { part: all.booked, of: all.capacity }
        {t("lc.n_work").replace("{n}", &all.working.to_string())}
    }
}

#[component]
fn Cell(
    c: Book,
    plan: Shared<Plan>,
    id: String,
    date: NaiveDate,
    now: NaiveDate,
    find: String,
) -> Element {
    let desk = use_context::<Desk>();
    let (booked, capacity) = (c.booked_in(&plan, &id, date), c.capacity(&id, date));
    let off = c.day(&id, date) == Day::Off;
    let words = match (off, booked) {
        (true, 0) => t("lc.closed").to_owned(),
        (true, _) => t("lc.off_with_meeting").to_owned(),
        _ => format!("{}/{} h", hours(booked), hours(capacity)),
    };
    let label = t("lc.cell")
        .replace("{who}", c.name(&id))
        .replace("{day}", &short(date))
        .replace("{hours}", &words);
    rsx! {
        div {
            class: if off { "lc-cell lc-shut" } else { "lc-cell" },
            "data-drop": "{id}|{date}",
            "data-role": "lc-cell",
            onclick: {
                let id = id.clone();
                move |_| desk.open(if off { Form::Day(id.clone(), date) } else { new_task(Some(&id), Some(date)) })
            },
            button {
                class: if booked > capacity { "lc-hours lc-e" } else { "lc-hours" },
                r#type: "button",
                "aria-label": label,
                onclick: {
                    let id = id.clone();
                    move |e: MouseEvent| {
                        e.stop_propagation();
                        desk.open(Form::Day(id.clone(), date));
                    }
                },
                {words}
            }
            Bar { part: booked, of: capacity }
            {cards(&c, &plan, &id, date, now, &find)}
        }
    }
}

/// Side by side when they meet: each with its place, of how many.
fn lanes(all: Vec<Meeting>) -> Vec<(Meeting, usize, usize)> {
    let mut ends = Vec::new();
    let placed: Vec<(Meeting, usize)> = (all.into_iter())
        .map(|m| {
            let i = (ends.iter().position(|e| *e <= m.from)).unwrap_or(ends.len());
            if i == ends.len() {
                ends.push(m.to);
            } else {
                ends[i] = m.to;
            }
            (m, i)
        })
        .collect();
    let n = ends.len();
    placed.into_iter().map(|(m, i)| (m, i, n)).collect()
}

/// The hours on screen: 8 to 18, or as far as the meetings of the week go.
fn span(meetings: &[&Meeting]) -> (u32, u32) {
    let from = meetings.iter().map(|m| m.from.hour()).min().unwrap_or(8);
    let to = (meetings.iter())
        .map(|m| m.to.hour() + u32::from(m.to.minute() > 0))
        .max()
        .unwrap_or(18);
    (from.min(8), to.max(18))
}

#[component]
pub fn Meetings(c: Book, at: NaiveDate, now: NaiveDate, find: String) -> Element {
    let desk = use_context::<Desk>();
    let week = week(at);
    let all: Vec<&Meeting> = week.iter().flat_map(|d| c.meetings_on(None, *d)).collect();
    let (from, to) = span(&all);
    let y = move |minutes: u32| (f64::from(minutes) / 60.0 - f64::from(from)) * HOUR;
    let clock = Local::now().time();
    let clock = clock.hour() * 60 + clock.minute();
    let place = |m: &Meeting, i: usize, n: usize| {
        let top = y(m.from.hour() * 60 + m.from.minute()) + 1.0;
        let height = (f64::from(m.minutes()) / 60.0 * HOUR - 2.0).max(25.0);
        // Whole lines only: the time shows when there is room for it.
        let lines = ((height - 6.0) / 17.6) as u32;
        let (title, time) = if lines > 2 {
            (lines - 1, "block")
        } else {
            (lines.max(1), "none")
        };
        let (left, width) = (i as f64 * 100.0 / n as f64, 100.0 / n as f64);
        format!(
            "top:{top}px;height:{height}px;left:{left}%;width:{width}%;--lines:{title};--time:{time}"
        )
    };
    rsx! {
        div { class: "lc-week", style: "--n:{to - from}", "data-role": "lc-week",
            div { class: "lc-head", {t("lc.hour")} }
            for date in week { DayHead { key: "{date}", c: c.clone(), date, now } }
            div { class: "lc-due", {t("lc.due")} }
            for date in week {
                div { key: "due{date}", class: "lc-due",
                    for task in c.tasks.iter().filter(|x| x.due == Some(date) && x.status != Status::Done) {
                        span { key: "{task.id}", title: task.title.clone(), {task.title.as_str()} }
                    }
                }
            }
            div { class: "lc-clock", "aria-hidden": "true",
                for h in from..to { span { key: "{h}", style: "top:{f64::from(h - from) * HOUR + 2.0}px", "{h}:00" } }
            }
            for date in week {
                div {
                    key: "day{date}",
                    class: "lc-day",
                    "data-drop": "|{date}",
                    "data-role": "lc-day",
                    onclick: move |e: MouseEvent| {
                        let hour = (e.element_coordinates().y / HOUR).max(0.0) as u32 + from;
                        desk.open(new_meeting(date, hour, vec![]));
                    },
                    for (m, i, n) in lanes(c.meetings_on(None, date).into_iter().cloned().collect()) {
                        MeetingCard { key: "{m.id}", style: place(&m, i, n), meeting: m.clone(), find: find.clone() }
                    }
                    if date == now && (from * 60..to * 60).contains(&clock) {
                        div { class: "lc-line", "aria-hidden": "true", style: "top:{y(clock)}px" }
                    }
                }
            }
        }
    }
}

#[component]
pub fn Month(c: Book, at: NaiveDate, now: NaiveDate) -> Element {
    let desk = use_context::<Desk>();
    let start = monday(first(at));
    let days: Vec<NaiveDate> = (start.iter_weeks())
        .take_while(|w| *w <= at || (w.year(), w.month()) == (at.year(), at.month()))
        .flat_map(week)
        .collect();
    let plan = c.plan(start, *days.last().unwrap_or(&start));
    let tasks = |date: NaiveDate| -> usize {
        let people = c.present(date).into_iter().map(|p| p.id.as_str());
        (people.chain([AI])).map(|p| plan.of(p, date).len()).sum()
    };
    let due = |date: NaiveDate| {
        let open = |x: &&Task| x.due == Some(date) && x.status != Status::Done;
        c.tasks.iter().filter(open).count()
    };
    let line = |key: &'static str, n: usize, class: &'static str| {
        (n > 0).then(|| rsx! { span { class, {t(key).replace("{n}", &n.to_string())} } })
    };
    rsx! {
        div { class: "lc-month", "data-role": "lc-month",
            for date in week(at) { div { key: "{date}", class: "lc-head", {weekday(date)} } }
            for date in days {
                button {
                    key: "d{date}",
                    r#type: "button",
                    class: format!("lc-date{}{}", if date.month() == at.month() { "" } else { " lc-other" }, if c.closed(date) { " lc-shut" } else { "" }),
                    "data-role": "lc-date",
                    onclick: move |_| {
                        let mut to = desk.at;
                        to.set(date);
                        desk.show(View::Board);
                    },
                    b { class: if date == now { "lc-now" } else { "" }, "{date.day()}" }
                    if let Some(name) = c.holiday(date) { span { class: "lc-m", {name.to_owned()} } }
                    {line("lc.n_tasks", tasks(date), "")}
                    {line("lc.n_meetings", c.meetings_on(None, date).len(), "lc-now")}
                    {line("lc.n_due", due(date), "lc-m")}
                    for (p, day) in c.unusual(date) {
                        span { key: "{p.id}", class: "lc-away", "{p.name} {day_words(day)}" }
                    }
                }
            }
        }
    }
}

fn leave_words((from, to, day): (NaiveDate, NaiveDate, Day)) -> String {
    let mut words = short(from);
    if to != from {
        words += &format!(" – {}", short(to));
    }
    if day == Day::Half {
        words += &format!(" {}", t("lc.half_day"));
    }
    words
}

#[component]
pub fn Staff(c: Book, at: NaiveDate, now: NaiveDate, find: String) -> Element {
    let desk = use_context::<Desk>();
    let week = week(at);
    let plan = c.plan(week[0], week[6]);
    let people: Vec<Person> = c.present(week[0]).into_iter().cloned().collect();
    let today = c.totals(now);
    let all = week.map(|d| c.totals_in(&plan, d));
    let sum = |f: fn(&Totals) -> i64| all.iter().map(f).sum::<i64>();
    let of_week = |id: &str| -> (u32, u32, usize) {
        let booked = week.iter().map(|d| c.booked_in(&plan, id, *d)).sum();
        let capacity = week.iter().map(|d| c.capacity(id, *d)).sum();
        let tasks: BTreeSet<usize> = (week.iter())
            .flat_map(|d| plan.of(id, *d).iter().map(|x| x.0))
            .collect();
        (booked, capacity, tasks.len())
    };
    let row = |name: &'static str, f: fn(&Totals) -> i64| {
        rsx! {
            tr { "data-role": name,
                th { scope: "row", {t(name)} }
                for (d, x) in week.iter().zip(&all) {
                    td { key: "{d}", class: if f(x) < 0 { "lc-e" } else { "" }, {hours(f(x))} }
                }
                td { {hours(sum(f))} }
            }
        }
    };
    rsx! {
        div { class: "lc-sum", "data-role": "lc-today",
            div { b { "{hours(today.capacity)} h" } {t("lc.sum_hours")} }
            div { b { "{today.working}/{today.people}" } {t("lc.sum_people")} }
            div { b { "{hours(today.booked)} h" } {t("lc.sum_booked")} }
            div { b { class: if today.free() < 0 { "lc-e" } else { "" }, "{hours(today.free())} h" } {t("lc.sum_free")} }
        }
        div { class: "lc-bar-top",
            span { class: "lc-m", {count(people.len())} }
            button { r#type: "button", onclick: move |_| desk.open(Form::Hours), {t("lc.hours")} }
            button { r#type: "button", onclick: move |_| desk.open(Form::Person(Person::default())), {t("lc.add_person")} }
        }
        div { "data-role": "lc-staff",
            for p in people.clone() {
                div { key: "{p.id}", class: format!("lc-row{}", faded(&find, &p.name)), "data-role": "lc-person",
                    div { b { {p.name.as_str()} } small { {p.role.as_str()} } }
                    div { class: "lc-is",
                        i { class: match c.day(&p.id, now) { Day::Work => "lc-dot lc-done", Day::Half => "lc-dot lc-check", Day::Off => "lc-dot" }, "aria-hidden": "true" }
                        span { {day_words(c.day(&p.id, now))} }
                    }
                    div {
                        span { class: if of_week(&p.id).0 > of_week(&p.id).1 { "lc-e" } else { "" }, "{hours(of_week(&p.id).0)}/{hours(of_week(&p.id).1)} h" }
                        ", "
                        {t("lc.n_tasks").replace("{n}", &of_week(&p.id).2.to_string())}
                        Bar { part: of_week(&p.id).0, of: of_week(&p.id).1 }
                    }
                    div {
                        small { {t("lc.next_leave")} }
                        for l in c.leave(&p.id, now) { span { key: "{l.0}", class: "lc-away", {leave_words(l)} } }
                        if c.leave(&p.id, now).is_empty() { span { class: "lc-m", {t("lc.none")} } }
                    }
                    div { class: "lc-acts",
                        button { r#type: "button", "data-role": "lc-leave", onclick: { let id = p.id.clone(); move |_| desk.open(Form::Leave(id.clone())) }, {t("lc.leave")} }
                        button { r#type: "button", "aria-label": t("lc.edit_who").replace("{who}", &p.name), onclick: { let p = p.clone(); move |_| desk.open(Form::Person(p.clone())) }, {t("lc.edit")} }
                    }
                }
            }
        }
        if people.is_empty() {
            p { class: "lc-empty lc-m", {t("lc.no_people")} }
        } else {
            h2 { class: "lc-h", {t("lc.total")} }
            div { class: "lc-wide", tabindex: "0", role: "region", "aria-label": t("lc.total"),
                table { class: "lc-total", "data-role": "lc-total",
                    thead { tr {
                        th { scope: "col", {t("lc.person")} }
                        for d in week { th { key: "{d}", scope: "col", class: if d == now { "lc-now" } else { "" }, "{weekday(d)} {short(d)}" } }
                        th { scope: "col", {t("lc.all_week")} }
                    } }
                    tbody {
                        for p in people {
                            tr { key: "{p.id}",
                                th { scope: "row", {p.name.as_str()} }
                                for d in week {
                                    td { key: "{d}",
                                        button {
                                            class: "lc-hours",
                                            r#type: "button",
                                            "aria-label": t("lc.cell").replace("{who}", &p.name).replace("{day}", &short(d)).replace("{hours}", &hours(c.capacity(&p.id, d))),
                                            onclick: { let id = p.id.clone(); move |_| desk.open(Form::Day(id.clone(), d)) },
                                            {if c.capacity(&p.id, d) == 0 { t("lc.closed").to_owned() } else { hours(c.capacity(&p.id, d)) }}
                                        }
                                    }
                                }
                                td { {hours(of_week(&p.id).1)} }
                            }
                        }
                    }
                    tfoot {
                        {row("lc.total_hours", |x| x.capacity.into())}
                        {row("lc.total_booked", |x| x.booked.into())}
                        {row("lc.total_free", Totals::free)}
                        tr {
                            th { scope: "row", {t("lc.total_people")} }
                            for (d, x) in week.iter().zip(&all) { td { key: "{d}", "{x.working}" } }
                            td {}
                        }
                    }
                }
            }
        }
    }
}

/// The words of an alert, and the form that mends it.
fn told(c: &Calendar, alert: &Alert) -> Option<(String, String, Form)> {
    Some(match alert {
        Alert::Late(id) => {
            let task = c.task(id)?;
            let last = c.days_of(task).last().map_or(String::new(), |d| short(*d));
            let words = t("lc.late_words")
                .replace("{who}", c.name(task.person.as_deref()?))
                .replace("{last}", &last)
                .replace("{due}", &short(task.due?));
            (
                format!("{}: {}", task.title, t("lc.is_late")),
                words,
                Form::Task(task.clone()),
            )
        }
        Alert::DueSoon(id) => {
            let task = c.task(id)?;
            let words = t("lc.soon_words").replace("{due}", &short(task.due?));
            (
                format!("{}: {}", task.title, t("lc.is_soon")),
                words,
                Form::Task(task.clone()),
            )
        }
        Alert::TooMuch { person, date } => (
            format!("{} {}", c.name(person), t("lc.too_much")),
            format!(
                "{} {}: {}/{} h",
                weekday(*date),
                short(*date),
                hours(c.booked(person, *date)),
                hours(c.capacity(person, *date))
            ),
            Form::Day(person.clone(), *date),
        ),
        Alert::MeetingOnDayOff { meeting, person } => {
            let m = c.meeting(meeting)?;
            (
                format!("{} {}", c.name(person), t("lc.meets_off")),
                format!("{}: {}", short(m.date), m.title),
                Form::Meeting(m.clone()),
            )
        }
        Alert::MeetingClash { meeting, person } => {
            let m = c.meeting(meeting)?;
            (
                format!("{} {}", c.name(person), t("lc.clash")),
                format!("{} {}: {}", short(m.date), m.from.format("%H:%M"), m.title),
                Form::Meeting(m.clone()),
            )
        }
    })
}

#[component]
pub fn Side(c: Book, at: NaiveDate, now: NaiveDate, find: String) -> Element {
    let desk = use_context::<Desk>();
    let mut waiting: Vec<&Task> = c.tasks.iter().filter(|x| x.person.is_none()).collect();
    waiting.sort_by_key(|x| (x.due.is_none(), x.due));
    let look: Vec<_> = (c.alerts(now, at).iter())
        .filter_map(|a| told(&c, a))
        .collect();
    rsx! {
        div { class: "lc-side",
            section { class: "lc-box lc-wait",
                h2 { {t("lc.waiting")} span { {t("lc.n_tasks").replace("{n}", &waiting.len().to_string())} } }
                div { class: "lc-list", "data-drop": "none", "data-role": "lc-waiting",
                    for task in waiting.iter() {
                        TaskCard { key: "{task.id}", task: (*task).clone(), part: None, late: task.due.is_some_and(|d| d < now), find: find.clone() }
                    }
                    if waiting.is_empty() { p { class: "lc-m", {t("lc.none_waiting")} } }
                }
            }
            section { class: "lc-box lc-look",
                h2 { {t("lc.look")} span { {t("lc.n_places").replace("{n}", &look.len().to_string())} } }
                div { class: "lc-list", "data-role": "lc-look",
                    for (i, (head, words, form)) in look.iter().cloned().enumerate() {
                        button { key: "{i}{head}", class: "lc-card", r#type: "button", title: head.clone(), onclick: move |_| desk.open(form.clone()),
                            b { "{head}" }
                            span { {words} }
                        }
                    }
                    if look.is_empty() { p { class: "lc-m", {t("lc.nothing")} } }
                }
            }
        }
    }
}
