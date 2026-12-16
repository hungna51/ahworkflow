//! KH-14, KH-15 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1; item 14, K6): two jobs of one
//! key never run in one module at the same time; the waiting one does not count the wait
//! against `timeout_s`, and a cancel stops it at once.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::time::{Duration, Instant};

use ahw_core::ai::models::ModelKind;
use keep_rig::{Kr, texts, wait_until};
use serde_json::json;

fn rig(steps: serde_json::Value, over: serde_json::Value) -> Kr {
    let mut cfg = json!({ "concurrency": 2, "tools": null });
    cfg.as_object_mut()
        .unwrap()
        .extend(over.as_object().unwrap().clone());
    Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": steps }),
        &[("ai1", cfg)],
    )
}

#[test]
fn kh14_one_job_at_a_time_per_key_and_the_wait_is_free() {
    // The first call takes 800 ms (under `timeout_s`); the second job's own call 400 ms. With
    // the wait counted, the second job would need 1.2 s and run out of its 1 s.
    let kr = rig(
        json!([{ "delay_ms": 800, "text": "a", "tokens_in": 5, "tokens_out": 1 },
               { "delay_ms": 400, "text": "b", "tokens_in": 5, "tokens_out": 1 }]),
        json!({ "timeout_s": 1 }),
    );
    let (a, b) = (kr.queue("D-1"), kr.queue("D-1"));
    let running = kr.run_bg();
    assert!(wait_until(15, || kr.done("ai1", &a) && kr.done("ai1", &b)));
    running.stop();
    assert_eq!(kr.fake.peak_in_flight(), 1);
    let bodies = kr.bodies();
    assert_eq!(texts(&bodies[0]).len(), 1);
    assert_eq!(
        texts(&bodies[1]).len(),
        3,
        "the later job has the turn of the first"
    );
}

#[test]
fn kh14_jobs_of_different_keys_do_not_wait_for_each_other() {
    let kr = rig(
        json!([{ "delay_ms": 800, "text": "a", "tokens_in": 5, "tokens_out": 1 }]),
        json!({}),
    );
    let (a, b) = (kr.queue("D-1"), kr.queue("D-2"));
    let running = kr.run_bg();
    assert!(wait_until(15, || kr.done("ai1", &a) && kr.done("ai1", &b)));
    running.stop();
    assert_eq!(kr.fake.peak_in_flight(), 2);
}

#[test]
fn kh15_a_cancel_stops_a_job_waiting_for_the_key() {
    let kr = rig(
        json!([{ "delay_ms": 4000, "text": "a", "tokens_in": 5, "tokens_out": 1 },
               { "text": "c", "tokens_in": 5, "tokens_out": 1 }]),
        json!({}),
    );
    let running = kr.run_bg();
    let a = kr.queue("D-1");
    assert!(
        wait_until(10, || !kr.fake.requests().is_empty()),
        "A holds the key"
    );
    let b = kr.queue("D-1");
    assert!(
        wait_until(10, || kr.started("ai1", &b)),
        "B waits for the key"
    );
    // Both slots of the module are taken (A, B). C is of another key: it starts when B ends.
    let c = kr.queue("D-9");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(kr.fake.requests().len(), 1, "C waits for a slot");

    let at = Instant::now();
    running.engine.cancel(&b).unwrap();
    assert!(
        wait_until(2, || kr.fake.requests().len() == 2),
        "B left its slot at once"
    );
    assert!(at.elapsed() < Duration::from_secs(2));

    // A goes on and its turn is saved; B never called the model.
    assert!(wait_until(15, || kr.done("ai1", &a) && kr.done("ai1", &c)));
    assert_eq!(kr.fake.requests().len(), 2);
    let conv = kr.conv("ai1", "D-1").unwrap();
    assert_eq!(conv["last_job"], json!(a));

    // The lock file stays on disk after it is let go; a third job of the key takes it.
    let lock = kr.conv_path("ai1", "D-1").with_extension("lock");
    assert!(lock.exists(), "{}", lock.display());
    let d = kr.queue("D-1");
    assert!(wait_until(10, || kr.done("ai1", &d)));
    running.stop();
    assert_eq!(kr.keep_event(&d).0, "resume");
}
