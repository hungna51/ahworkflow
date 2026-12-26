//! G25 batch 2: a message sent while Claude Code works is read after the running step, and one that
//! is not read yet can be dropped (spec article 23).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ahw_core::assistant::inbox::{Inbox, Late};
use ahw_core::assistant::session::SessionEvent as E;
use ahw_core::claude::Mode;
use serde_json::{Value, json};

use crate::g19_claude::{done, events, fake, init, is_user, run_on, say};
use crate::tool_rig::rig;

static NO: AtomicBool = AtomicBool::new(false);

fn late(key: u64, text: &str) -> Late {
    Late {
        key,
        text: text.into(),
        images: vec![],
        workflow: String::new(),
    }
}

fn state(id: &Value, state: &str) -> Value {
    json!({"type": "command_lifecycle", "command_uuid": id, "state": state})
}

fn text_of(v: &Value) -> &str {
    v["message"]["content"][0]["text"].as_str().unwrap_or("")
}

fn until(what: &str, ok: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !ok() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn users(events: &[E]) -> Vec<String> {
    (events.iter())
        .filter_map(|e| match e {
            E::User { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn g25_23_a_message_sent_in_the_turn_is_read_in_the_turn() {
    let r = rig();
    let cli = fake(|v| match (is_user(v), text_of(v)) {
        (true, "work") => vec![init("s-1"), say("step one")],
        (true, _) => vec![
            state(&v["uuid"], "queued"),
            state(&v["uuid"], "started"),
            say("read it"),
            done("s-1", 0.01),
        ],
        _ => vec![],
    });
    let inbox = Arc::new(Inbox::default());
    let run = run_on(&r, &cli, Mode::Auto).with_inbox(&inbox);
    let agent = Arc::clone(&run.agent);
    assert!(!inbox.put(late(1, "early")), "no turn runs");
    let worker = std::thread::spawn(move || agent.run_turn("work", None, &NO).unwrap());
    until("the turn takes messages", || {
        inbox.put(late(2, "also this"))
    });
    let out = worker.join().unwrap();
    assert!(out.text.contains("read it"), "{}", out.text);
    assert_eq!(users(&events(&run.log)), ["work", "also this"]);
    // It stands where it was read: after what was said before it.
    let log = events(&run.log);
    let at = |f: &dyn Fn(&E) -> bool| log.iter().position(f).unwrap();
    assert!(
        at(&|e| matches!(e, E::Assistant { text, .. } if text == "step one"))
            < at(&|e| matches!(e, E::User { text } if text == "also this"))
    );
    assert!(inbox.unread().is_empty() && inbox.take_left().is_empty());
    assert!(!inbox.put(late(3, "after")), "the turn is over");
}

#[test]
fn g25_23_one_that_is_not_read_yet_can_be_dropped() {
    let r = rig();
    let cli = fake(|v| {
        if v["request"]["subtype"] == "cancel_async_message" {
            return vec![
                state(&v["request"]["message_uuid"], "cancelled"),
                done("s-1", 0.01),
            ];
        }
        match (is_user(v), text_of(v)) {
            (true, "work") => vec![init("s-1"), say("step one")],
            (true, _) => vec![state(&v["uuid"], "queued")],
            _ => vec![],
        }
    });
    let inbox = Arc::new(Inbox::default());
    let run = run_on(&r, &cli, Mode::Auto).with_inbox(&inbox);
    let agent = Arc::clone(&run.agent);
    let worker = std::thread::spawn(move || agent.run_turn("work", None, &NO).unwrap());
    until("the turn takes messages", || inbox.put(late(1, "no, wait")));
    until("handed over", || {
        let seen = cli.seen.lock().unwrap();
        seen.lines.iter().any(|v| text_of(v) == "no, wait")
    });
    assert_eq!(inbox.unread(), [(1, "no, wait".to_owned())]);
    assert!(inbox.drop_unread(1));
    assert!(inbox.unread().is_empty(), "gone from the list at once");
    worker.join().unwrap();
    assert_eq!(users(&events(&run.log)), ["work"]);
    assert!(inbox.take_left().is_empty());
}

#[test]
fn g25_23_what_a_stopped_turn_did_not_read_comes_back() {
    let r = rig();
    let cli = fake(|v| match (is_user(v), text_of(v)) {
        (true, "work") => vec![init("s-1")],
        _ => vec![],
    });
    let inbox = Arc::new(Inbox::default());
    let run = run_on(&r, &cli, Mode::Auto).with_inbox(&inbox);
    let agent = Arc::clone(&run.agent);
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = Arc::clone(&cancel);
    let worker = std::thread::spawn(move || agent.run_turn_report("work", None, &cancel));
    until("the turn takes messages", || inbox.put(late(7, "later")));
    stop.store(true, Ordering::SeqCst);
    worker.join().unwrap();
    let left: Vec<_> = (inbox.take_left().into_iter())
        .map(|l| (l.key, l.text))
        .collect();
    assert_eq!(left, [(7, "later".to_owned())]);
    assert!(inbox.take_left().is_empty(), "once");
    assert_eq!(users(&events(&run.log)), ["work"]);
}
