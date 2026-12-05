//! Locked tests T4 (docs/specs/G1-engine/tests.md): events and Context.

use std::fs;
use std::sync::{Arc, Mutex};

use ahw_core::context::Context;
use ahw_core::events::{self, Event, EventKind};

fn collector(ctx: &Context) -> (Arc<Mutex<Vec<Event>>>, ahw_core::context::Registration) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    let reg = ctx.listen(move |e| sink.lock().unwrap().push(e.clone()));
    (seen, reg)
}

#[test]
fn t4_01_event_reaches_every_listener() {
    let ctx = Context::new();
    let (a, _ra) = collector(&ctx);
    let (b, _rb) = collector(&ctx);
    let event = Event::now("job1", "input", EventKind::Queued);

    ctx.emit(&event);

    assert_eq!(*a.lock().unwrap(), vec![event.clone()]);
    assert_eq!(*b.lock().unwrap(), vec![event]);
}

#[test]
fn t4_02_job_events_append_to_jsonl_with_time() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Context::new();
    let (seen, _r) = collector(&ctx);
    let first = Event::now("job1", "input", EventKind::Queued);
    let second = Event::now(
        "job1",
        "draw",
        EventKind::BlockPaused {
            error: "boom".into(),
        },
    );

    events::record(&ctx, dir.path(), &first).unwrap();
    events::record(&ctx, dir.path(), &second).unwrap();

    let path = dir.path().join("runs/job1/events.jsonl");
    assert_eq!(path, events::log_path(dir.path(), "job1"));
    let text = fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "both events kept, first not overwritten");
    for (line, want) in lines.iter().zip([&first, &second]) {
        let json: serde_json::Value = serde_json::from_str(line).unwrap();
        assert!(
            json["time_ms"].as_u64().unwrap() > 0,
            "line has a time: {line}"
        );
        assert_eq!(serde_json::from_value::<Event>(json).unwrap(), *want);
    }
    assert_eq!(
        seen.lock().unwrap().len(),
        2,
        "record also emits on the bus"
    );

    // A later run appends to the existing file.
    events::append(dir.path(), &Event::now("job1", "out", EventKind::Finished)).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 3);
    assert!(fs::read_to_string(&path).unwrap().starts_with(&text));
}

#[test]
fn t4_03_dropping_registration_removes_listener_and_service() {
    let ctx = Context::new();
    let (kept, _keep) = collector(&ctx);
    let (gone, reg) = collector(&ctx);
    let service = ctx.provide("greeter", String::from("hi"));
    assert_eq!(
        ctx.service::<String>("greeter")
            .as_deref()
            .map(String::as_str),
        Some("hi")
    );
    assert!(
        ctx.service::<u32>("greeter").is_none(),
        "wrong type is not returned"
    );

    drop(reg);
    drop(service);
    ctx.emit(&Event::now("job1", "input", EventKind::Started));

    assert!(gone.lock().unwrap().is_empty());
    assert_eq!(kept.lock().unwrap().len(), 1);
    assert!(ctx.service::<String>("greeter").is_none());
}

#[test]
fn dropping_a_replaced_provider_keeps_the_new_one() {
    let ctx = Context::new();
    let old = ctx.provide("svc", 1u32);
    let _new = ctx.provide("svc", 2u32);
    drop(old);
    assert_eq!(ctx.service::<u32>("svc").as_deref(), Some(&2));
}

#[test]
fn listener_may_drop_its_own_registration_while_handling() {
    let ctx = Context::new();
    let slot: Arc<Mutex<Option<ahw_core::context::Registration>>> = Arc::default();
    let inner = slot.clone();
    *slot.lock().unwrap() = Some(ctx.listen(move |_| drop(inner.lock().unwrap().take())));
    ctx.emit(&Event::now("j", "b", EventKind::Started)); // must not deadlock
    assert!(slot.lock().unwrap().is_none());
}
