//! The work calendar (G28): who does what on which day, meetings, days off, and how many hours the
//! company has. One file, `calendar.json` in the data folder. The buttons of the page and the tools
//! of the assistant change it through the same [`Act`].

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use chrono::{Datelike, Days, NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};

use crate::store::write_atomic;

const VERSION: u32 = 1;
/// The row of the assistant: always there, no limit of hours, not counted for the company.
pub const AI: &str = "ai";
pub const AI_NAME: &str = "Trợ lý AI";
/// The most days one leave takes after its first.
pub const LEAVE: u64 = 60;
/// How far ahead the days of a task are looked for.
const AHEAD: usize = 400;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Todo,
    Doing,
    Check,
    Done,
}

impl Status {
    pub const ALL: [Self; 4] = [Self::Todo, Self::Doing, Self::Check, Self::Done];

    pub fn words(self) -> &'static str {
        match self {
            Self::Todo => "Chưa làm",
            Self::Doing => "Đang làm",
            Self::Check => "Chờ check",
            Self::Done => "Xong",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Day {
    Work,
    Half,
    Off,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub role: String,
    /// The first day this person no longer counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gone: Option<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub person: Option<String>,
    /// There whenever `person` is.
    pub start: Option<NaiveDate>,
    /// Working days it is spread over.
    pub days: u32,
    /// Of all its days together.
    pub minutes: u32,
    pub due: Option<NaiveDate>,
    pub status: Status,
    pub note: String,
}

impl Default for Task {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            person: None,
            start: None,
            days: 1,
            minutes: 60,
            due: None,
            status: Status::Todo,
            note: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meeting {
    pub id: String,
    pub title: String,
    pub date: NaiveDate,
    pub from: NaiveTime,
    pub to: NaiveTime,
    pub people: Vec<String>,
    #[serde(default)]
    pub note: String,
}

impl Meeting {
    pub fn minutes(&self) -> u32 {
        u32::try_from((self.to - self.from).num_minutes()).unwrap_or(0)
    }
}

/// A day nobody works: every year, or once when it has a year.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holiday {
    pub day: u32,
    pub month: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    #[serde(default)]
    pub name: String,
}

impl Holiday {
    /// Reads "1/1 Tết Dương lịch" or "6/2/2027 Tết".
    pub fn read(line: &str) -> Result<Self, String> {
        let bad = || {
            format!(
                "Ngày lễ \"{}\" phải viết như 1/1 hoặc 6/2/2027.",
                line.trim()
            )
        };
        let line_ = line.trim();
        let (date, name) = line_.split_once(char::is_whitespace).unwrap_or((line_, ""));
        let mut parts = date.split('/');
        let mut number = || parts.next().map(str::parse::<u32>);
        let (Some(Ok(day)), Some(Ok(month))) = (number(), number()) else {
            return Err(bad());
        };
        let year = match number() {
            None => None,
            Some(y) => Some(y.ok().and_then(|y| i32::try_from(y).ok()).ok_or_else(bad)?),
        };
        // 2028 has a 29 February.
        if parts.next().is_some()
            || NaiveDate::from_ymd_opt(year.unwrap_or(2028), month, day).is_none()
        {
            return Err(bad());
        }
        Ok(Self {
            day,
            month,
            year,
            name: name.trim().into(),
        })
    }

    /// As [`Holiday::read`] reads it.
    pub fn words(&self) -> String {
        let year = self.year.map_or(String::new(), |y| format!("/{y}"));
        let words = format!("{}/{}{year} {}", self.day, self.month, self.name);
        words.trim_end().into()
    }

    pub fn is(&self, date: NaiveDate) -> bool {
        (self.day, self.month) == (date.day(), date.month())
            && self.year.is_none_or(|y| y == date.year())
    }
}

/// When the company works.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hours {
    /// 1 is Monday, 7 is Sunday.
    pub weekdays: BTreeSet<u32>,
    /// Of one person in one whole day.
    pub minutes: u32,
    pub holidays: Vec<Holiday>,
}

impl Default for Hours {
    fn default() -> Self {
        Self {
            weekdays: (1..=6).collect(),
            minutes: 8 * 60,
            holidays: vec![Holiday {
                day: 1,
                month: 1,
                year: None,
                name: "Tết Dương lịch".into(),
            }],
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Calendar {
    pub version: u32,
    pub people: Vec<Person>,
    pub tasks: Vec<Task>,
    pub meetings: Vec<Meeting>,
    /// By person: the days that are not as the company's hours say.
    pub days: BTreeMap<String, BTreeMap<NaiveDate, Day>>,
    pub hours: Hours,
}

/// One thing done to the calendar. An empty id is a new one.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    SaveTask(Task),
    RemoveTask(String),
    /// To a person from a day on, or back among those nobody does.
    Assign {
        id: String,
        to: Option<(String, NaiveDate)>,
    },
    SaveMeeting(Meeting),
    RemoveMeeting(String),
    MoveMeeting {
        id: String,
        date: NaiveDate,
    },
    SetDays {
        person: String,
        from: NaiveDate,
        to: NaiveDate,
        day: Day,
    },
    SavePerson(Person),
    /// From `today` on the person no longer counts.
    RemovePerson {
        id: String,
        today: NaiveDate,
    },
    SetHours(Hours),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub capacity: u32,
    pub booked: u32,
    /// Who has hours that day, of `people`.
    pub working: usize,
    pub people: usize,
}

impl Totals {
    pub fn free(&self) -> i64 {
        i64::from(self.capacity) - i64::from(self.booked)
    }
}

/// Something to look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alert {
    /// A task that ends after its due day, or whose due day is over.
    Late(String),
    /// Nobody does it and it is due by tomorrow.
    DueSoon(String),
    TooMuch {
        person: String,
        date: NaiveDate,
    },
    MeetingOnDayOff {
        meeting: String,
        person: String,
    },
    MeetingClash {
        meeting: String,
        person: String,
    },
}

/// The tasks by person and day, found once for many cells: the place in `tasks` and the minutes.
#[derive(Debug, Default)]
pub struct Plan(HashMap<(String, NaiveDate), Vec<(usize, u32)>>);

impl Plan {
    pub fn of(&self, person: &str, date: NaiveDate) -> &[(usize, u32)] {
        let found = self.0.get(&(person.to_owned(), date));
        found.map_or(&[], Vec::as_slice)
    }
}

/// A change that was made.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub before: Calendar,
    pub after: Calendar,
    pub words: String,
}

/// "30/12".
pub fn short(date: NaiveDate) -> String {
    format!("{}/{}", date.day(), date.month())
}

pub fn monday(date: NaiveDate) -> NaiveDate {
    date - Days::new(u64::from(date.weekday().num_days_from_monday()))
}

pub fn week(date: NaiveDate) -> [NaiveDate; 7] {
    let first = monday(date);
    std::array::from_fn(|n| first + Days::new(n as u64))
}

impl Calendar {
    pub fn name<'a>(&'a self, id: &str) -> &'a str {
        if id == AI {
            return AI_NAME;
        }
        self.person(id).map_or("?", |p| p.name.as_str())
    }

    pub fn person(&self, id: &str) -> Option<&Person> {
        self.people.iter().find(|p| p.id == id)
    }

    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    pub fn meeting(&self, id: &str) -> Option<&Meeting> {
        self.meetings.iter().find(|m| m.id == id)
    }

    /// Who counts on `date`.
    pub fn present(&self, date: NaiveDate) -> Vec<&Person> {
        let here = |p: &&Person| p.gone.is_none_or(|g| date < g);
        self.people.iter().filter(here).collect()
    }

    pub fn holiday(&self, date: NaiveDate) -> Option<&str> {
        let found = self.hours.holidays.iter().find(|h| h.is(date));
        found.map(|h| h.name.as_str())
    }

    /// Whether nobody works that day unless told to.
    pub fn closed(&self, date: NaiveDate) -> bool {
        let weekday = date.weekday().number_from_monday();
        !self.hours.weekdays.contains(&weekday) || self.holiday(date).is_some()
    }

    pub fn day(&self, person: &str, date: NaiveDate) -> Day {
        if person == AI {
            return Day::Work;
        }
        if (self.person(person)).is_none_or(|p| p.gone.is_some_and(|g| date >= g)) {
            return Day::Off;
        }
        let own = self.days.get(person).and_then(|d| d.get(&date));
        own.copied().unwrap_or(if self.closed(date) {
            Day::Off
        } else {
            Day::Work
        })
    }

    pub fn capacity(&self, person: &str, date: NaiveDate) -> u32 {
        match self.day(person, date) {
            Day::Work => self.hours.minutes,
            Day::Half => self.hours.minutes / 2,
            Day::Off => 0,
        }
    }

    /// The days a task is done on; days off of its person are stepped over.
    pub fn days_of(&self, task: &Task) -> Vec<NaiveDate> {
        let (Some(person), Some(start)) = (&task.person, task.start) else {
            return Vec::new();
        };
        // Of someone who left, the days as they were planned.
        let gone = (self.person(person)).is_some_and(|p| p.gone.is_some());
        (start.iter_days().take(AHEAD))
            .filter(|d| self.day(person, *d) != Day::Off || gone && !self.closed(*d))
            .take(task.days as usize)
            .collect()
    }

    /// Where the tasks fall from `from` to `to`.
    pub fn plan(&self, from: NaiveDate, to: NaiveDate) -> Plan {
        let mut plan = Plan::default();
        for (i, task) in self.tasks.iter().enumerate() {
            let Some(person) = &task.person else { continue };
            if task.start.is_none_or(|s| s > to) {
                continue;
            }
            let days = self.days_of(task);
            let n = days.len() as u64;
            // The parts add up to the whole, whatever it divides by.
            let upto = |k: u64| u64::from(task.minutes) * k / n;
            for (k, date) in (0..).zip(days) {
                if (from..=to).contains(&date) {
                    let part = u32::try_from(upto(k + 1) - upto(k)).unwrap_or(u32::MAX);
                    let cell = plan.0.entry((person.clone(), date)).or_default();
                    cell.push((i, part));
                }
            }
        }
        plan
    }

    pub fn meetings_on(&self, person: Option<&str>, date: NaiveDate) -> Vec<&Meeting> {
        let mut found: Vec<&Meeting> = (self.meetings.iter())
            .filter(|m| m.date == date)
            .filter(|m| person.is_none_or(|p| m.people.iter().any(|x| x == p)))
            .collect();
        found.sort_by_key(|m| (m.from, m.to));
        found
    }

    pub fn booked_in(&self, plan: &Plan, person: &str, date: NaiveDate) -> u32 {
        let tasks: u32 = plan.of(person, date).iter().map(|t| t.1).sum();
        let meetings: u32 = (self.meetings_on(Some(person), date).iter())
            .map(|m| m.minutes())
            .sum();
        tasks + meetings
    }

    pub fn booked(&self, person: &str, date: NaiveDate) -> u32 {
        self.booked_in(&self.plan(date, date), person, date)
    }

    pub fn totals_in(&self, plan: &Plan, date: NaiveDate) -> Totals {
        let people = self.present(date);
        let capacity = people.iter().map(|p| self.capacity(&p.id, date));
        Totals {
            capacity: capacity.clone().sum(),
            booked: (people.iter())
                .map(|p| self.booked_in(plan, &p.id, date))
                .sum(),
            working: capacity.filter(|c| *c > 0).count(),
            people: people.len(),
        }
    }

    pub fn totals(&self, date: NaiveDate) -> Totals {
        self.totals_in(&self.plan(date, date), date)
    }

    /// Who is not there as on other days: off or half a day; on a closed day, who comes.
    pub fn unusual(&self, date: NaiveDate) -> Vec<(&Person, Day)> {
        let usual = if self.closed(date) {
            Day::Off
        } else {
            Day::Work
        };
        (self.present(date).into_iter())
            .map(|p| (p, self.day(&p.id, date)))
            .filter(|(_, d)| *d != usual)
            .collect()
    }

    /// The leave of a person in the next 60 days: from, to, and whether half or whole days.
    pub fn leave(&self, person: &str, today: NaiveDate) -> Vec<(NaiveDate, NaiveDate, Day)> {
        let mut all: Vec<(NaiveDate, NaiveDate, Day)> = Vec::new();
        let mut open = false;
        for date in today.iter_days().take(LEAVE as usize) {
            if self.closed(date) {
                continue;
            }
            let day = self.day(person, date);
            match all.last_mut() {
                Some(last) if open && last.2 == day => last.1 = date,
                _ if day != Day::Work => all.push((date, date, day)),
                _ => {}
            }
            open = day != Day::Work;
        }
        all
    }

    fn late(&self, task: &Task, today: NaiveDate) -> bool {
        let Some(due) = task.due.filter(|_| task.status != Status::Done) else {
            return false;
        };
        task.person.is_some()
            && (due < today || self.days_of(task).last().is_some_and(|last| *last > due))
    }

    pub fn is_late(&self, task: &Task, today: NaiveDate) -> bool {
        self.late(task, today)
    }

    /// Tasks of any day, and people and meetings of the week of `shown`.
    pub fn alerts(&self, today: NaiveDate, shown: NaiveDate) -> Vec<Alert> {
        let mut all = Vec::new();
        for task in &self.tasks {
            if self.late(task, today) {
                all.push(Alert::Late(task.id.clone()));
            } else if task.person.is_none()
                && task.status != Status::Done
                && task.due.is_some_and(|d| d <= today + Days::new(1))
            {
                all.push(Alert::DueSoon(task.id.clone()));
            }
        }
        let week = week(shown);
        let plan = self.plan(week[0], week[6]);
        for date in week {
            for person in self.present(date) {
                let (id, capacity) = (&person.id, self.capacity(&person.id, date));
                if capacity > 0 && self.booked_in(&plan, id, date) > capacity {
                    all.push(Alert::TooMuch {
                        person: id.clone(),
                        date,
                    });
                }
                let meetings = self.meetings_on(Some(id), date);
                for (i, m) in meetings.iter().enumerate() {
                    let (meeting, person) = (m.id.clone(), id.clone());
                    if capacity == 0 {
                        all.push(Alert::MeetingOnDayOff { meeting, person });
                    } else if meetings[..i].iter().any(|before| before.to > m.from) {
                        all.push(Alert::MeetingClash { meeting, person });
                    }
                }
            }
        }
        all
    }

    fn known(&self, person: &str) -> Result<(), String> {
        if person == AI || self.person(person).is_some_and(|p| p.gone.is_none()) {
            return Ok(());
        }
        Err("Người này không có trong lịch.".into())
    }

    /// Whether `person` can start something on `date`.
    fn can_start(&self, person: &str, date: NaiveDate) -> Result<(), String> {
        self.known(person)?;
        if self.day(person, date) == Day::Off {
            return Err(format!(
                "{} nghỉ ngày {}. Chọn ngày khác hoặc đổi ngày làm việc của người này.",
                self.name(person),
                short(date)
            ));
        }
        Ok(())
    }

    /// The calendar after `act`, and what was done in words. What cannot be is refused.
    pub fn apply(&self, act: &Act) -> Result<(Self, String), String> {
        let mut next = self.clone();
        next.version = VERSION;
        let words = next.act(act)?;
        Ok((next, words))
    }

    fn act(&mut self, act: &Act) -> Result<String, String> {
        match act {
            Act::SaveTask(task) => self.save_task(task),
            Act::RemoveTask(id) => {
                let i = place(self.tasks.iter().map(|t| &t.id), id, NO_TASK)?;
                Ok(format!("Đã xóa việc \"{}\".", self.tasks.remove(i).title))
            }
            Act::Assign { id, to } => {
                let i = place(self.tasks.iter().map(|t| &t.id), id, NO_TASK)?;
                if let Some((person, date)) = to {
                    self.can_start(person, *date)?;
                }
                let task = &mut self.tasks[i];
                (task.person, task.start) = to.clone().unzip();
                let title = &self.tasks[i].title;
                Ok(match to {
                    Some((p, d)) => format!(
                        "Đã giao \"{title}\" cho {}, bắt đầu {}.",
                        self.name(p),
                        short(*d)
                    ),
                    None => format!("\"{title}\" về lại danh sách chưa phân."),
                })
            }
            Act::SaveMeeting(meeting) => self.save_meeting(meeting),
            Act::RemoveMeeting(id) => {
                let i = place(self.meetings.iter().map(|m| &m.id), id, NO_MEETING)?;
                let title = self.meetings.remove(i).title;
                Ok(format!("Đã xóa lịch hẹn \"{title}\"."))
            }
            Act::MoveMeeting { id, date } => {
                let i = place(self.meetings.iter().map(|m| &m.id), id, NO_MEETING)?;
                let meeting = &mut self.meetings[i];
                meeting.date = *date;
                Ok(format!(
                    "Đã dời lịch hẹn \"{}\" sang {}.",
                    meeting.title,
                    short(*date)
                ))
            }
            Act::SetDays {
                person,
                from,
                to,
                day,
            } => self.set_days(person, *from, *to, *day),
            Act::SavePerson(person) => self.save_person(person),
            Act::RemovePerson { id, today } => self.remove_person(id, *today),
            Act::SetHours(hours) => {
                let day = 30..=24 * 60;
                if !day.contains(&hours.minutes) {
                    return Err("Số giờ một ngày phải từ 0,5 tới 24.".into());
                }
                if hours.weekdays.is_empty() || hours.weekdays.iter().any(|d| !(1..=7).contains(d))
                {
                    return Err("Chọn ít nhất một ngày làm trong tuần.".into());
                }
                self.hours = hours.clone();
                Ok("Đã đổi giờ làm của công ty.".into())
            }
        }
    }

    fn save_task(&mut self, task: &Task) -> Result<String, String> {
        let mut task = task.clone();
        task.title = task.title.trim().into();
        if task.title.is_empty() {
            return Err("Ghi tên việc.".into());
        }
        if !(1..=60).contains(&task.days) {
            return Err("Số ngày làm phải từ 1 tới 60.".into());
        }
        if !(1..=60_000).contains(&task.minutes) {
            return Err("Số giờ dự kiến phải lớn hơn 0 và không quá 1000.".into());
        }
        let i = if task.id.is_empty() {
            None
        } else {
            Some(place(self.tasks.iter().map(|t| &t.id), &task.id, NO_TASK)?)
        };
        let to = match (&task.person, task.start) {
            (Some(_), None) => return Err("Chọn ngày bắt đầu cho người làm.".into()),
            (Some(p), Some(d)) => Some((p.clone(), d)),
            (None, _) => None,
        };
        if to.is_none() {
            task.start = None;
        }
        if let Some((person, date)) = &to {
            let was = i.map(|i| (&self.tasks[i].person, self.tasks[i].start));
            if was != Some((&task.person, task.start)) {
                self.can_start(person, *date)?;
            }
        }
        let who = to.map_or(", chưa giao ai".into(), |(p, d)| {
            format!(", giao cho {} từ {}", self.name(&p), short(d))
        });
        let words = |did: &str, title: &str| format!("Đã {did} \"{title}\"{who}.");
        Ok(match i {
            Some(i) => {
                let words = words("lưu", &task.title);
                self.tasks[i] = task;
                words
            }
            None => {
                task.id = free_id("v", self.tasks.iter().map(|t| &t.id));
                let words = words("tạo", &task.title);
                self.tasks.push(task);
                words
            }
        })
    }

    fn save_meeting(&mut self, meeting: &Meeting) -> Result<String, String> {
        let mut meeting = meeting.clone();
        meeting.title = meeting.title.trim().into();
        if meeting.title.is_empty() {
            return Err("Ghi nội dung lịch hẹn.".into());
        }
        if meeting.to <= meeting.from {
            return Err("Giờ kết thúc phải sau giờ bắt đầu.".into());
        }
        if meeting.people.is_empty() {
            return Err("Chọn ít nhất một người tham gia.".into());
        }
        let old = if meeting.id.is_empty() {
            None
        } else {
            let ids = self.meetings.iter().map(|m| &m.id);
            Some(place(ids, &meeting.id, NO_MEETING)?)
        };
        for p in &meeting.people {
            // Someone who left stays in what was.
            let was = old.is_some_and(|i| self.meetings[i].people.contains(p));
            if p == AI || !was {
                self.known(p).and(if p == AI {
                    Err("Trợ lý AI không tham gia lịch hẹn.".into())
                } else {
                    Ok(())
                })?;
            }
        }
        let when = format!(
            "\"{}\" {} ngày {}",
            meeting.title,
            meeting.from.format("%H:%M"),
            short(meeting.date)
        );
        Ok(match old {
            Some(i) => {
                self.meetings[i] = meeting;
                format!("Đã sửa lịch hẹn {when}.")
            }
            None => {
                meeting.id = free_id("h", self.meetings.iter().map(|m| &m.id));
                self.meetings.push(meeting);
                format!("Đã tạo lịch hẹn {when}.")
            }
        })
    }

    fn set_days(
        &mut self,
        person: &str,
        from: NaiveDate,
        to: NaiveDate,
        day: Day,
    ) -> Result<String, String> {
        if person == AI {
            return Err("Trợ lý AI không có ngày nghỉ.".into());
        }
        self.known(person)?;
        if to < from {
            return Err("Ngày cuối phải từ ngày đầu trở đi.".into());
        }
        if to > from + Days::new(LEAVE) {
            return Err(format!("Mỗi lần báo tối đa {LEAVE} ngày."));
        }
        // A Sunday inside of a leave stays what it is; one named by itself is meant.
        let one = from == to;
        let dates: Vec<NaiveDate> = (from.iter_days().take_while(|d| *d <= to))
            .filter(|d| one || !self.closed(*d))
            .collect();
        if dates.is_empty() {
            return Err("Các ngày này vốn là ngày nghỉ.".into());
        }
        let moved = if day == Day::Off {
            let hit = |t: &&Task| {
                t.person.as_deref() == Some(person)
                    && self.days_of(t).iter().any(|d| dates.contains(d))
            };
            self.tasks.iter().filter(hit).count()
        } else {
            0
        };
        let closed: Vec<bool> = dates.iter().map(|d| self.closed(*d)).collect();
        let own = self.days.entry(person.into()).or_default();
        for (date, closed) in dates.into_iter().zip(closed) {
            let usual = if closed { Day::Off } else { Day::Work };
            if day == usual {
                own.remove(&date);
            } else {
                own.insert(date, day);
            }
        }
        if own.is_empty() {
            self.days.remove(person);
        }
        let what = match day {
            Day::Work => "đi làm",
            Day::Half => "nghỉ nửa ngày",
            Day::Off => "nghỉ",
        };
        let when = if one {
            short(from)
        } else {
            format!("{} đến {}", short(from), short(to))
        };
        let tasks = match moved {
            0 => String::new(),
            n => format!(" {n} việc chuyển sang ngày làm kế tiếp."),
        };
        Ok(format!("{} {what} {when}.{tasks}", self.name(person)))
    }

    fn save_person(&mut self, person: &Person) -> Result<String, String> {
        let mut person = person.clone();
        (person.name, person.role) = (person.name.trim().into(), person.role.trim().into());
        if person.name.is_empty() {
            return Err("Ghi tên nhân viên.".into());
        }
        // People are named to the assistant, so a name is one person.
        let name = person.name.to_lowercase();
        let taken =
            |p: &Person| p.id != person.id && p.gone.is_none() && p.name.to_lowercase() == name;
        if name == AI_NAME.to_lowercase() || self.people.iter().any(taken) {
            return Err(format!("Đã có người tên \"{}\".", person.name));
        }
        if person.id.is_empty() {
            person.id = free_id("p", self.people.iter().map(|p| &p.id));
            let words = format!("Đã thêm {} vào lịch.", person.name);
            self.people.push(person);
            return Ok(words);
        }
        let i = place(self.people.iter().map(|p| &p.id), &person.id, NO_PERSON)?;
        let words = format!("Đã sửa {}.", person.name);
        self.people[i] = person;
        Ok(words)
    }

    fn remove_person(&mut self, id: &str, today: NaiveDate) -> Result<String, String> {
        if id == AI {
            return Err("Trợ lý AI luôn có trong lịch.".into());
        }
        self.known(id)?;
        for task in &mut self.tasks {
            if task.person.as_deref() == Some(id) && task.status != Status::Done {
                (task.person, task.start) = (None, None);
            }
        }
        for m in self.meetings.iter_mut().filter(|m| m.date >= today) {
            m.people.retain(|p| p != id);
        }
        self.meetings.retain(|m| !m.people.is_empty());
        let i = place(self.people.iter().map(|p| &p.id), id, NO_PERSON)?;
        self.people[i].gone = Some(today);
        Ok(format!(
            "Đã bỏ {} khỏi lịch. Việc chưa xong về lại danh sách chưa phân.",
            self.people[i].name
        ))
    }

    pub fn load(data_dir: &Path) -> Result<Self, String> {
        let path = path(data_dir);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let calendar: Self = serde_json::from_slice(&bytes)
            .map_err(|e| format!("{} bị hỏng: {e}", path.display()))?;
        if calendar.version > VERSION {
            return Err("Lịch do bản AHW mới hơn ghi. Cập nhật AHW.".into());
        }
        Ok(calendar)
    }

    fn save(&self, data_dir: &Path) -> Result<(), String> {
        let path = path(data_dir);
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        (std::fs::create_dir_all(data_dir).and_then(|()| write_atomic(&path, &bytes)))
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

const NO_TASK: &str = "Việc này không còn trong lịch.";
const NO_MEETING: &str = "Lịch hẹn này không còn trong lịch.";
const NO_PERSON: &str = "Người này không có trong lịch.";

fn place<'a>(
    mut ids: impl Iterator<Item = &'a String>,
    id: &str,
    none: &str,
) -> Result<usize, String> {
    ids.position(|i| i == id).ok_or_else(|| none.to_owned())
}

/// One after the highest there is.
fn free_id<'a>(head: &str, ids: impl Iterator<Item = &'a String>) -> String {
    let highest = ids.filter_map(|i| i.strip_prefix(head)?.parse::<u64>().ok());
    format!("{head}{}", highest.max().unwrap_or(0) + 1)
}

pub fn path(data_dir: &Path) -> PathBuf {
    data_dir.join("calendar.json")
}

/// The page and chats may write at once.
static LOCK: Mutex<()> = Mutex::new(());

/// Does `act` to the calendar on disk.
pub fn change(data_dir: &Path, act: &Act) -> Result<Step, String> {
    let _one = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let before = Calendar::load(data_dir)?;
    let (after, words) = before.apply(act)?;
    after.save(data_dir)?;
    Ok(Step {
        before,
        after,
        words,
    })
}

/// Takes `step` back, unless the calendar changed after it.
pub fn put_back(data_dir: &Path, step: &Step) -> Result<(), String> {
    let _one = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    if Calendar::load(data_dir)? != step.after {
        return Err("Lịch đã được sửa tiếp ở nơi khác nên không hoàn tác được.".into());
    }
    step.before.save(data_dir)
}
