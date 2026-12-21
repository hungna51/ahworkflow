//! KH-11 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1): a turn that does not finish leaves
//! the kept conversation as it was, and a retry starts from the kept turns plus the new prompt.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ahw_core::ai::models::ModelKind;
use keep_rig::{Kr, texts};
use serde_json::{Value, json};

fn tool() -> Value {
    json!({ "tool": { "name": "read", "input": { "x": 1 } }, "tokens_in": 5, "tokens_out": 2 })
}

fn text(t: &str) -> Value {
    json!({ "text": t, "tokens_in": 9, "tokens_out": 3 })
}

/// J1 done, then the file as it is on disk.
fn after_j1(steps: Vec<Value>, over: Value) -> (Kr, Vec<u8>) {
    let kr = Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": steps }),
        &[("ai1", over)],
    );
    kr.go("D-1");
    let bytes = fs::read(kr.conv_path("ai1", "D-1")).unwrap();
    (kr, bytes)
}

fn same_file(kr: &Kr, before: &[u8]) {
    assert_eq!(fs::read(kr.conv_path("ai1", "D-1")).unwrap(), before);
}

/// The request after `n` earlier ones: J1's turn, J2's prompt, nothing of the failed turn.
fn assert_clean_retry(kr: &Kr, request: usize) {
    let body = &kr.bodies()[request];
    let msgs = texts(body);
    let last = &msgs[msgs.len() - 1];
    assert_eq!(
        last,
        &("user".to_owned(), "hỏi: D-1".to_owned()),
        "{msgs:?}"
    );
    assert_eq!(
        msgs.len(),
        5,
        "J1's turn (4 messages) and J2's prompt: {msgs:?}"
    );
}

#[test]
fn kh11_an_error_from_the_model_keeps_the_conversation() {
    let steps = vec![
        tool(),
        text("xong"),
        tool(),
        json!({ "status": 500 }),
        text("xong2"),
    ];
    let (kr, before) = after_j1(steps, json!({}));
    kr.try_go("D-1");
    same_file(&kr, &before);
    kr.retry("ai1");
    // Request 4 is the retry's first: no call of the failed turn in it.
    assert_clean_retry(&kr, 4);
}

#[test]
fn kh11_running_out_of_time_keeps_the_conversation() {
    let slow = json!({ "delay_ms": 3000, "text": "muộn" });
    let steps = vec![tool(), text("xong"), tool(), slow, text("xong2")];
    let (mut kr, before) = after_j1(steps, json!({}));
    kr.set_config("ai1", &json!({ "timeout_s": 1 }));
    kr.try_go("D-1");
    same_file(&kr, &before);
    kr.retry("ai1");
    assert_clean_retry(&kr, 4);
}

#[test]
fn kh11_too_many_steps_keeps_the_conversation() {
    let steps = vec![tool(), text("xong"), tool(), text("xong2")];
    let (mut kr, before) = after_j1(steps, json!({}));
    kr.set_config("ai1", &json!({ "max_steps": 1 }));
    kr.try_go("D-1");
    same_file(&kr, &before);
    kr.retry("ai1");
    assert_clean_retry(&kr, 3);
}

/// Runs `step` on a thread until the fake model has `n` requests, then `stop` it.
fn interrupt(kr: Kr, n: usize, stop: impl FnOnce(&Kr, &str)) -> Kr {
    let kr = Arc::new(kr);
    let job = kr.queue("D-1");
    let runner = {
        let kr = Arc::clone(&kr);
        std::thread::spawn(move || kr.drain_lenient())
    };
    let until = Instant::now() + Duration::from_secs(10);
    while kr.fake.requests().len() < n && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(200));
    stop(&kr, &job);
    runner.join().unwrap();
    Arc::into_inner(kr).unwrap()
}

#[test]
fn kh11_cancelling_keeps_the_conversation() {
    let slow = json!({ "delay_ms": 3000, "text": "muộn" });
    let (kr, before) = after_j1(
        vec![tool(), text("xong"), tool(), slow, text("xong2")],
        json!({}),
    );
    let kr = interrupt(kr, 4, |kr, job| {
        kr.engine.cancel(job).unwrap();
    });
    same_file(&kr, &before);
    // A new job of the key goes on from J1's turn, with nothing of the cancelled one.
    kr.go("D-1");
    assert_clean_retry(&kr, 4);
}

#[test]
fn kh11_stopping_the_engine_keeps_the_conversation() {
    let slow = json!({ "delay_ms": 3000, "text": "muộn" });
    let (kr, before) = after_j1(
        vec![tool(), text("xong"), tool(), slow, text("xong2")],
        json!({}),
    );
    let mut kr = interrupt(kr, 4, |kr, _| kr.engine.abort());
    same_file(&kr, &before);
    // A new engine takes the job J2 back and runs it again from J1's turn.
    kr.reopen();
    kr.drain();
    assert_clean_retry(&kr, 4);
}
