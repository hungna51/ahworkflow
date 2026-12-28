//! The Lịch tab (G28): who does what on which day, meetings, days off, and the hours of the
//! company. It is a page of the app itself, there without any plugin. Its look follows the draft
//! `docs/specs/G28-lich/mau-lich.html`.

mod forms;
mod views;

use std::ops::Deref;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use ahw_core::actions::{self, Action, Actor};
use ahw_core::calendar::{self, Act, Calendar, Day, Meeting, Person, Step, Task, monday, week};
use ahw_core::context::Context;
use chrono::{Datelike, Days, Months, NaiveDate, NaiveTime};
use dioxus::prelude::*;
use serde_json::Value;

use crate::strings::t;

const MOTION: &str = include_str!("../../assets/lich.js");
/// Seconds the floating undo button stays.
const PILL: u32 = 5;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Board,
    Meetings,
    Month,
    Staff,
}

impl View {
    const ALL: [(Self, &'static str); 4] = [
        (Self::Board, "lc.board"),
        (Self::Meetings, "lc.meetings"),
        (Self::Month, "lc.month"),
        (Self::Staff, "lc.staff"),
    ];
}

/// The form on screen, with what it began with.
#[derive(Debug, Clone, PartialEq)]
pub enum Form {
    Task(Task),
    Meeting(Meeting),
    /// The hours of one person on one day.
    Day(String, NaiveDate),
    Leave(String),
    Person(Person),
    Hours,
}

impl Form {
    fn id(&self) -> &str {
        match self {
            Self::Task(Task { id, .. })
            | Self::Meeting(Meeting { id, .. })
            | Self::Person(Person { id, .. })
            | Self::Day(id, _)
            | Self::Leave(id) => id,
            Self::Hours => "",
        }
    }
}

/// One value for hundreds of cells: handed on without a copy, and the same only when it is the
/// same one, so a cell is not drawn again for nothing.
pub struct Shared<T>(Rc<T>);

impl<T> Shared<T> {
    fn new(value: T) -> Self {
        Self(Rc::new(value))
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

pub type Book = Shared<Calendar>;

/// How the board comes in: a class of `lich.css`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    In,
    Left,
    Right,
}

impl Way {
    fn class(self) -> &'static str {
        match self {
            Self::In => "lc-in",
            Self::Left => "lc-left",
            Self::Right => "lc-right",
        }
    }
}

/// The state of the tab, held by the app: it stays while other pages are open.
#[derive(Clone, Copy, PartialEq)]
pub struct Desk {
    dir: Signal<PathBuf>,
    /// The calendar on disk, or why it cannot be read.
    pub now: Signal<Result<Book, String>>,
    pub view: Signal<View>,
    /// A day of the week or month on screen.
    pub at: Signal<NaiveDate>,
    pub find: Signal<String>,
    pub form: Signal<Option<Form>>,
    /// What was said last, and whether it is a refusal.
    notice: Signal<(String, bool)>,
    steps: Signal<Vec<Step>>,
    pill: Signal<u32>,
    way: Signal<Way>,
}

pub fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

pub fn use_calendar(dir: impl FnOnce() -> PathBuf) -> Desk {
    let dir = use_signal(dir);
    let desk = Desk {
        dir,
        now: use_signal(|| Calendar::load(&dir.peek()).map(Shared::new)),
        view: use_signal(View::default),
        at: use_signal(today),
        find: use_signal(String::new),
        form: use_signal(|| None),
        notice: use_signal(|| (String::new(), false)),
        steps: use_signal(Vec::new),
        pill: use_signal(|| 0),
        way: use_signal(|| Way::In),
    };
    use_context_provider(|| desk);
    desk
}

impl Desk {
    fn say(mut self, words: String, bad: bool) {
        self.notice.set((words, bad));
    }

    /// Does `act`; why not, when it is refused.
    pub fn act(mut self, act: &Act) -> Result<(), String> {
        let done = calendar::change(&self.dir.peek(), act);
        let mut line = Action::now(Actor::User, "calendar", "calendar", "");
        match done {
            Ok(step) => {
                line.summary.clone_from(&step.words);
                note(&line);
                // What another chat wrote meanwhile is a step of its own.
                self.outside(&step.before);
                self.say(step.words.clone(), false);
                self.now.set(Ok(Shared::new(step.after.clone())));
                self.steps.write().push(step);
                self.pill.set(PILL);
                Ok(())
            }
            Err(e) => {
                (line.ok, line.summary) = (false, e.clone());
                note(&line);
                Err(e)
            }
        }
    }

    /// Like [`Desk::act`]; a refusal is said on the page.
    pub fn try_act(self, act: &Act) {
        if let Err(e) = self.act(act) {
            self.say(e, true);
        }
    }

    pub fn undo(mut self) {
        let Some(step) = self.steps.peek().last().cloned() else {
            return;
        };
        self.pill.set(0);
        match calendar::put_back(&self.dir.peek(), &step) {
            Ok(()) => {
                self.steps.write().pop();
                self.say(t("lc.undone").replace("{what}", &step.words), false);
                self.now.set(Ok(Shared::new(step.before)));
                note(&Action::now(
                    Actor::User,
                    "undo",
                    "calendar",
                    &format!("Hoàn tác: {}", step.words),
                ));
            }
            Err(e) => {
                self.refresh();
                self.say(e, true);
            }
        }
    }

    /// Keeps a change made elsewhere among the steps, so that undo goes through it in order.
    fn outside(mut self, now: &Calendar) {
        let before = match &*self.now.peek() {
            Ok(c) if **c != *now => (**c).clone(),
            _ => return,
        };
        self.steps.write().push(Step {
            before,
            after: now.clone(),
            words: t("lc.by_assistant").to_owned(),
        });
    }

    /// Reads the file again: the assistant changed it.
    pub fn refresh(mut self) {
        let now = Calendar::load(&self.dir.peek());
        if let Ok(c) = &now {
            self.outside(c);
        }
        self.now.set(now.map(Shared::new));
    }

    /// Whether the user has the form of this task, meeting or person open.
    pub fn editing(self, id: &str) -> bool {
        (self.form.peek().as_ref()).is_some_and(|f| !id.is_empty() && f.id() == id)
    }

    fn show(mut self, view: View) {
        if *self.view.peek() != view {
            self.way.set(Way::In);
            self.view.set(view);
        }
    }

    fn go(mut self, to: NaiveDate) {
        let at = *self.at.peek();
        self.way.set(if to < at { Way::Right } else { Way::Left });
        self.at.set(to);
    }

    /// A week or a month on or back.
    fn turn(self, on: bool) {
        let at = *self.at.peek();
        self.go(match (*self.view.peek(), on) {
            (View::Month, true) => first(at) + Months::new(1),
            (View::Month, false) => first(at) - Months::new(1),
            (_, true) => at + Days::new(7),
            (_, false) => at - Days::new(7),
        });
    }

    pub fn open(mut self, form: Form) {
        self.form.set(Some(form));
    }

    /// A card was let go over a place.
    fn dropped(self, key: &str, place: &str) {
        let now = self.now.peek();
        let (Some((kind, id)), Ok(c)) = (key.split_once(':'), &*now) else {
            return;
        };
        let id = id.to_owned();
        let to = place.split_once('|').and_then(|(person, date)| {
            let date: NaiveDate = date.parse().ok()?;
            Some((person.to_owned(), date))
        });
        let act = match (kind, to) {
            ("v", Some((person, _))) if person.is_empty() => return,
            ("v", to) => {
                let Some(task) = c.task(&id) else { return };
                if task.person.clone().zip(task.start) == to {
                    return;
                }
                Act::Assign { id, to }
            }
            ("h", Some((_, date))) if c.meeting(&id).is_some_and(|m| m.date != date) => {
                Act::MoveMeeting { id, date }
            }
            _ => return,
        };
        // `act` sets what is borrowed here.
        spawn(async move { self.try_act(&act) });
    }
}

fn note(line: &Action) {
    if let Some(ctx) = try_consume_context::<Context>() {
        actions::note(&ctx, line);
    }
}

fn first(date: NaiveDate) -> NaiveDate {
    date.with_day(1).unwrap_or(date)
}

/// "4,5" of minutes.
fn hours(minutes: impl Into<i64>) -> String {
    let tenths = (minutes.into() as f64 / 6.0).round() as i64;
    let sign = if tenths < 0 { "-" } else { "" };
    match (tenths.abs() / 10, tenths.abs() % 10) {
        (h, 0) => format!("{sign}{h}"),
        (h, d) => format!("{sign}{h},{d}"),
    }
}

const WEEKDAYS: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

fn weekday(date: NaiveDate) -> &'static str {
    WEEKDAYS[date.weekday().num_days_from_monday() as usize]
}

/// A task to be made, for a cell of the board when there is one.
fn new_task(person: Option<&str>, date: Option<NaiveDate>) -> Form {
    Form::Task(Task {
        person: person.map(Into::into),
        start: date,
        minutes: 120,
        ..Task::default()
    })
}

fn new_meeting(date: NaiveDate, hour: u32, people: Vec<String>) -> Form {
    let at = |h: u32| NaiveTime::from_hms_opt(h, 0, 0).unwrap_or_default();
    let hour = hour.min(22);
    Form::Meeting(Meeting {
        id: String::new(),
        title: String::new(),
        date,
        from: at(hour),
        to: at(hour + 1),
        people,
        note: String::new(),
    })
}

fn title(view: View, at: NaiveDate) -> String {
    if view == View::Month {
        return t("lc.month_of")
            .replace("{m}", &at.month().to_string())
            .replace("{y}", &at.year().to_string());
    }
    let w = week(at);
    let last = format!("{}/{}", calendar::short(w[6]), w[6].year());
    format!("{} – {last}", calendar::short(w[0]))
}

#[component]
pub fn CalendarPage() -> Element {
    let desk = use_context::<Desk>();
    let (view, at, way) = ((desk.view)(), (desk.at)(), (desk.way)());
    let mut find = desk.find;
    let mut pill = desk.pill;
    let mut over_pill = use_signal(|| false);
    // The line of now moves, and at midnight today is another day.
    let mut minute = use_signal(|| 0_u32);
    use_future(move || async move {
        let mut n = 0_u32;
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            n += 1;
            if n.is_multiple_of(60) {
                minute += 1;
            }
            if *pill.peek() > 0 && !*over_pill.peek() {
                pill -= 1;
            }
        }
    });
    let _ = minute();
    let start = move |_| {
        let mut moves = document::eval(MOTION);
        spawn(async move {
            while let Ok(v) = moves.recv::<Value>().await {
                if v["undo"] == Value::Bool(true) {
                    desk.undo();
                } else if let (Some(key), Some(place)) = (v["key"].as_str(), v["drop"].as_str()) {
                    desk.dropped(key, place);
                }
            }
        });
    };
    let state = desk.now.read();
    let c = match &*state {
        Ok(c) => c,
        Err(e) => {
            return rsx! {
                div { class: "lc", "data-role": "lc-broken", role: "alert",
                    h1 { {t("lc.broken")} }
                    p { class: "lc-e", {e.as_str()} }
                    p { class: "lc-m", {t("lc.broken_help")} }
                    div { button { r#type: "button", onclick: move |_| desk.refresh(), {t("lc.again")} } }
                }
            };
        }
    };
    let (words, bad) = desk.notice.read().clone();
    let now = today();
    let page = match view {
        View::Month => format!("{view:?} {}", first(at)),
        _ => format!("{view:?} {}", monday(at)),
    };
    let can_undo = !desk.steps.read().is_empty();
    let left = pill();
    rsx! {
        section {
            class: "lc-page",
            "data-role": "lc-page",
            onmounted: start,
            div { class: "lc",
                div { class: "lc-top",
                    div { class: "lc-seg", role: "group", "aria-label": t("lc.views"),
                        style: "--at:{View::ALL.iter().position(|v| v.0 == view).unwrap_or(0)}",
                        i { "aria-hidden": "true" }
                        for (v, name) in View::ALL {
                            button {
                                key: "{name}",
                                r#type: "button",
                                "aria-pressed": (v == view).to_string(),
                                onclick: move |_| desk.show(v),
                                {t(name)}
                            }
                        }
                    }
                    div { class: "lc-turn",
                        button { r#type: "button", "aria-label": t("lc.back"), onclick: move |_| desk.turn(false), "‹" }
                        button { r#type: "button", onclick: move |_| desk.go(today()), {t("lc.today")} }
                        button { r#type: "button", "aria-label": t("lc.on"), onclick: move |_| desk.turn(true), "›" }
                    }
                    h1 { "data-role": "lc-title", {title(view, at)} }
                    input {
                        class: "lc-find",
                        r#type: "search",
                        placeholder: t("lc.find"),
                        "aria-label": t("lc.find"),
                        value: find(),
                        oninput: move |e| find.set(e.value()),
                    }
                    button { r#type: "button", disabled: !can_undo, "data-role": "lc-undo", onclick: move |_| desk.undo(), {t("lc.undo")} }
                    button {
                        r#type: "button",
                        onclick: move |_| {
                            let (at, now) = (*desk.at.peek(), today());
                            let date = if monday(at) == monday(now) { now } else { monday(at) };
                            desk.open(new_meeting(date, 9, vec![]));
                        },
                        {t("lc.new_meeting")}
                    }
                    button { class: "lc-main", r#type: "button", "data-role": "lc-new", onclick: move |_| desk.open(new_task(None, None)), {t("lc.new_task")} }
                }
                p { class: if bad { "lc-said lc-e" } else { "lc-said" }, role: "status", "data-role": "lc-said", {words} }
                div { class: "lc-body",
                    div { class: "lc-box lc-sheet",
                        div { class: "lc-scroll", tabindex: "0", role: "region", "aria-label": t("nav.calendar"),
                            // Another week is another board: it slides in whole.
                            for page in [page] {
                                div { key: "{page}", class: format!("lc-board {}", way.class()), "data-board": "{page}",
                                    match view {
                                        View::Board => rsx! { views::Board { c: c.clone(), at, now, find: find() } },
                                        View::Meetings => rsx! { views::Meetings { c: c.clone(), at, now, find: find() } },
                                        View::Month => rsx! { views::Month { c: c.clone(), at, now } },
                                        View::Staff => rsx! { views::Staff { c: c.clone(), at, now, find: find() } },
                                    }
                                }
                            }
                        }
                    }
                    views::Side { c: c.clone(), at, now, find: find() }
                }
            }
            div { "data-air": "", "aria-hidden": "true" }
            button {
                class: if left > 0 { "lc-pill lc-up" } else { "lc-pill" },
                r#type: "button",
                "data-role": "lc-pill",
                tabindex: if left > 0 { "0" } else { "-1" },
                "aria-hidden": (left == 0).to_string(),
                style: "--left:{left}",
                onmouseenter: move |_| over_pill.set(true),
                onmouseleave: move |_| over_pill.set(false),
                onfocus: move |_| over_pill.set(true),
                onblur: move |_| over_pill.set(false),
                onclick: move |_| { over_pill.set(false); desk.undo() },
                span {
                    svg { view_box: "0 0 26 26", "aria-hidden": "true",
                        circle { cx: "13", cy: "13", r: "11" }
                        circle { cx: "13", cy: "13", r: "11" }
                    }
                    b { "{left}" }
                }
                {t("lc.undo")}
            }
            if let Some(form) = (desk.form)() {
                forms::Card { form, c: c.clone(), now }
            }
        }
    }
}

/// The class of a card that the search leaves out.
fn faded(find: &str, words: &str) -> &'static str {
    let find = find.trim().to_lowercase();
    if find.is_empty() || words.to_lowercase().contains(&find) {
        ""
    } else {
        " lc-fade"
    }
}

fn day_words(day: Day) -> &'static str {
    match day {
        Day::Work => t("lc.works"),
        Day::Half => t("lc.half"),
        Day::Off => t("lc.off"),
    }
}

#[cfg(test)]
mod tests;
