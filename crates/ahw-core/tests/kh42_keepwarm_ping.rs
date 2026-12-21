//! KH-42 to KH-45 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B3; items 31 to 33, N6): what a
//! ping is, when it is sent, and that it never keeps a job back.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use ahw_core::ai::models::{ModelKind, ModelOptions, Models};
use keep_rig::{Kr, MIN, j1_step, read_step, warm_rig};
use serde_json::{Value, json};

#[test]
fn kh42_a_ping_is_the_next_request_without_the_new_prompt() {
    let kr = warm_rig(vec![read_step()], json!({ "keepwarm_breakeven": false }));
    let j1 = kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    for n in 1..=5 {
        kr.tick(&kw, 50 * n, 0);
    }
    assert_eq!(kr.pings("ai1").len(), 5);
    assert_eq!(kr.fake.requests().len(), 6);

    // Five pings changed nothing in what was kept.
    let conv = kr.conv("ai1", "D-1").unwrap();
    assert_eq!(conv["last_job"], json!(j1));
    assert_eq!(conv["updated_ms"], keep_rig::T0);
    assert_eq!(conv["turns"].as_array().unwrap().len(), 2);
    assert_eq!(kr.of_kind(&j1, "ai_tool_call").len(), 0);
    assert_eq!(
        std::fs::read_dir(kr.wf().join("runs")).unwrap().count(),
        1,
        "no new job"
    );

    let ping = kr.bodies()[1].clone();
    assert_eq!(ping["max_tokens"], 0);
    kr.go("D-1");
    let first = kr.bodies().pop().unwrap();
    let kept = ping["messages"].as_array().unwrap();
    assert_eq!(first["tools"], ping["tools"]);
    assert_eq!(first["system"], ping["system"]);
    assert_eq!(
        &first["messages"].as_array().unwrap()[..kept.len()],
        &kept[..]
    );
    assert_eq!(first["messages"].as_array().unwrap().len(), kept.len() + 1);
}

#[test]
fn kh43_pings_are_50_minutes_apart_from_the_last_call() {
    let kr = warm_rig(vec![read_step()], json!({ "keepwarm_breakeven": false }));
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    let calls = |kr: &Kr| kr.fake.requests().len();
    kr.tick(&kw, 50, -1000);
    assert_eq!(calls(&kr), 1);
    kr.tick(&kw, 50, 0);
    assert_eq!(calls(&kr), 2);
    kr.tick(&kw, 99, 0);
    assert_eq!(calls(&kr), 2);
    kr.tick(&kw, 100, 0);
    assert_eq!(calls(&kr), 3);
}

fn openai_rig(ttl: Option<u64>) -> Kr {
    let step = json!({ "text": "xong", "tokens_in": 2000, "tokens_out": 2, "cache_read": 1000 });
    let ping = json!({ "text": "p", "tokens_in": 2000, "tokens_out": 0, "cache_read": 2000 });
    let kr = Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [step, ping] }),
        &[("ai1", json!({ "tools": ["read"], "keepwarm": true }))],
    );
    let options = ModelOptions {
        price_cache_read: Some(0.3),
        price_cache_write_5m: Some(3.75),
        price_cache_write_1h: Some(6.0),
        cache_ttl_min: ttl,
        ..ModelOptions::default()
    };
    let models = Models::open(kr.data().join("models.json"));
    models
        .save_options(&BTreeMap::from([("m1".to_owned(), options)]))
        .unwrap();
    kr
}

#[test]
fn kh44_an_openai_model_is_pinged_by_its_own_lifetime() {
    let kr = openai_rig(Some(30));
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    kr.tick(&kw, 24, 0);
    assert_eq!(kr.fake.requests().len(), 1);
    kr.tick(&kw, 25, 0);
    let bodies = kr.bodies();
    assert_eq!(bodies.len(), 2);
    let (j1, ping) = (&bodies[0], &bodies[1]);
    assert_eq!(ping["max_completion_tokens"], 1);
    assert_eq!(ping["tools"], j1["tools"]);
    // The turn J1 saved: its prompt and answer after the system part (none here).
    let kept = ping["messages"].as_array().unwrap();
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0], j1["messages"][0]);

    let kr = openai_rig(None);
    kr.go("D-1");
    let kw = kr.kw();
    for m in 0..=480 {
        kr.tick(&kw, m, 0);
    }
    assert_eq!(kr.warm_reason("ai1"), "unknown_ttl");
    assert_eq!(kr.fake.requests().len(), 1);
}

#[test]
fn kh45_a_ping_takes_only_a_free_place() {
    let slow = json!({ "delay_ms": 3000, "text": "d2", "tokens_in": 0, "tokens_out": 0 });
    let kr = warm_rig(vec![slow, read_step()], json!({}));
    kr.set_parallel(1);
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    let other = kr.queue("D-2");
    std::thread::scope(|s| {
        let busy = s.spawn(|| kr.drain());
        let until = Instant::now() + Duration::from_secs(5);
        while kr.fake.requests().len() < 2 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        // The other job holds the only place: the tick sends nothing and does not wait.
        let at = Instant::now();
        kr.tick(&kw, 50, 0);
        assert!(at.elapsed() < Duration::from_secs(1));
        assert_eq!(kr.fake.requests().len(), 2);
        busy.join().unwrap();
    });
    assert!(kr.done("ai1", &other));
    kr.tick(&kw, 51, 0);
    assert_eq!(kr.fake.requests().len(), 3, "a free place: now it goes");
    assert_eq!(kr.fake.peak_in_flight(), 1);
    assert_eq!(MIN, 60_000);
    let _ = (j1_step(), Value::Null);
}
