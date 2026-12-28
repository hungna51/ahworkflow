use ahw_core::calendar::{AI, Status};

use super::*;
use crate::a11y::assert_controls_named;

fn day(n: i64) -> NaiveDate {
    monday(today()) + chrono::Duration::days(n)
}

/// Four people, one off on the third day, and a task of each kind.
fn sample() -> Calendar {
    let person = |id: &str, name: &str| Person {
        id: id.into(),
        name: name.into(),
        role: "Triển khai".into(),
        gone: None,
    };
    let task = |id: &str, title: &str, who: Option<(&str, i64)>, hours: u32| Task {
        id: id.into(),
        title: title.into(),
        person: who.map(|w| w.0.into()),
        start: who.map(|w| day(w.1)),
        minutes: hours * 60,
        ..Task::default()
    };
    let mut c = Calendar {
        people: vec![
            person("p1", "An"),
            person("p2", "Bình"),
            person("p3", "Chi"),
            person("p4", "Dũng"),
        ],
        tasks: vec![
            Task {
                status: Status::Doing,
                ..task("v1", "Vẽ lại <tấm>", Some(("p1", 0)), 5)
            },
            Task {
                days: 2,
                ..task("v2", "Cắt laser", Some(("p2", 0)), 12)
            },
            task("v3", "Gom tài liệu", Some((AI, 1)), 1),
            task("v4", "Thử khuôn", None, 4),
        ],
        ..Calendar::default()
    };
    // The week of today may hold a holiday.
    c.hours.holidays.clear();
    c.meetings = vec![Meeting {
        id: "h1".into(),
        title: "Họp giao việc".into(),
        date: day(0),
        from: NaiveTime::from_hms_opt(8, 30, 0).unwrap(),
        to: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
        people: vec!["p1".into(), "p2".into()],
        note: String::new(),
    }];
    let leave = Act::SetDays {
        person: "p2".into(),
        from: day(2),
        to: day(2),
        day: Day::Off,
    };
    c.apply(&leave).unwrap().0
}

fn stored(c: &Calendar) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let file = calendar::path(dir.path());
    std::fs::write(file, serde_json::to_vec(c).unwrap()).unwrap();
    dir
}

#[component]
fn Shown(dir: PathBuf, view: View, form: Option<Form>) -> Element {
    let desk = use_calendar(|| dir);
    use_hook(|| {
        let (mut v, mut f) = (desk.view, desk.form);
        v.set(view);
        f.set(form);
    });
    rsx! { CalendarPage {} }
}

fn html(c: &Calendar, view: View, form: Option<Form>) -> String {
    let dir = stored(c);
    let props = ShownProps {
        dir: dir.path().into(),
        view,
        form,
    };
    let mut dom = VirtualDom::new_with_props(Shown, props);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn g28_14_the_board_shows_hours_tasks_and_who_is_off() {
    let h = html(&sample(), View::Board, None);
    for words in [
        "12/32 h",
        "5,5/8 h",
        "6,5/8 h",
        "0/8 h",
        "Cắt laser (1/2)",
        "Cắt laser (2/2)",
        "Bình nghỉ",
        "3 người làm",
        "Trợ lý AI",
        "08:30–09:00",
        "Việc chưa phân",
    ] {
        assert!(h.contains(words), "{words}");
    }
    assert!(h.contains("Vẽ lại &#60;tấm&#62;") || h.contains("Vẽ lại &lt;tấm&gt;"));
    // Each day of each person takes a drop, and so does the list of what nobody does.
    assert_eq!(h.matches("data-role=\"lc-cell\"").count(), 28);
    assert!(h.contains(&format!("data-drop=\"p2|{}\"", day(2))));
    assert!(h.contains("data-drop=\"none\""));
    assert_controls_named(&h);
}

#[test]
fn g28_22_month_and_meetings_show_who_is_off_too() {
    let h = html(&sample(), View::Meetings, None);
    assert!(h.contains("Bình nghỉ") && h.contains("Họp giao việc") && h.contains("17:00"));
    assert_controls_named(&h);
    let h = html(&sample(), View::Month, None);
    assert!(h.contains("Bình nghỉ") && h.contains("1 hẹn"));
    assert_eq!(h.matches("data-role=\"lc-date\"").count() % 7, 0);
    assert_controls_named(&h);
}

#[test]
fn g28_27_the_staff_page_adds_the_hours_up() {
    let h = html(&sample(), View::Staff, None);
    let row = |role: &str| {
        let from = h.find(&format!("data-role=\"{role}\"")).unwrap();
        let row = &h[from..from + h[from..].find("</tr>").unwrap()];
        let cells: Vec<String> = (row.split("<td").skip(1))
            .map(|c| {
                let c = &c[c.find('>').unwrap() + 1..c.find("</td>").unwrap()];
                c.replace("<!--node-id", "").to_owned()
            })
            .collect();
        cells
    };
    // Six working days of four people, less one day.
    assert_eq!(
        row("lc.total_hours"),
        ["32", "32", "24", "32", "32", "32", "0", "184"]
    );
    assert_eq!(
        row("lc.total_booked"),
        ["12", "6", "0", "0", "0", "0", "0", "18"]
    );
    assert_eq!(
        row("lc.total_free"),
        ["20", "26", "24", "32", "32", "32", "0", "166"]
    );
    assert_controls_named(&h);
}

#[test]
fn g28_18_every_form_opens_with_named_controls() {
    let c = sample();
    let forms = [
        Form::Task(c.tasks[0].clone()),
        new_task(Some("p1"), Some(day(1))),
        Form::Meeting(c.meetings[0].clone()),
        new_meeting(day(0), 9, vec![]),
        Form::Day("p2".into(), day(2)),
        Form::Leave("p1".into()),
        Form::Person(c.people[0].clone()),
        Form::Person(Person::default()),
        Form::Hours,
    ];
    for form in forms {
        let h = html(&c, View::Board, Some(form.clone()));
        assert!(h.contains("data-role=\"lc-form\""), "{form:?}");
        assert_controls_named(&h);
    }
}

#[test]
fn g28_48_a_broken_file_is_said_and_no_empty_calendar_is_shown() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(calendar::path(dir.path()), "{").unwrap();
    let props = ShownProps {
        dir: dir.path().into(),
        view: View::Board,
        form: None,
    };
    let mut dom = VirtualDom::new_with_props(Shown, props);
    dom.rebuild_in_place();
    let h = dioxus_ssr::render(&dom);
    assert!(h.contains(t("lc.broken")) && !h.contains("lc-grid"));
}

#[component]
fn Steps(dir: PathBuf) -> Element {
    let desk = use_calendar(|| dir.clone());
    use_hook(|| {
        let name = |n: &str| {
            Act::SavePerson(Person {
                name: n.into(),
                ..Person::default()
            })
        };
        let people = move || desk.now.peek().as_ref().unwrap().people.len();
        desk.act(&name("An")).unwrap();
        assert!(desk.act(&name("an")).is_err());
        // The assistant writes, and the page is told.
        calendar::change(&dir, &name("Bình")).unwrap();
        desk.refresh();
        desk.act(&name("Chi")).unwrap();
        assert_eq!(people(), 3);
        // Undo goes back through all of it, in order.
        for left in [2, 1, 0, 0] {
            desk.undo();
            assert_eq!(people(), left);
        }
        assert_eq!(Calendar::load(&dir).unwrap().people.len(), 0);
        // It wrote and the page was not told yet.
        calendar::change(&dir, &name("Dũng")).unwrap();
        desk.act(&name("Hoa")).unwrap();
        desk.undo();
        assert_eq!(people(), 1);
        desk.undo();
        assert_eq!(people(), 0);
        // Taken back only over what is known.
        desk.act(&name("An")).unwrap();
        calendar::change(&dir, &name("Bình")).unwrap();
        desk.undo();
        assert!(desk.notice.peek().1);
        assert_eq!(people(), 2);
        desk.undo();
        desk.undo();
        assert_eq!(people(), 0);
    });
    rsx! {}
}

#[test]
fn g28_30_undo_goes_back_step_by_step_also_over_the_assistant() {
    let dir = tempfile::tempdir().unwrap();
    let props = StepsProps {
        dir: dir.path().into(),
    };
    VirtualDom::new_with_props(Steps, props).rebuild_in_place();
}

#[test]
fn g28_hours_are_said_short() {
    assert_eq!(hours(450_u32), "7,5");
    assert_eq!(hours(480_u32), "8");
    assert_eq!(hours(-90_i64), "-1,5");
    assert_eq!(hours(0_u32), "0");
}
