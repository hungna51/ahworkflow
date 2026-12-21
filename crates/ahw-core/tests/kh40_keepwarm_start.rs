//! KH-40, KH-41, KH-62, KH-65 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B3; items 30, 31, 51,
//! N3, N5, 12): when the warm-keeping starts, and when it never does.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ahw_core::ai::cost::cost_report;
use ahw_core::ai::keep::Clock;
use ahw_core::ai::keepwarm;
use ahw_core::ai::models::{Models, Ping};
use keep_rig::{HOUR, Kr, T0, warm_rig};
use serde_json::json;

/// `tick` every minute up to 8 hours after the start.
fn tick_8h(kr: &Kr) {
    let kw = kr.kw();
    for m in 0..=480 {
        kr.tick(&kw, m, 0);
    }
}

#[test]
fn kh40_no_ping_without_both_switches_and_ai_ping_is_not_one() {
    for over in [json!({ "keepwarm": false }), json!({ "keep": false })] {
        let kr = warm_rig(vec![], over);
        kr.go("D-1");
        tick_8h(&kr);
        assert_eq!(kr.fake.requests().len(), 1, "only J1 asked the model");
        assert!(kr.jsonl("ai1").is_empty());
    }

    let kr = warm_rig(vec![], json!({}));
    let _ping = ahw_core::ai::provide_ping(&kr.ctx);
    let ping = kr.ctx.service::<Ping>("ai.ping").unwrap();
    let def = Models::open(kr.data().join("models.json"))
        .list()
        .unwrap()
        .remove(0);
    ping(&def).unwrap();
    assert_eq!(kr.fake.requests().len(), 1);
    assert!(kr.jsonl("ai1").is_empty());
    assert_eq!(cost_report(&kr.wf(), 0).unwrap().keepwarm.usd, 0.0);
}

#[test]
fn kh41_a_turn_that_used_no_cache_is_not_kept_warm() {
    let kr = warm_rig(vec![], json!({}));
    kr.go("D-1");
    kr.tick(&kr.kw(), 0, 0);
    assert_eq!(kr.events_of("ai1"), [("start".to_owned(), String::new())]);

    let plain = json!({ "text": "xong", "tokens_in": 10, "tokens_out": 2 });
    let kr = Kr::new(
        ahw_core::ai::models::ModelKind::Anthropic,
        json!({ "steps": [plain] }),
        &[("ai1", json!({ "tools": null, "keepwarm": true }))],
    );
    kr.go("D-1");
    tick_8h(&kr);
    assert_eq!(kr.warm_reason("ai1"), "no_cache");
    assert_eq!(kr.fake.requests().len(), 1);
    let j2 = kr.go("D-1");
    assert_eq!(kr.keep_event(&j2).0, "resume");
}

#[test]
fn kh62_a_zero_ceiling_means_no_ping() {
    let kr = warm_rig(vec![], json!({ "keepwarm_cap_usd": 0 }));
    kr.go("D-1");
    tick_8h(&kr);
    assert_eq!(kr.warm_reason("ai1"), "cap_zero");
    assert!(kr.events_of("ai1").is_empty());
    assert_eq!(kr.fake.requests().len(), 1);
}

#[test]
fn kh65_the_thread_sweeps_what_ran_out_every_hour() {
    let kr = warm_rig(vec![], json!({ "keep_hours": 1 }));
    kr.go("D-1");
    let path = kr.conv_path("ai1", "D-1");
    let stop = Arc::new(AtomicBool::new(false));
    let kw = Arc::new(kr.kw());
    let handle = keepwarm::spawn_every(kw, &kr.ctx, Arc::clone(&stop), Duration::from_millis(10));
    std::thread::sleep(Duration::from_millis(200));
    assert!(path.is_file());
    // It ran out at T+1 hour; an hour later the thread removes it.
    kr.clock.set(T0 + 2 * HOUR + 1);
    let until = Instant::now() + Duration::from_secs(5);
    while path.exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    stop.store(true, Ordering::Relaxed);
    handle.join().unwrap();
    assert!(!path.exists());
    assert!(kr.clock.now_ms() > 0);
}
