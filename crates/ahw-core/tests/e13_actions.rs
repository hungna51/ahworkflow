//! E-13 (docs/specs/G5-khung-plugin-tro-ly/g5a-tests.md): `ActionLog` writes one JSON line
//! per `record`, only appends, reads newest first (at most 500) and filters by who and by
//! day as the `Display` cuts days.

use std::fs;

use ahw_core::actions::{Action, ActionLog, Actor, DayRange, Filter, MAX_READ};
use ahw_core::format::{DateFormat, Display};

/// 2023-11-14 00:00 UTC.
const D: u64 = 1_699_920_000_000;
const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;

fn action(by: Actor, time_ms: u64, command: &str) -> Action {
    Action {
        time_ms,
        ..Action::now(by, command, "workflow/w", "tóm tắt")
    }
}

fn display(offset_min: i32) -> Display {
    Display {
        offset_min,
        date: DateFormat::Dmy,
    }
}

fn commands(list: &[Action]) -> Vec<&str> {
    list.iter().map(|a| a.command.as_str()).collect()
}

#[test]
fn e13_01_record_appends_exactly_one_json_line_each() {
    let tmp = tempfile::tempdir().unwrap();
    let log = ActionLog::open(tmp.path());
    let path = tmp.path().join("actions.jsonl");
    assert!(log.read(&Filter::default()).is_empty(), "no file, no lines");

    log.record(&action(Actor::User, D, "first")).unwrap();
    let one = fs::read_to_string(&path).unwrap();
    assert_eq!(one.lines().count(), 1);
    assert!(one.ends_with('\n'));

    log.record(&action(Actor::Assistant, D + 1, "second"))
        .unwrap();
    let two = fs::read_to_string(&path).unwrap();
    assert!(two.starts_with(&one), "the first line is never rewritten");
    assert_eq!(two.lines().count(), 2);

    let v: serde_json::Value = serde_json::from_str(two.lines().nth(1).unwrap()).unwrap();
    assert_eq!(v["by"], "assistant");
    assert_eq!(v["command"], "second");
    assert_eq!(v["target"], "workflow/w");
    assert_eq!(v["ok"], true);
    assert_eq!(v["time_ms"], D + 1);
}

#[test]
fn e13_02_read_is_newest_first_and_stops_at_500() {
    let tmp = tempfile::tempdir().unwrap();
    let log = ActionLog::open(tmp.path());
    for i in 0..(MAX_READ as u64 + 20) {
        log.record(&action(Actor::User, D + i, &format!("c{i}")))
            .unwrap();
    }
    let got = log.read(&Filter::default());
    assert_eq!(got.len(), 500);
    assert_eq!(got[0].command, "c519");
    assert_eq!(got[499].command, "c20");

    // A line cut short by a crash is skipped, not fatal.
    fs::write(
        tmp.path().join("actions.jsonl"),
        "{\"time_ms\":1,\"by\":\"user\",\"comm\n",
    )
    .unwrap();
    assert!(
        ActionLog::open(tmp.path())
            .read(&Filter::default())
            .is_empty()
    );
}

#[test]
fn e13_03_filter_by_who() {
    let tmp = tempfile::tempdir().unwrap();
    let log = ActionLog::open(tmp.path());
    for (by, c) in [
        (Actor::User, "a"),
        (Actor::Assistant, "b"),
        (Actor::User, "c"),
    ] {
        log.record(&action(by, D, c)).unwrap();
    }
    let by = |by| Filter {
        by: Some(by),
        ..Filter::default()
    };
    assert_eq!(commands(&log.read(&by(Actor::User))), ["c", "a"]);
    assert_eq!(commands(&log.read(&by(Actor::Assistant))), ["b"]);
    assert_eq!(log.read(&Filter::default()).len(), 3);
}

#[test]
fn e13_04_filter_by_day_follows_the_display() {
    let tmp = tempfile::tempdir().unwrap();
    let log = ActionLog::open(tmp.path());
    // UTC days: 14th, 14th, 15th, 16th. At +07:00 the second one is on the 15th.
    for (t, c) in [
        (D + HOUR, "d14-early"),
        (D + 23 * HOUR + HOUR / 2, "d14-late"),
        (D + DAY + HOUR, "d15"),
        (D + 2 * DAY + HOUR, "d16"),
    ] {
        log.record(&action(Actor::User, t, c)).unwrap();
    }
    let days = |first_ms, last_ms, offset| Filter {
        days: Some(DayRange {
            first_ms,
            last_ms,
            display: display(offset),
        }),
        ..Filter::default()
    };
    // The 14th alone, in UTC.
    let got = log.read(&days(D + 5 * HOUR, D + 9 * HOUR, 0));
    assert_eq!(commands(&got), ["d14-late", "d14-early"]);
    // The 14th alone, at +07:00: the late one has moved to the 15th.
    let got = log.read(&days(D + 5 * HOUR, D + 9 * HOUR, 420));
    assert_eq!(commands(&got), ["d14-early"]);
    // The 15th to the 16th, in UTC.
    let got = log.read(&days(D + DAY + 5 * HOUR, D + 2 * DAY + 5 * HOUR, 0));
    assert_eq!(commands(&got), ["d16", "d15"]);
    // Both filters together.
    let both = Filter {
        by: Some(Actor::Assistant),
        ..days(D, D + 3 * DAY, 0)
    };
    assert!(log.read(&both).is_empty());
}
