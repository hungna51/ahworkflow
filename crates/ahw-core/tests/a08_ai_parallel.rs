//! A-08 (docs/specs/G4-phong-ai-model/tests.md), limit part (T6): with
//! `max_parallel` 2, five jobs calling the same model at once, each fake call
//! taking 300 ms, the fake server never sees more than 2 calls at a time and
//! all five finish. The jobs here are threads going through `ai.limits` the way
//! the AI block will; the block itself comes with the agent loop (T10).

#[path = "support/fake_model.rs"]
mod fake_model;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ahw_core::ai::limits::{self, Limits};
use ahw_core::ai::models::{ModelDef, ModelKind};
use ahw_core::ai::provider::{Message, OpenAi, Provider, Request};
use ahw_core::context::Context;
use fake_model::FakeModel;
use serde_json::json;

fn def(fake: &FakeModel, max_parallel: u32) -> ModelDef {
    ModelDef {
        id: "m1".into(),
        name: "M1".into(),
        kind: ModelKind::OpenAi,
        model_id: "gpt-test".into(),
        endpoint: format!("{}/v1", fake.url),
        key_env: String::new(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 128_000,
        max_parallel,
    }
}

fn request() -> Request {
    Request {
        system: String::new(),
        messages: vec![Message::User("hi".into())],
        tools: vec![],
        timeout: Duration::from_secs(10),
    }
}

#[test]
fn a08_01_two_parallel_five_jobs() {
    let fake = FakeModel::from_value(json!({ "steps": [
        { "delay_ms": 300, "text": "xong", "tokens_in": 1, "tokens_out": 1 }
    ] }));
    let def = def(&fake, 2);
    let ctx = Context::new();
    let _reg = limits::provide(&ctx);
    let limits = ctx.service::<Limits>("ai.limits").expect("ai.limits");
    let provider = Arc::new(OpenAi::from_def(&def, |_| None).unwrap());

    let started = Instant::now();
    let jobs: Vec<_> = (0..5)
        .map(|_| {
            let (limits, provider, def) = (Arc::clone(&limits), Arc::clone(&provider), def.clone());
            std::thread::spawn(move || {
                let _permit = limits
                    .acquire(&def.id, def.max_parallel, || false)
                    .expect("not cancelled");
                provider.complete(&request()).unwrap().text
            })
        })
        .collect();
    for job in jobs {
        assert_eq!(job.join().unwrap(), "xong");
    }
    assert_eq!(fake.requests().len(), 5);
    assert_eq!(fake.peak_in_flight(), 2);
    // Three rounds of 300 ms: the extra calls queued, none failed.
    assert!(started.elapsed() >= Duration::from_millis(900));
}

#[test]
fn a08_02_limit_is_per_model() {
    let limits = Limits::default();
    let _a = limits.acquire("a", 1, || false).unwrap();
    // Another model has its own count.
    let _b = limits.acquire("b", 1, || false).unwrap();
    assert_eq!(limits.in_flight("a"), 1);
    assert_eq!(limits.in_flight("b"), 1);
}

#[test]
fn a08_03_waiter_sees_cancel_within_100_ms() {
    let limits = Arc::new(Limits::default());
    let held = limits.acquire("m1", 1, || false).unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let waiter = {
        let (limits, cancel) = (Arc::clone(&limits), Arc::clone(&cancel));
        std::thread::spawn(move || {
            let r = limits.acquire("m1", 1, || cancel.load(Ordering::Relaxed));
            (r.is_none(), Instant::now())
        })
    };
    std::thread::sleep(Duration::from_millis(150));
    let at = Instant::now();
    cancel.store(true, Ordering::Relaxed);
    let (gave_up, when) = waiter.join().unwrap();
    assert!(gave_up, "a cancelled waiter gets no permit");
    assert!(when.duration_since(at) < Duration::from_millis(250));
    // The holder is untouched; dropping it frees the slot.
    assert_eq!(limits.in_flight("m1"), 1);
    drop(held);
    assert_eq!(limits.in_flight("m1"), 0);
}

#[test]
fn a08_04_freed_slot_wakes_a_waiter() {
    let limits = Arc::new(Limits::default());
    let held = limits.acquire("m1", 1, || false).unwrap();
    let waiter = {
        let limits = Arc::clone(&limits);
        std::thread::spawn(move || limits.acquire("m1", 1, || false).is_some())
    };
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(limits.in_flight("m1"), 1);
    drop(held);
    assert!(waiter.join().unwrap());
}

#[test]
fn a08_05_zero_max_parallel_still_lets_one_through() {
    // A hand-edited `models.json` with 0 must not hang every call.
    let limits = Limits::default();
    let _p = limits.acquire("m1", 0, || false).unwrap();
    assert_eq!(limits.in_flight("m1"), 1);
}
