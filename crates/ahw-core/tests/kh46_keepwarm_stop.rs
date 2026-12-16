//! KH-46 to KH-50 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B3; items 34, 36, 50): the ways a
//! warm-keeping stops, and that no ping goes after the stop.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ahw_core::ai::keep;
use ahw_core::ai::keepwarm;
use keep_rig::{Kr, MIN, read_step, warm_rig};
use serde_json::json;

fn rig(over: serde_json::Value) -> Kr {
    warm_rig(vec![read_step()], over)
}

/// Ticks at the given minutes.
fn ticks(kr: &Kr, kw: &keepwarm::Keepwarm, minutes: &[u64]) {
    for m in minutes {
        kr.tick(kw, *m, 0);
    }
}

fn stops(kr: &Kr) -> Vec<String> {
    kr.events_of("ai1")
        .into_iter()
        .filter(|(e, _)| e == "stop")
        .map(|(_, r)| r)
        .collect()
}

#[test]
fn kh46_it_stops_when_the_hours_are_over() {
    let kr = rig(json!({ "keep_hours": 2, "keepwarm_breakeven": false }));
    kr.go("D-1");
    let kw = kr.kw();
    ticks(&kr, &kw, &[0, 50, 100]);
    assert_eq!(kr.pings("ai1").len(), 2);
    kr.tick(&kw, 121, 0);
    assert_eq!(stops(&kr), ["expired"]);
    let sent = kr.fake.requests().len();
    ticks(&kr, &kw, &[150, 200, 300, 480]);
    assert_eq!(kr.fake.requests().len(), sent);
}

#[test]
fn kh47_it_stops_where_writing_again_is_no_dearer() {
    // 100 000 x 3.75 - 100 000 x (6 - 3.75) - 100 000 x 0.30, per million: 0.12 USD, 4 pings.
    let kr = rig(json!({}));
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    for n in 1..=5 {
        kr.tick(&kw, 50 * n, 0);
    }
    let pings = kr.pings("ai1");
    assert_eq!(pings.len(), 4);
    let spent: f64 = pings.iter().map(|p| p["usd"].as_f64().unwrap()).sum();
    assert!((spent - 0.12).abs() < 1e-9, "{spent}");
    assert_eq!(stops(&kr), ["breakeven"]);
}

#[test]
fn kh48_the_ceiling_in_money_stops_it_first() {
    let kr = rig(json!({ "keepwarm_breakeven": false, "keepwarm_cap_usd": 0.1 }));
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    for n in 1..=5 {
        kr.tick(&kw, 50 * n, 0);
    }
    assert_eq!(kr.pings("ai1").len(), 3);
    assert_eq!(stops(&kr), ["cap"]);

    // With the break-even on (ceiling 0.12 here), the cap of 0.1 still stops it after 3.
    let kr = rig(json!({ "keepwarm_cap_usd": 0.1 }));
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    for n in 1..=5 {
        kr.tick(&kw, 50 * n, 0);
    }
    assert_eq!(kr.pings("ai1").len(), 3);
    assert_eq!(stops(&kr), ["cap"]);
}

#[test]
fn kh49_leaving_the_app_stops_the_thread_in_two_seconds() {
    let kr = rig(json!({ "keepwarm_breakeven": false }));
    kr.go("D-1");
    let kw = Arc::new(kr.kw());
    kw.tick(keep_rig::T0);
    let stop = Arc::new(AtomicBool::new(false));
    let handle = keepwarm::spawn_every(kw, &kr.ctx, Arc::clone(&stop), Duration::from_millis(10));
    std::thread::sleep(Duration::from_millis(100));
    let at = Instant::now();
    stop.store(true, Ordering::Relaxed);
    handle.join().unwrap();
    assert!(at.elapsed() < Duration::from_secs(2));
    assert_eq!(stops(&kr), ["app_exit"]);
    let sent = kr.fake.requests().len();
    kr.clock.set(keep_rig::T0 + 5 * 60 * MIN);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(kr.fake.requests().len(), sent, "no ping after it");
}

#[test]
fn kh50_a_person_stops_it() {
    // (what changes at minute 60, the reason it stops with)
    let cases: [(&str, &str); 3] = [
        ("keepwarm_off", "keepwarm_off"),
        ("keep_off", "keep_off"),
        ("deleted", "deleted"),
    ];
    for (what, reason) in cases {
        let mut kr = rig(json!({ "keepwarm_breakeven": false }));
        kr.go("D-1");
        let kw = kr.kw();
        ticks(&kr, &kw, &[0, 50]);
        match what {
            "keepwarm_off" => kr.set_config("ai1", &json!({ "keepwarm": false })),
            "keep_off" => kr.set_config("ai1", &json!({ "keep": false })),
            _ => {
                keep::delete(&kr.wf(), "ai1", "D-1", keep_rig::T0 + 60 * MIN).unwrap();
            }
        }
        ticks(&kr, &kw, &[60, 100, 150, 300, 480]);
        assert_eq!(stops(&kr), [reason], "{what}");
        assert_eq!(kr.pings("ai1").len(), 1, "{what}: no ping after the stop");
    }
}
