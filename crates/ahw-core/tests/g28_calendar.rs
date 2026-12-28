//! G28: the work calendar. Counts, rules, the file, and the tools of the assistant.

use std::fs;
use std::path::Path;

use ahw_core::actions::{ActionLog, Actor, Filter};
use ahw_core::assistant::Level;
use ahw_core::assistant::app::{Item, UiAsk};
use ahw_core::assistant::tools::Tools;
use ahw_core::calendar::{
    self, AI, Act, Alert, Calendar, Day, Holiday, Hours, Meeting, Person, Status, Task,
};
use chrono::{NaiveDate, NaiveTime};
use serde_json::{Value, json};

use crate::tool_rig::{ToolRig, rig};

/// 28/12/2026 is a Monday; 1/1 of the next year, the Friday, is a holiday.
fn day(n: i64) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 28).unwrap() + chrono::Duration::days(n)
}

fn at(h: u32, m: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, 0).unwrap()
}

fn person(id: &str, name: &str) -> Person {
    Person {
        id: id.into(),
        name: name.into(),
        role: "Triển khai".into(),
        gone: None,
    }
}

fn task(id: &str, who: Option<(&str, i64)>, hours: u32) -> Task {
    Task {
        id: id.into(),
        title: format!("Việc {id}"),
        person: who.map(|w| w.0.into()),
        start: who.map(|w| day(w.1)),
        days: 1,
        minutes: hours * 60,
        ..Task::default()
    }
}

fn meeting(id: &str, who: &[&str], n: i64, from: (u32, u32), to: (u32, u32)) -> Meeting {
    Meeting {
        id: id.into(),
        title: format!("Hẹn {id}"),
        date: day(n),
        from: at(from.0, from.1),
        to: at(to.0, to.1),
        people: who.iter().map(|w| (*w).into()).collect(),
        note: String::new(),
    }
}

fn four() -> Calendar {
    Calendar {
        people: vec![
            person("p1", "An"),
            person("p2", "Bình"),
            person("p3", "Chi"),
            person("p4", "Dũng"),
        ],
        ..Calendar::default()
    }
}

fn done(c: &Calendar, act: Act) -> Calendar {
    c.apply(&act).unwrap().0
}

fn off(who: &str, from: i64, to: i64, day_kind: Day) -> Act {
    Act::SetDays {
        person: who.into(),
        from: day(from),
        to: day(to),
        day: day_kind,
    }
}

#[test]
fn g28_11_the_company_has_eight_hours_for_each_person_who_works() {
    let c = four();
    assert_eq!(c.totals(day(0)).capacity, 32 * 60);
    assert_eq!((c.totals(day(0)).working, c.totals(day(0)).people), (4, 4));
    let c = done(&c, off("p2", 0, 0, Day::Off));
    assert_eq!(c.totals(day(0)).capacity, 24 * 60);
    let c = done(&c, off("p3", 0, 0, Day::Half));
    let t = c.totals(day(0));
    assert_eq!((t.capacity, t.working), (20 * 60, 3));
    assert_eq!(c.totals(day(1)).capacity, 32 * 60);
}

#[test]
fn g28_7_saturday_is_worked_and_sunday_and_holidays_are_not() {
    let c = four();
    assert_eq!(c.day("p1", day(5)), Day::Work);
    assert_eq!(c.day("p1", day(6)), Day::Off);
    assert_eq!(c.day("p1", day(4)), Day::Off);
    assert_eq!(c.holiday(day(4)), Some("Tết Dương lịch"));
    // One person comes in on a Sunday.
    let c = done(&c, off("p1", 6, 6, Day::Work));
    assert_eq!(c.totals(day(6)).capacity, 8 * 60);
    let hours = Hours {
        weekdays: [1, 2, 3, 4, 5].into(),
        minutes: 450,
        holidays: vec![Holiday::read("30/12/2026 Nghỉ công ty").unwrap()],
    };
    let c = done(&c, Act::SetHours(hours));
    assert_eq!(c.capacity("p1", day(0)), 450);
    assert_eq!(c.day("p1", day(5)), Day::Off);
    assert_eq!(c.day("p1", day(2)), Day::Off);
    assert_eq!(c.day("p1", day(4)), Day::Work);
}

#[test]
fn g28_7_a_holiday_reads_as_it_is_written() {
    let every = Holiday::read(" 1/1  Tết Dương lịch ").unwrap();
    assert_eq!(every.words(), "1/1 Tết Dương lịch");
    assert!(every.is(day(4)) && !every.is(day(3)));
    let once = Holiday::read("6/2/2027 Tết").unwrap();
    assert_eq!(once.words(), "6/2/2027 Tết");
    assert!(!once.is(NaiveDate::from_ymd_opt(2028, 2, 6).unwrap()));
    assert!(Holiday::read("29/2").is_ok());
    for bad in ["", "Tết", "32/1", "30/2 x", "1", "1/13"] {
        assert!(Holiday::read(bad).is_err(), "{bad}");
    }
}

#[test]
fn g28_8_booked_hours_are_tasks_and_meetings() {
    let mut c = four();
    c.tasks = vec![task("v1", Some(("p1", 0)), 5), task("v2", None, 4)];
    c.meetings = vec![meeting("h1", &["p1", "p2"], 0, (8, 30), (9, 0))];
    assert_eq!(c.booked("p1", day(0)), 330);
    assert_eq!(c.booked("p2", day(0)), 30);
    let t = c.totals(day(0));
    assert_eq!((t.booked, t.free()), (360, 32 * 60 - 360));
}

#[test]
fn g28_9_a_long_task_is_split_and_steps_over_days_off() {
    let mut c = four();
    c.tasks = vec![Task {
        days: 2,
        ..task("v1", Some(("p2", 1)), 12)
    }];
    let c = done(&c, off("p2", 2, 2, Day::Off));
    assert_eq!(c.days_of(&c.tasks[0]), [day(1), day(3)]);
    assert_eq!(c.booked("p2", day(1)), 360);
    assert_eq!(c.booked("p2", day(2)), 0);
    assert_eq!(c.booked("p2", day(3)), 360);
    // No minute is lost when it does not divide.
    let mut c = four();
    c.tasks = vec![Task {
        days: 3,
        minutes: 100,
        ..task("v1", Some(("p1", 0)), 0)
    }];
    let sum: u32 = (0..4).map(|n| c.booked("p1", day(n))).sum();
    assert_eq!(sum, 100);
}

#[test]
fn g28_13_people_and_company_add_up_every_day_and_all_week() {
    let mut c = four();
    c.tasks = vec![
        Task {
            days: 4,
            minutes: 1000,
            ..task("v1", Some(("p1", 0)), 0)
        },
        task("v2", Some(("p2", 1)), 9),
    ];
    c.meetings = vec![meeting("h1", &["p1", "p3"], 2, (13, 10), (14, 55))];
    let c = done(&c, off("p3", 3, 3, Day::Half));
    let ids = ["p1", "p2", "p3", "p4"];
    for n in 0..7 {
        let t = c.totals(day(n));
        let capacity: u32 = ids.iter().map(|p| c.capacity(p, day(n))).sum();
        let booked: u32 = ids.iter().map(|p| c.booked(p, day(n))).sum();
        assert_eq!((t.capacity, t.booked), (capacity, booked), "{n}");
        assert_eq!(t.free(), i64::from(capacity) - i64::from(booked));
    }
}

#[test]
fn g28_5_the_ai_row_is_there_has_no_limit_and_does_not_count() {
    let c = Calendar {
        tasks: vec![task("v1", Some((AI, 6)), 20)],
        ..Calendar::default()
    };
    assert_eq!(c.days_of(&c.tasks[0]), [day(6)]);
    assert_eq!(c.totals(day(6)).booked, 0);
    assert!(c.alerts(day(0), day(0)).is_empty());
    let with_ai = meeting("", &[AI], 0, (9, 0), (10, 0));
    assert!(c.apply(&Act::SaveMeeting(with_ai)).is_err());
    let remove = Act::RemovePerson {
        id: AI.into(),
        today: day(0),
    };
    assert!(c.apply(&remove).is_err());
    assert!(c.apply(&off(AI, 0, 0, Day::Off)).is_err());
}

#[test]
fn g28_17_a_task_does_not_go_to_someone_who_is_off() {
    let mut c = four();
    c.tasks = vec![task("v1", None, 4), task("v2", Some(("p2", 2)), 1)];
    let c = done(&c, off("p2", 2, 2, Day::Off));
    let give = |n| Act::Assign {
        id: "v1".into(),
        to: Some(("p2".into(), day(n))),
    };
    let e = c.apply(&give(2)).unwrap_err();
    assert!(e.contains("Bình") && e.contains("30/12"), "{e}");
    let (c, words) = c.apply(&give(3)).unwrap();
    assert!(words.contains("Bình") && words.contains("31/12"), "{words}");
    assert_eq!(c.tasks[0].start, Some(day(3)));
    let back = Act::Assign {
        id: "v1".into(),
        to: None,
    };
    let c = done(&c, back);
    assert_eq!((&c.tasks[0].person, c.tasks[0].start), (&None, None));
    // Its start became a day off later: the title can still be changed, the day not kept anew.
    let renamed = Task {
        title: "Tên mới".into(),
        ..c.tasks[1].clone()
    };
    assert!(c.apply(&Act::SaveTask(renamed)).is_ok());
    let moved = Task {
        person: Some("p2".into()),
        start: Some(day(2)),
        ..c.tasks[0].clone()
    };
    assert!(c.apply(&Act::SaveTask(moved)).is_err());
}

#[test]
fn g28_26_leave_moves_tasks_to_the_next_working_day_and_leaves_meetings() {
    let mut c = four();
    c.tasks = vec![
        task("v1", Some(("p1", 1)), 2),
        task("v2", Some(("p1", 2)), 2),
        task("v3", Some(("p1", 5)), 2),
    ];
    c.meetings = vec![meeting("h1", &["p1"], 2, (9, 0), (10, 0))];
    let (c, words) = c.apply(&off("p1", 1, 3, Day::Off)).unwrap();
    assert!(words.contains("2 việc"), "{words}");
    // Friday is a holiday, so it is Saturday.
    assert_eq!(c.days_of(&c.tasks[0]), [day(5)]);
    assert_eq!(c.days_of(&c.tasks[1]), [day(5)]);
    assert_eq!(c.meetings[0].date, day(2));
    let alerts = c.alerts(day(0), day(0));
    assert!(alerts.contains(&Alert::MeetingOnDayOff {
        meeting: "h1".into(),
        person: "p1".into()
    }));
    assert_eq!(c.leave("p1", day(0)), [(day(1), day(3), Day::Off)]);
    // Back at work.
    let c = done(&c, off("p1", 1, 3, Day::Work));
    assert!(c.leave("p1", day(0)).is_empty());
    assert_eq!(c.days_of(&c.tasks[0]), [day(1)]);
}

#[test]
fn g28_25_leave_skips_days_off_and_has_a_limit() {
    let c = four();
    let c = done(&c, off("p1", 3, 7, Day::Off));
    // Sunday was off already, and Monday follows Saturday without a gap.
    assert_eq!(c.leave("p1", day(0)), [(day(3), day(7), Day::Off)]);
    let c = done(&c, off("p1", 3, 7, Day::Work));
    assert_eq!(c.day("p1", day(6)), Day::Off, "a Sunday stays one");
    assert!(c.apply(&off("p1", 2, 1, Day::Off)).is_err());
    assert!(c.apply(&off("p1", 0, 61, Day::Off)).is_err());
    assert!(c.apply(&off("p1", 0, 60, Day::Off)).is_ok());
    assert!(c.apply(&off("p9", 0, 0, Day::Off)).is_err());
}

#[test]
fn g28_28_a_person_who_leaves_keeps_what_is_done() {
    let mut c = four();
    c.tasks = vec![
        Task {
            status: Status::Done,
            ..task("v1", Some(("p1", -7)), 3)
        },
        task("v2", Some(("p1", 0)), 3),
    ];
    c.meetings = vec![
        meeting("h1", &["p1", "p2"], -7, (9, 0), (10, 0)),
        meeting("h2", &["p1", "p2"], 1, (9, 0), (10, 0)),
        meeting("h3", &["p1"], 1, (9, 0), (10, 0)),
    ];
    let leave = Act::RemovePerson {
        id: "p1".into(),
        today: day(0),
    };
    let c = done(&c, leave);
    assert_eq!(c.tasks[0].person.as_deref(), Some("p1"));
    assert_eq!((&c.tasks[1].person, c.tasks[1].start), (&None, None));
    let who: Vec<_> = (c.meetings.iter())
        .map(|m| (m.id.as_str(), m.people.len()))
        .collect();
    assert_eq!(who, [("h1", 2), ("h2", 1)]);
    assert_eq!(c.totals(day(-7)).capacity, 32 * 60);
    assert_eq!(c.totals(day(0)).capacity, 24 * 60);
    assert_eq!(c.present(day(0)).len(), 3);
    assert_eq!(c.present(day(-7)).len(), 4);
    let to = Act::Assign {
        id: "v2".into(),
        to: Some(("p1".into(), day(1))),
    };
    assert!(c.apply(&to).is_err());
    // The name is free again.
    assert!(c.apply(&Act::SavePerson(person("", "an"))).is_ok());
}

#[test]
fn g28_29_each_kind_of_alert_shows_once() {
    let mut c = four();
    c.tasks = vec![
        // Done after its due day.
        Task {
            due: Some(day(1)),
            days: 2,
            ..task("late", Some(("p1", 1)), 4)
        },
        // Its due day is over.
        Task {
            due: Some(day(-1)),
            ..task("over", Some(("p1", -3)), 1)
        },
        Task {
            due: Some(day(-1)),
            status: Status::Done,
            ..task("done", Some(("p1", -3)), 1)
        },
        Task {
            due: Some(day(1)),
            ..task("soon", None, 1)
        },
        Task {
            due: Some(day(2)),
            ..task("later", None, 1)
        },
        task("much", Some(("p2", 3)), 9),
    ];
    c.meetings = vec![
        meeting("a", &["p3"], 1, (9, 0), (10, 0)),
        meeting("b", &["p3", "p4"], 1, (9, 30), (10, 30)),
        meeting("c", &["p4"], 1, (10, 30), (11, 0)),
        meeting("sun", &["p4"], 6, (9, 0), (10, 0)),
    ];
    let has = c.alerts(day(0), day(0));
    let want = [
        Alert::Late("late".into()),
        Alert::Late("over".into()),
        Alert::DueSoon("soon".into()),
        Alert::TooMuch {
            person: "p2".into(),
            date: day(3),
        },
        Alert::MeetingClash {
            meeting: "b".into(),
            person: "p3".into(),
        },
        Alert::MeetingOnDayOff {
            meeting: "sun".into(),
            person: "p4".into(),
        },
    ];
    for a in &want {
        assert_eq!(
            has.iter().filter(|h| *h == a).count(),
            1,
            "{a:?} in {has:?}"
        );
    }
    assert_eq!(has.len(), want.len(), "{has:?}");
}

#[test]
fn g28_what_cannot_be_is_refused_in_words() {
    let c = four();
    let refused = |act: Act| c.apply(&act).unwrap_err();
    refused(Act::SaveTask(Task {
        title: "  ".into(),
        ..task("", None, 1)
    }));
    refused(Act::SaveTask(Task {
        days: 0,
        ..task("", None, 1)
    }));
    refused(Act::SaveTask(Task {
        person: Some("p1".into()),
        start: None,
        ..task("", None, 1)
    }));
    refused(Act::SaveTask(task("", Some(("p9", 0)), 1)));
    refused(Act::SaveTask(task("not-there", None, 1)));
    refused(Act::RemoveTask("v9".into()));
    refused(Act::SaveMeeting(meeting("", &["p1"], 0, (10, 0), (10, 0))));
    refused(Act::SaveMeeting(meeting("", &[], 0, (9, 0), (10, 0))));
    refused(Act::SaveMeeting(meeting("", &["p9"], 0, (9, 0), (10, 0))));
    refused(Act::SavePerson(person("", " ")));
    let same = refused(Act::SavePerson(person("", "bình")));
    assert!(same.contains("bình"), "{same}");
    refused(Act::SetHours(Hours {
        minutes: 0,
        ..Hours::default()
    }));
    refused(Act::SetHours(Hours {
        weekdays: [8].into(),
        ..Hours::default()
    }));
}

#[test]
fn g28_new_things_get_ids_of_their_own() {
    let c = done(&four(), Act::SaveTask(task("", None, 1)));
    let c = done(&c, Act::SaveTask(task("", Some(("p1", 0)), 1)));
    let c = done(&c, Act::SavePerson(person("", "Hoa")));
    let c = done(
        &c,
        Act::SaveMeeting(meeting("", &["p1"], 0, (9, 0), (10, 0))),
    );
    assert_ne!(c.tasks[0].id, c.tasks[1].id);
    assert!(c.tasks.iter().all(|t| !t.id.is_empty()));
    assert!(!c.people[4].id.is_empty() && !c.meetings[0].id.is_empty());
    let first = c.tasks[0].id.clone();
    let c = done(&c, Act::RemoveTask(first));
    let c = done(&c, Act::SaveTask(task("", None, 1)));
    assert_ne!(c.tasks[0].id, c.tasks[1].id);
}

#[test]
fn g28_3_the_calendar_is_there_after_a_restart_and_a_step_goes_back() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    assert_eq!(Calendar::load(data).unwrap(), Calendar::default());
    calendar::change(data, &Act::SavePerson(person("", "An"))).unwrap();
    let step = calendar::change(data, &Act::SaveTask(task("", None, 2))).unwrap();
    let now = Calendar::load(data).unwrap();
    assert_eq!(now, step.after);
    assert_eq!((now.people.len(), now.tasks.len()), (1, 1));
    calendar::put_back(data, &step).unwrap();
    assert_eq!(Calendar::load(data).unwrap(), step.before);
    // It changed since: nothing is written over.
    let step = calendar::change(data, &Act::SaveTask(task("", None, 2))).unwrap();
    calendar::change(data, &Act::SavePerson(person("", "Bình"))).unwrap();
    let before = Calendar::load(data).unwrap();
    assert!(calendar::put_back(data, &step).is_err());
    assert_eq!(Calendar::load(data).unwrap(), before);
    // A refused act writes nothing.
    assert!(calendar::change(data, &Act::RemoveTask("no".into())).is_err());
    assert_eq!(Calendar::load(data).unwrap(), before);
}

#[test]
fn g28_48_a_broken_file_is_said_and_left_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let file = calendar::path(data);
    // What a cut-off write leaves does not matter.
    calendar::change(data, &Act::SavePerson(person("", "An"))).unwrap();
    fs::write(file.with_extension("json.tmp"), "{\"peo").unwrap();
    assert_eq!(Calendar::load(data).unwrap().people.len(), 1);
    fs::write(&file, "{\"people\": [").unwrap();
    let e = Calendar::load(data).unwrap_err();
    assert!(e.contains("calendar.json"), "{e}");
    assert!(calendar::change(data, &Act::SavePerson(person("", "Bình"))).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "{\"people\": [");
    fs::write(&file, "{\"version\": 999}").unwrap();
    assert!(Calendar::load(data).unwrap_err().contains("mới hơn"));
}

#[test]
fn g28_30_threads_that_write_at_once_lose_nothing() {
    let dir = tempfile::tempdir().unwrap();
    std::thread::scope(|s| {
        for n in 0..8 {
            let data = dir.path();
            s.spawn(move || {
                let act = Act::SavePerson(person("", &format!("Người {n}")));
                calendar::change(data, &act).unwrap();
            });
        }
    });
    assert_eq!(Calendar::load(dir.path()).unwrap().people.len(), 8);
}

// The assistant (spec 7).

fn setup() -> (ToolRig, Tools) {
    let r = rig();
    let t = r.app_tools();
    for name in ["An", "Bình"] {
        call(&t, "calendar_people", json!({ "op": "save", "name": name }));
    }
    (r, t)
}

fn call(t: &Tools, name: &str, args: Value) -> Value {
    t.call(name, &args)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn stored(data: &Path) -> Calendar {
    Calendar::load(data).unwrap()
}

#[test]
fn g28_7_the_assistant_plans_the_week_and_takes_it_back() {
    let (r, t) = setup();
    let data = r.dir.path();
    let made = call(
        &t,
        "calendar_task",
        json!({ "op": "save", "title": "Vẽ lại tấm chắn", "hours": 4.5, "person": "an",
                "date": "2026-12-28", "due": "2026-12-29" }),
    );
    let id = made["id"].as_str().unwrap().to_owned();
    let c = stored(data);
    assert_eq!(c.tasks[0].minutes, 270);
    assert_eq!(c.tasks[0].due, Some(day(1)));
    // Only what is given changes.
    call(
        &t,
        "calendar_task",
        json!({ "op": "save", "id": id, "status": "doing" }),
    );
    let c = stored(data);
    assert_eq!(
        (c.tasks[0].status, c.tasks[0].minutes),
        (Status::Doing, 270)
    );

    let gone = call(
        &t,
        "calendar_day_off",
        json!({ "person": "An", "from": "2026-12-30", "kind": "off" }),
    );
    let seen = call(&t, "calendar_get", json!({ "date": "2026-12-30" }));
    let days = seen["days"].as_array().unwrap();
    assert_eq!(days.len(), 7);
    assert_eq!(days[2]["date"], "2026-12-30");
    assert_eq!(days[2]["hours"], 8.0);
    assert_eq!(days[2]["off"], json!(["An"]));
    assert_eq!(days[0]["free"], 11.5);
    assert_eq!(seen["tasks"][0]["person"], "An");

    let undone = call(&t, "undo_change", json!({ "id": gone["undo_id"] }));
    assert!(undone["undone"].as_str().unwrap().contains("An"));
    assert_eq!(stored(data).day("p1", day(2)), Day::Work);
    let asks = r.host.asks.lock().unwrap();
    let told = |a: &UiAsk| matches!(a, UiAsk::Changed(Item::Calendar(_)));
    assert!(asks.iter().filter(|a| told(a)).count() >= 3);
}

#[test]
fn g28_7_every_calendar_tool_works_and_says_why_not() {
    let (r, t) = setup();
    let data = r.dir.path();
    let m = call(
        &t,
        "calendar_meeting",
        json!({ "op": "save", "title": "Họp", "date": "2026-12-28", "from": "08:30",
                "to": "09:00", "people": ["An", "Bình"] }),
    );
    call(
        &t,
        "calendar_meeting",
        json!({ "op": "save", "id": m["id"], "date": "2026-12-29" }),
    );
    let c = stored(data);
    assert_eq!(
        (c.meetings[0].date, c.meetings[0].from),
        (day(1), at(8, 30))
    );
    call(
        &t,
        "calendar_meeting",
        json!({ "op": "remove", "id": m["id"] }),
    );
    assert!(stored(data).meetings.is_empty());

    call(
        &t,
        "calendar_hours",
        json!({ "op": "set", "weekdays": [2, 3, 4, 5, 6], "hours": 7.5, "holidays": ["1/1 Tết"] }),
    );
    let c = stored(data);
    assert_eq!(c.capacity("p1", day(0)), 450);
    assert_eq!(c.day("p1", day(5)), Day::Off);
    assert_eq!(
        call(&t, "calendar_hours", json!({ "op": "get" }))["hours"],
        7.5
    );

    let v = call(
        &t,
        "calendar_task",
        json!({ "op": "save", "title": "Việc", "hours": 1 }),
    );
    call(
        &t,
        "calendar_task",
        json!({ "op": "save", "id": v["id"], "person": "Trợ lý AI", "date": "2026-12-28" }),
    );
    assert_eq!(stored(data).tasks[0].person.as_deref(), Some(AI));
    call(
        &t,
        "calendar_task",
        json!({ "op": "save", "id": v["id"], "person": "" }),
    );
    assert_eq!(stored(data).tasks[0].person, None);
    call(
        &t,
        "calendar_task",
        json!({ "op": "remove", "id": v["id"] }),
    );
    call(
        &t,
        "calendar_people",
        json!({ "op": "remove", "name": "Bình" }),
    );
    let now = chrono::Local::now().date_naive();
    assert_eq!(stored(data).present(now).len(), 1);

    for (tool, args) in [
        (
            "calendar_task",
            json!({ "op": "save", "title": "x", "hours": 1, "person": "Hoa", "date": "2026-12-28" }),
        ),
        (
            "calendar_task",
            json!({ "op": "save", "title": "x", "hours": 1, "person": "An" }),
        ),
        (
            "calendar_task",
            json!({ "op": "save", "title": "x", "hours": 1, "due": "29/12" }),
        ),
        ("calendar_task", json!({ "op": "burn" })),
        (
            "calendar_day_off",
            json!({ "person": "An", "from": "2026-12-30", "kind": "sick" }),
        ),
        ("calendar_people", json!({ "op": "save", "name": "AN" })),
    ] {
        let before = stored(data);
        assert!(t.call(tool, &args).is_err(), "{tool} {args}");
        assert_eq!(stored(data), before);
    }
}

#[test]
fn g28_45_nothing_is_written_over_what_the_user_is_changing() {
    let (r, t) = setup();
    let v = call(
        &t,
        "calendar_task",
        json!({ "op": "save", "title": "Việc", "hours": 1 }),
    );
    *r.host.editing.lock().unwrap() = true;
    let before = stored(r.dir.path());
    let args = json!({ "op": "save", "id": v["id"], "title": "Khác" });
    assert!(t.call("calendar_task", &args).is_err());
    assert_eq!(stored(r.dir.path()), before);
}

#[test]
fn g28_7_the_calendar_tools_do_not_ask_and_are_logged() {
    let (r, t) = setup();
    let args = json!({ "op": "remove", "id": "v1" });
    assert_eq!(t.level("calendar_task", &args), Ok(Level::Undoable));
    assert_eq!(t.level("calendar_get", &json!({})), Ok(Level::Read));
    let look = json!({ "op": "get" });
    assert_eq!(t.level("calendar_hours", &look), Ok(Level::Read));
    let log = ActionLog::open(r.dir.path());
    let lines = log.read(&Filter::default());
    let mine =
        |a: &&ahw_core::actions::Action| a.by == Actor::Assistant && a.command == "calendar_people";
    assert_eq!(lines.iter().filter(mine).count(), 2);
}

/// What the test below starts and kills: it writes again and again.
#[test]
fn g28_writer() {
    let Some(data) = std::env::var_os("G28_WRITE_TO") else {
        return;
    };
    let data = Path::new(&data);
    // Ends by itself if nobody kills it.
    let since = std::time::Instant::now();
    for n in (0..).take_while(|_| since.elapsed().as_secs() < 20) {
        // A name of its own in each round.
        let name = format!("{} {n} {}", std::process::id(), "x".repeat(2000));
        calendar::change(data, &Act::SavePerson(person("", &name))).unwrap();
        fs::write(data.join("written"), n.to_string()).unwrap();
    }
}

#[test]
fn g28_9_a_kill_in_the_middle_of_a_write_leaves_a_calendar_that_opens() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let mut before = 0;
    for round in 0..20_u64 {
        let _ = fs::remove_file(data.join("written"));
        let mut writer = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "g28_calendar::g28_writer"])
            .env("G28_WRITE_TO", data)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let since = std::time::Instant::now();
        while !data.join("written").exists() {
            assert!(since.elapsed().as_secs() < 30, "the writer does not write");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        std::thread::sleep(std::time::Duration::from_millis(5 + round * 3));
        writer.kill().unwrap();
        writer.wait().unwrap();
        let said: usize = (fs::read_to_string(data.join("written")).ok())
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let now = stored(data).people.len();
        // Everything that was said to be written is there.
        assert!(now > before + said, "{now} after {before} and {said}");
        before = now;
    }
}
