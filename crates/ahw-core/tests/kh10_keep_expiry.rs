//! KH-10, KH-12 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1): a kept conversation lasts
//! `keep_hours` from its last turn, by the clock; an expired one is never sent and is swept.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ahw_core::ai::keep::{self, Clock};
use ahw_core::ai::models::ModelKind;
use ahw_core::engine::Engine;
use keep_rig::{HOUR, Kr, T0, texts};
use serde_json::json;

const MIN: u64 = 60_000;

fn rig(over: serde_json::Value) -> Kr {
    Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [{ "text": "xong", "tokens_in": 5, "tokens_out": 2 }] }),
        &[("ai1", over)],
    )
}

#[test]
fn kh10_a_conversation_lasts_eight_hours_from_its_last_turn() {
    let kr = rig(json!({ "tools": null }));
    kr.go("D-1");
    assert_eq!(kr.conv("ai1", "D-1").unwrap()["updated_ms"], T0);

    let t2 = T0 + 7 * HOUR + 59 * MIN;
    kr.clock.set(t2);
    let j2 = kr.go("D-1");
    assert_eq!(kr.keep_event(&j2), ("resume".into(), String::new()));
    assert_eq!(kr.conv("ai1", "D-1").unwrap()["updated_ms"], t2);

    kr.clock.set(t2 + 8 * HOUR + 1);
    let j4 = kr.go("D-1");
    assert_eq!(kr.keep_event(&j4), ("fresh".into(), "expired".into()));
    let bodies = kr.bodies();
    assert_eq!(texts(&bodies[bodies.len() - 1]).len(), 1, "no old turns");
}

#[test]
fn kh10_changing_the_hours_counts_for_a_conversation_already_kept() {
    let mut kr = rig(json!({ "tools": null }));
    kr.go("D-1");
    kr.set_config("ai1", &json!({ "keep_hours": 2 }));
    kr.clock.set(T0 + 2 * HOUR + 1);
    let j2 = kr.go("D-1");
    assert_eq!(kr.keep_event(&j2), ("fresh".into(), "expired".into()));
}

#[test]
fn kh10_opening_the_engine_sweeps_what_expired() {
    let mut kr = rig(json!({ "tools": null }));
    kr.go("D-1");
    let path = kr.conv_path("ai1", "D-1");
    assert!(path.is_file());
    kr.clock.set(T0 + 9 * HOUR);
    kr.reopen();
    assert!(!path.exists(), "swept when the engine opened");
}

#[test]
fn kh12_sweep_removes_only_the_expired() {
    let kr = rig(json!({ "tools": null }));
    kr.go("D-1");
    kr.clock.set(T0 + 5 * HOUR);
    kr.go("D-2");
    kr.clock.set(T0 + 9 * HOUR);
    keep::sweep(&kr.wf(), kr.clock.now_ms());
    assert!(!kr.conv_path("ai1", "D-1").exists());
    assert!(kr.conv_path("ai1", "D-2").is_file());
}

#[test]
fn kh12_the_running_engine_sweeps_every_hour() {
    let kr = rig(json!({ "tools": null }));
    kr.go("D-1");
    let path = kr.conv_path("ai1", "D-1");
    let engine = Arc::new(Engine::new(&kr.wf(), kr.ctx.clone()).unwrap());
    let stop = Arc::new(AtomicBool::new(false));
    let runner = {
        let (engine, stop) = (Arc::clone(&engine), Arc::clone(&stop));
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .unwrap();
            rt.block_on(engine.run(stop)).unwrap();
        })
    };
    std::thread::sleep(Duration::from_millis(300));
    assert!(path.is_file(), "not expired yet");
    kr.clock.set(T0 + 9 * HOUR);
    let until = Instant::now() + Duration::from_secs(5);
    while path.exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    stop.store(true, Ordering::Relaxed);
    runner.join().unwrap();
    assert!(!path.exists(), "the loop swept it");
}

#[test]
fn kh12_an_expired_file_not_yet_swept_is_not_sent() {
    let kr = rig(json!({ "tools": null }));
    kr.go("D-1");
    let path = kr.conv_path("ai1", "D-1");
    let mut conv = kr.conv("ai1", "D-1").unwrap();
    conv["updated_ms"] = json!(T0 - 20 * HOUR);
    fs::write(&path, conv.to_string()).unwrap();
    let j2 = kr.go("D-1");
    assert_eq!(kr.keep_event(&j2), ("fresh".into(), "expired".into()));
    let bodies = kr.bodies();
    assert_eq!(texts(&bodies[bodies.len() - 1]).len(), 1);
}
