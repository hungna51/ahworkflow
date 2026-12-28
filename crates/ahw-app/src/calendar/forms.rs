//! The forms of the Lịch tab, and its date picker.
//!
//! The picker: Lucian UX/UI Prompt #431 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#431

use ahw_core::calendar::{
    AI, AI_NAME, Act, Day, Holiday, Hours, Meeting, Person, Status, Task, monday, short,
};
use chrono::{Datelike, Days, Months, NaiveDate, NaiveTime};
use dioxus::prelude::*;

use super::{Book, Desk, Form, day_words, first, hours, new_meeting, new_task, weekday};
use crate::state::{ModalEscape, OpenModals};
use crate::strings::t;

fn long(date: NaiveDate) -> String {
    format!("{}, {}/{}", weekday(date), short(date), date.year())
}

/// Minutes of "4,5" or "4.5" hours.
fn minutes(text: &str) -> Result<u32, String> {
    let hours = text.trim().replace(',', ".").parse::<f64>().ok();
    let hours = hours.filter(|h| (0.0..=1000.0).contains(h));
    hours
        .map(|h| (h * 60.0).round() as u32)
        .ok_or_else(|| t("lc.bad_hours").to_owned())
}

/// Which date picker is open; Escape closes it before the form.
#[derive(Clone, Copy)]
struct Picking(Signal<Option<&'static str>>);

/// A date, picked in a month that opens under it.
#[component]
fn DateField(
    id: &'static str,
    label: &'static str,
    mut value: Signal<Option<NaiveDate>>,
    /// The words of the button that takes the date away; none when there must be one.
    clear: Option<&'static str>,
    now: NaiveDate,
) -> Element {
    let mut picking = use_context::<Picking>().0;
    let mut month = use_signal(|| first(now));
    let mut way = use_signal(|| "");
    let open = picking() == Some(id);
    let chosen = value();
    let mut turn = move |to: NaiveDate| {
        way.set(if to > *month.peek() {
            "lc-left"
        } else {
            "lc-right"
        });
        month.set(to);
    };
    let shown = month();
    let start = monday(shown);
    let mark = chosen
        .filter(|d| (d.year(), d.month()) == (shown.year(), shown.month()))
        .map(|d| (d - start).num_days());
    rsx! {
        div { class: "lc-field",
            span { id: "{id}-name", {label} }
            button {
                r#type: "button",
                id,
                class: "lc-pick",
                "aria-expanded": open.to_string(),
                "aria-labelledby": "{id}-name {id}",
                "data-role": id,
                onclick: move |_| {
                    if picking() == Some(id) {
                        picking.set(None);
                    } else {
                        way.set("");
                        month.set(first(value.peek().unwrap_or(now)));
                        picking.set(Some(id));
                    }
                },
                {chosen.map_or_else(|| t("lc.no_date").to_owned(), long)}
            }
            if open {
                div { class: "lc-cal", "data-role": "lc-cal",
                    header {
                        b { "aria-live": "polite", {t("lc.month_of").replace("{m}", &shown.month().to_string()).replace("{y}", &shown.year().to_string())} }
                        button { r#type: "button", "aria-label": t("lc.month_back"), onclick: move |_| { let m = month() - Months::new(1); turn(m) }, "‹" }
                        button { r#type: "button", "aria-label": t("lc.month_on"), onclick: move |_| { let m = month() + Months::new(1); turn(m) }, "›" }
                    }
                    div { class: "lc-cal-names", "aria-hidden": "true",
                        for d in start.iter_days().take(7) { span { key: "{d}", {weekday(d)} } }
                    }
                    div {
                        class: "lc-cal-box",
                        tabindex: "0",
                        role: "group",
                        "aria-label": chosen.map_or_else(|| label.to_owned(), |d| format!("{label}: {}", long(d))),
                        onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                        onkeydown: move |e: KeyboardEvent| {
                            let at = value.peek().unwrap_or(now);
                            let to = match e.key() {
                                Key::ArrowLeft => at - Days::new(1),
                                Key::ArrowRight => at + Days::new(1),
                                Key::ArrowUp => at - Days::new(7),
                                Key::ArrowDown => at + Days::new(7),
                                Key::PageUp => at - Months::new(1),
                                Key::PageDown => at + Months::new(1),
                                Key::Enter => { e.prevent_default(); picking.set(None); return; }
                                _ => return,
                            };
                            e.prevent_default();
                            value.set(Some(to));
                            if first(to) != month() { turn(first(to)); }
                        },
                        for m in [shown] {
                            div { key: "{m}", class: format!("lc-cal-days {way}"),
                                if let Some(n) = mark {
                                    i { "aria-hidden": "true", style: "--col:{n % 7};--row:{n / 7}" }
                                }
                                for d in start.iter_days().take(42) {
                                    if d.month() == m.month() {
                                        button {
                                            key: "{d}",
                                            r#type: "button",
                                            tabindex: "-1",
                                            class: if d == now { "lc-now" } else { "" },
                                            "aria-pressed": (chosen == Some(d)).to_string(),
                                            "aria-label": long(d),
                                            onclick: move |_| {
                                                value.set(Some(d));
                                                spawn(async move {
                                                    // The mark slides there first.
                                                    tokio::time::sleep(std::time::Duration::from_millis(260)).await;
                                                    if picking() == Some(id) { picking.set(None); }
                                                });
                                            },
                                            "{d.day()}"
                                        }
                                    } else {
                                        span { key: "{d}" }
                                    }
                                }
                            }
                        }
                    }
                    if let Some(words) = clear {
                        button { class: "lc-link", r#type: "button", onclick: move |_| { value.set(None); picking.set(None); }, {words} }
                    }
                }
            }
        }
    }
}

/// The card around a form. `on_save` says why not, when it is refused.
#[component]
fn Frame(
    title: String,
    on_save: Callback<(), Result<(), String>>,
    /// What stands at the left of the buttons.
    side: Element,
    children: Element,
) -> Element {
    let desk = use_context::<Desk>();
    let mut form = desk.form;
    let mut picking = use_context_provider(|| Picking(Signal::new(None))).0;
    let mut error = use_signal(String::new);
    let modals = try_use_context::<OpenModals>();
    use_hook(|| modals.map(|m| m.enter()));
    let esc = try_use_context::<ModalEscape>();
    let mut seen = use_hook(|| CopyValue::new(esc.map_or(0, |e| *e.0.peek())));
    use_effect(move || {
        let n = esc.map_or(0, |e| (e.0)());
        if n > *seen.peek() {
            seen.set(n);
            if picking.peek().is_some() {
                picking.set(None);
            } else {
                form.set(None);
            }
        }
    });
    rsx! {
        div { class: "lc-back",
            form {
                class: "lc-form",
                role: "dialog",
                "aria-modal": "true",
                "aria-labelledby": "lc-form-title",
                "data-role": "lc-form",
                novalidate: true,
                onsubmit: move |e| {
                    e.prevent_default();
                    match on_save.call(()) {
                        Ok(()) => form.set(None),
                        Err(why) => error.set(why),
                    }
                },
                h2 { id: "lc-form-title", {title} }
                {children}
                p { class: "lc-e", role: "alert", "data-role": "lc-form-error", {error()} }
                div { class: "lc-buttons",
                    {side}
                    button { r#type: "button", "data-role": "lc-form-close", onclick: move |_| form.set(None), {t("lc.close")} }
                    button { class: "lc-main", r#type: "submit", "data-role": "lc-form-save", {t("lc.save")} }
                }
            }
        }
    }
}

/// The button that takes the thing of the form away.
#[component]
fn Remove(words: &'static str, act: ReadSignal<Act>) -> Element {
    let desk = use_context::<Desk>();
    let mut form = desk.form;
    rsx! {
        button {
            class: "lc-first lc-e",
            r#type: "button",
            "data-role": "lc-form-remove",
            onclick: move |_| {
                form.set(None);
                desk.try_act(&act.peek());
            },
            {words}
        }
    }
}

#[component]
fn Text(
    id: &'static str,
    label: &'static str,
    mut value: Signal<String>,
    #[props(default = "text")] kind: &'static str,
    /// It has the cursor when the form opens.
    #[props(default)]
    begin: bool,
) -> Element {
    rsx! {
        label { class: "lc-field", r#for: id,
            span { {label} }
            input {
                id,
                "data-role": id,
                r#type: kind,
                maxlength: "120",
                value: value(),
                oninput: move |e| value.set(e.value()),
                onmounted: move |e| async move { if begin { let _ = e.set_focus(true).await; } },
            }
        }
    }
}

#[component]
fn Note(mut value: Signal<String>) -> Element {
    rsx! {
        label { class: "lc-field", r#for: "lc-note",
            span { {t("lc.note")} }
            textarea { id: "lc-note", rows: "2", value: value(), oninput: move |e| value.set(e.value()) }
        }
    }
}

#[component]
pub fn Card(form: Form, c: Book, now: NaiveDate) -> Element {
    match form {
        Form::Task(task) => rsx! { TaskForm { task, c, now } },
        Form::Meeting(meeting) => rsx! { MeetingForm { meeting, c, now } },
        Form::Day(person, date) => rsx! { DayForm { person, date, c } },
        Form::Leave(person) => rsx! { LeaveForm { person, c, now } },
        Form::Person(person) => rsx! { PersonForm { person, now } },
        Form::Hours => rsx! { HoursForm { old: c.hours.clone() } },
    }
}

#[component]
fn TaskForm(task: Task, c: Book, now: NaiveDate) -> Element {
    let desk = use_context::<Desk>();
    let new = task.id.is_empty();
    let title = use_signal(|| task.title.clone());
    let mut person = use_signal(|| task.person.clone().unwrap_or_default());
    let start = use_signal(|| Some(task.start.unwrap_or(now)));
    let days = use_signal(|| task.days.to_string());
    let time = use_signal(|| hours(task.minutes));
    let due = use_signal(|| task.due);
    let mut status = use_signal(|| task.status);
    let note = use_signal(|| task.note.clone());
    let id = task.id.clone();
    let save = use_callback(move |()| {
        let person = Some(person()).filter(|p| !p.is_empty());
        desk.act(&Act::SaveTask(Task {
            id: id.clone(),
            title: title(),
            start: start().filter(|_| person.is_some()),
            person,
            days: days()
                .trim()
                .parse()
                .map_err(|_| t("lc.bad_days").to_owned())?,
            minutes: minutes(&time())?,
            due: due(),
            status: status(),
            note: note(),
        }))
    });
    let people = c.people.iter().filter(|p| p.gone.is_none());
    // Someone who left stays the one who did it.
    let gone = (task.person.as_deref()).filter(|p| c.person(p).is_some_and(|p| p.gone.is_some()));
    rsx! {
        Frame {
            title: if new { t("lc.new_task") } else { t("lc.task") },
            on_save: save,
            side: rsx! { if !new { Remove { words: t("lc.remove"), act: Act::RemoveTask(task.id.clone()) } } },
            Text { id: "lc-title", label: t("lc.task_title"), value: title, begin: true }
            label { class: "lc-field", r#for: "lc-person",
                span { {t("lc.who_does")} }
                select { id: "lc-person", "data-role": "lc-person-pick", onchange: move |e| person.set(e.value()),
                    option { value: "", selected: person().is_empty(), {t("lc.nobody")} }
                    option { value: AI, selected: person() == AI, {AI_NAME} }
                    for p in people { option { key: "{p.id}", value: p.id.clone(), selected: person() == p.id, {p.name.as_str()} } }
                    if let Some(p) = gone { option { value: p.to_owned(), selected: person() == p, {c.name(p).to_owned()} } }
                }
            }
            div { class: "lc-two",
                Text { id: "lc-days", label: t("lc.days"), value: days, kind: "number" }
                Text { id: "lc-hours", label: t("lc.task_hours"), value: time }
            }
            DateField { id: "lc-start", label: t("lc.start"), value: start, clear: None, now }
            DateField { id: "lc-due", label: t("lc.due"), value: due, clear: t("lc.no_due"), now }
            label { class: "lc-field", r#for: "lc-status",
                span { {t("lc.status")} }
                select {
                    id: "lc-status",
                    onchange: move |e| {
                        let i = e.value().parse::<usize>().unwrap_or(0);
                        status.set(Status::ALL.get(i).copied().unwrap_or_default());
                    },
                    for (i, s) in Status::ALL.into_iter().enumerate() { option { key: "{i}", value: "{i}", selected: status() == s, {s.words()} } }
                }
            }
            Note { value: note }
        }
    }
}

#[component]
fn MeetingForm(meeting: Meeting, c: Book, now: NaiveDate) -> Element {
    let desk = use_context::<Desk>();
    let new = meeting.id.is_empty();
    let title = use_signal(|| meeting.title.clone());
    let date = use_signal(|| Some(meeting.date));
    let from = use_signal(|| meeting.from.format("%H:%M").to_string());
    let to = use_signal(|| meeting.to.format("%H:%M").to_string());
    let mut people = use_signal(|| meeting.people.clone());
    let note = use_signal(|| meeting.note.clone());
    let id = meeting.id.clone();
    let save = use_callback(move |()| {
        let time = |s: String| {
            NaiveTime::parse_from_str(s.get(..5).unwrap_or(&s), "%H:%M")
                .map_err(|_| t("lc.bad_time").to_owned())
        };
        desk.act(&Act::SaveMeeting(Meeting {
            id: id.clone(),
            title: title(),
            date: date().ok_or_else(|| t("lc.bad_date").to_owned())?,
            from: time(from())?,
            to: time(to())?,
            people: people(),
            note: note(),
        }))
    });
    let asked: Vec<&Person> = (c.people.iter())
        .filter(|p| p.gone.is_none() || meeting.people.contains(&p.id))
        .collect();
    let away = |id: &str| date().is_some_and(|d| c.day(id, d) == Day::Off);
    rsx! {
        Frame {
            title: if new { t("lc.new_meeting") } else { t("lc.meeting") },
            on_save: save,
            side: rsx! { if !new { Remove { words: t("lc.remove"), act: Act::RemoveMeeting(meeting.id.clone()) } } },
            Text { id: "lc-title", label: t("lc.meeting_title"), value: title, begin: true }
            DateField { id: "lc-date", label: t("lc.date"), value: date, clear: None, now }
            div { class: "lc-two",
                Text { id: "lc-from", label: t("lc.from"), value: from, kind: "time" }
                Text { id: "lc-to", label: t("lc.to"), value: to, kind: "time" }
            }
            fieldset {
                legend { {t("lc.who_comes")} }
                for p in asked {
                    label { key: "{p.id}",
                        input {
                            r#type: "checkbox",
                            checked: people().contains(&p.id),
                            onchange: {
                                let id = p.id.clone();
                                move |e: FormEvent| {
                                    let mut people = people.write();
                                    people.retain(|x| *x != id);
                                    if e.checked() { people.push(id.clone()); }
                                }
                            },
                        }
                        {p.name.as_str()}
                        if away(&p.id) { span { class: "lc-m", " ({day_words(Day::Off)})" } }
                    }
                }
            }
            Note { value: note }
        }
    }
}

#[component]
fn DayPick(mut value: Signal<Day>, words: [&'static str; 3]) -> Element {
    rsx! {
        fieldset {
            legend { {t("lc.kind")} }
            for (day, words) in [Day::Off, Day::Half, Day::Work].into_iter().zip(words) {
                label { key: "{words}",
                    input { r#type: "radio", name: "lc-day-kind", "data-role": "lc-kind", checked: value() == day, onchange: move |_| value.set(day) }
                    {words}
                }
            }
        }
    }
}

#[component]
fn DayForm(person: String, date: NaiveDate, c: Book) -> Element {
    let desk = use_context::<Desk>();
    let kind = use_signal(|| c.day(&person, date));
    let day = c.hours.minutes;
    let save = use_callback({
        let person = person.clone();
        move |()| {
            desk.act(&Act::SetDays {
                person: person.clone(),
                from: date,
                to: date,
                day: kind(),
            })
        }
    });
    let mut said = t("lc.booked").replace("{h}", &hours(c.booked(&person, date)));
    if let Some(name) = c.holiday(date) {
        said += &format!(" {name}.");
    }
    rsx! {
        Frame {
            title: format!("{}, {}", c.name(&person), long(date)),
            on_save: save,
            side: rsx! {
                button { class: "lc-first", r#type: "button", onclick: { let p = person.clone(); move |_| desk.open(new_task(Some(&p), Some(date))) }, {t("lc.add_task")} }
                button { r#type: "button", onclick: { let p = person.clone(); move |_| desk.open(new_meeting(date, 9, vec![p.clone()])) }, {t("lc.add_meeting")} }
            },
            p { class: "lc-m", {said} }
            DayPick { value: kind, words: [t("lc.pick_off"), t("lc.pick_half"), t("lc.pick_work")] }
            p { class: "lc-m", {t("lc.day_hours").replace("{day}", &hours(day)).replace("{half}", &hours(day / 2))} }
        }
    }
}

#[component]
fn LeaveForm(person: String, c: Book, now: NaiveDate) -> Element {
    let desk = use_context::<Desk>();
    let from = use_signal(|| Some(now));
    let mut to = use_signal(|| Some(now));
    // A leave that begins later does not end before.
    use_effect(move || {
        if from() > *to.peek() {
            to.set(from());
        }
    });
    let kind = use_signal(|| Day::Off);
    let title = format!("{}: {}", t("lc.leave"), c.name(&person));
    let save = use_callback(move |()| {
        let bad = || t("lc.bad_date").to_owned();
        desk.act(&Act::SetDays {
            person: person.clone(),
            from: from().ok_or_else(bad)?,
            to: to().ok_or_else(bad)?,
            day: kind(),
        })
    });
    rsx! {
        Frame { title, on_save: save, side: rsx! {},
            DateField { id: "lc-from-day", label: t("lc.from_day"), value: from, clear: None, now }
            DateField { id: "lc-to-day", label: t("lc.to_day"), value: to, clear: None, now }
            DayPick { value: kind, words: [t("lc.pick_off"), t("lc.pick_half"), t("lc.pick_back")] }
        }
    }
}

#[component]
fn PersonForm(person: Person, now: NaiveDate) -> Element {
    let desk = use_context::<Desk>();
    let new = person.id.is_empty();
    let name = use_signal(|| person.name.clone());
    let role = use_signal(|| person.role.clone());
    let old = person.clone();
    let save = use_callback(move |()| {
        desk.act(&Act::SavePerson(Person {
            name: name(),
            role: role(),
            ..old.clone()
        }))
    });
    rsx! {
        Frame {
            title: if new { t("lc.add_person") } else { t("lc.person") },
            on_save: save,
            side: rsx! { if !new { Remove { words: t("lc.remove_person"), act: Act::RemovePerson { id: person.id.clone(), today: now } } } },
            Text { id: "lc-name", label: t("lc.name"), value: name, begin: true }
            Text { id: "lc-role", label: t("lc.role"), value: role }
        }
    }
}

#[component]
fn HoursForm(old: Hours) -> Element {
    let desk = use_context::<Desk>();
    let mut days = use_signal(|| old.weekdays.clone());
    let time = use_signal(|| hours(old.minutes));
    let mut holidays = use_signal(|| {
        let lines: Vec<String> = old.holidays.iter().map(Holiday::words).collect();
        lines.join("\n")
    });
    let save = use_callback(move |()| {
        let holidays = holidays();
        let lines = holidays.lines().filter(|l| !l.trim().is_empty());
        desk.act(&Act::SetHours(Hours {
            weekdays: days(),
            minutes: minutes(&time())?,
            holidays: lines.map(Holiday::read).collect::<Result<_, _>>()?,
        }))
    });
    rsx! {
        Frame { title: t("lc.hours"), on_save: save, side: rsx! {},
            Text { id: "lc-day-hours", label: t("lc.one_day"), value: time, begin: true }
            fieldset {
                legend { {t("lc.work_days")} }
                for (n, name) in (1_u32..).zip(super::WEEKDAYS) {
                    label { key: "{n}",
                        input {
                            r#type: "checkbox",
                            checked: days().contains(&n),
                            onchange: move |e| { if e.checked() { days.write().insert(n); } else { days.write().remove(&n); } },
                        }
                        {name}
                    }
                }
            }
            label { class: "lc-field", r#for: "lc-holidays",
                span { {t("lc.holidays")} }
                textarea { id: "lc-holidays", rows: "5", value: holidays(), oninput: move |e| holidays.set(e.value()) }
            }
            p { class: "lc-m", {t("lc.holidays_help")} }
        }
    }
}
