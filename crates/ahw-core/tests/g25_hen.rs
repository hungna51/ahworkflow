//! G25 batch 3: what a chat does later (spec articles 26 to 28).

use ahw_core::assistant::schedule::{Planned, add, cancel, due, list};
use chrono::{Datelike, Local, NaiveDate, TimeZone, Timelike};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::tool_rig::rig;

const MIN: u64 = 60_000;

/// Saturday 26 December 2026 at `h:m`, on the clock of this machine.
fn at(day: u32, h: u32, m: u32) -> u64 {
    let day = NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
    let t = Local.from_local_datetime(&day.and_hms_opt(h, m, 0).unwrap());
    u64::try_from(t.earliest().unwrap().timestamp_millis()).unwrap()
}

fn plan(d: &TempDir, chat: &str, args: Value, now: u64) -> Planned {
    add(d.path(), chat, "look again", &args, now).unwrap()
}

#[test]
fn g25_26_it_runs_once_at_its_time() {
    let d = TempDir::new().unwrap();
    let now = at(26, 9, 0);
    let one = plan(&d, "a", json!({"in_minutes": 30}), now);
    assert_eq!(
        (one.next_ms, one.when(now).as_str()),
        (now + 30 * MIN, "09:30")
    );
    assert_eq!(due(d.path(), now + 29 * MIN, |_| true).unwrap(), []);
    assert_eq!(due(d.path(), now + 30 * MIN, |_| true).unwrap(), [one]);
    assert_eq!(due(d.path(), now + 31 * MIN, |_| true).unwrap(), [], "once");
    // A chat that cannot read it now: it stays in the file, and comes once however long it waits.
    plan(&d, "a", json!({"in_minutes": 30}), now);
    let often = plan(&d, "a", json!({"every_minutes": 5}), now);
    for m in [30, 35, 90] {
        assert_eq!(due(d.path(), now + m * MIN, |_| false).unwrap(), []);
    }
    assert_eq!(list(d.path(), "a").unwrap().len(), 2);
    assert_eq!(due(d.path(), now + 91 * MIN, |_| true).unwrap().len(), 2);
    cancel(d.path(), "a", often.id).unwrap();
    // A clock time already past today is tomorrow's.
    let one = plan(&d, "a", json!({"at": "08:15"}), now);
    assert_eq!(
        (one.next_ms, one.when(now).as_str()),
        (at(27, 8, 15), "08:15 27/12")
    );
    let one = plan(&d, "a", json!({"at": "2026-12-28 07:00"}), now);
    assert_eq!(one.next_ms, at(28, 7, 0));
}

#[test]
fn g25_26_it_comes_again() {
    let d = TempDir::new().unwrap();
    let now = at(26, 9, 0);
    let daily = plan(&d, "a", json!({"daily": "8:00"}), now);
    assert_eq!(
        (daily.next_ms, daily.when(now).as_str()),
        (at(27, 8, 0), "mỗi ngày 08:00")
    );
    // Monday (2) and Sunday (8); the 26th is a Saturday.
    let days = plan(&d, "a", json!({"daily": "08:00", "days": [2, 8]}), now);
    assert_eq!(days.next_ms, at(27, 8, 0));
    assert_eq!(days.when(now), "08:00 thứ 2, Chủ nhật");
    let often = plan(&d, "b", json!({"every_minutes": 45}), now);
    assert_eq!(often.when(now), "mỗi 45 phút");
    // AHW was closed for days: each runs once, then goes on from now.
    let later = at(29, 10, 0);
    assert_eq!(due(d.path(), later, |_| true).unwrap().len(), 3);
    assert_eq!(due(d.path(), later, |_| true).unwrap(), []);
    let next: Vec<_> = (list(d.path(), "a").unwrap().iter())
        .map(|p| p.next_ms)
        .collect();
    assert_eq!(next, [at(30, 8, 0), later_sunday()]);
    assert_eq!(list(d.path(), "b").unwrap()[0].next_ms, later + 45 * MIN);
}

fn later_sunday() -> u64 {
    let day = NaiveDate::from_ymd_opt(2027, 1, 3).unwrap();
    let t = Local
        .from_local_datetime(&day.and_hms_opt(8, 0, 0).unwrap())
        .unwrap();
    assert_eq!((t.weekday().number_from_monday(), t.hour()), (7, 8));
    u64::try_from(t.timestamp_millis()).unwrap()
}

#[test]
fn g25_26_what_makes_no_sense_is_refused() {
    let d = TempDir::new().unwrap();
    let now = at(26, 9, 0);
    for bad in [
        json!({}),
        json!({"in_minutes": 0}),
        json!({"in_minutes": u64::MAX}),
        json!({"at": "25:00"}),
        json!({"at": "2026-12-25 07:00"}),
        json!({"daily": "08:00", "days": [1]}),
        json!({"daily": "08:00", "at": "09:00"}),
    ] {
        assert!(add(d.path(), "a", "x", &bad, now).is_err(), "{bad}");
    }
    assert!(add(d.path(), "a", " ", &json!({"in_minutes": 1}), now).is_err());
    assert_eq!(list(d.path(), "a").unwrap(), []);
}

#[test]
fn g25_26_a_chat_sees_and_cancels_its_own() {
    let mut r = rig();
    r.tools = std::sync::Arc::new(r.app_tools().with_chat("a"));
    let made = (r.tools)
        .call(
            "schedule",
            &json!({"op": "add", "text": "look", "in_minutes": 5}),
        )
        .unwrap();
    let other = add(
        r.dir.path(),
        "b",
        "x",
        &json!({"in_minutes": 5}),
        at(26, 9, 0),
    )
    .unwrap();
    let all = r.tools.call("schedule", &json!({"op": "list"})).unwrap();
    assert_eq!(all["schedules"].as_array().unwrap().len(), 1);
    assert_eq!(all["schedules"][0]["id"], made["id"]);
    let theirs = r
        .tools
        .call("schedule", &json!({"op": "cancel", "id": other.id}));
    assert!(theirs.is_err());
    r.tools
        .call("schedule", &json!({"op": "cancel", "id": made["id"]}))
        .unwrap();
    assert_eq!(list(r.dir.path(), "a").unwrap(), []);
    assert!(cancel(r.dir.path(), "b", other.id).is_ok());
}
