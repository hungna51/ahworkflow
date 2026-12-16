//! KH-51, KH-52 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B3; item 34): a new turn, or a
//! changed model or tools, ends the warm-keeping.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::time::{Duration, Instant};

use ahw_core::ai::models::{ModelKind, Models};
use ahw_core::command::add_model;
use keep_rig::{Kr, MIN, T0, model_def, read_step, warm_rig};
use serde_json::json;

fn stops(kr: &Kr) -> Vec<String> {
    let all = kr.events_of("ai1");
    all.into_iter()
        .filter(|(e, _)| e == "stop")
        .map(|(_, r)| r)
        .collect()
}

#[test]
fn kh51_a_new_turn_stops_it_and_its_own_end_starts_a_new_one() {
    let slow = json!({ "delay_ms": 2000, "text": "j2", "tokens_in": 0, "tokens_out": 0,
                       "cache_read": 100_000 });
    let kr = warm_rig(vec![read_step(), slow], json!({}));
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    kr.tick(&kw, 50, 0);
    assert_eq!(kr.pings("ai1").len(), 1);

    kr.clock.set(T0 + 60 * MIN);
    std::thread::scope(|s| {
        let job = s.spawn(|| kr.go("D-1"));
        let until = Instant::now() + Duration::from_secs(5);
        while kr.fake.requests().len() < 3 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        // The stop was written before J2's first request went out.
        assert_eq!(stops(&kr), ["new_turn"]);
        kr.tick(&kw, 61, 0);
        assert_eq!(kr.fake.requests().len(), 3, "no ping while J2 runs");
        job.join().unwrap();
    });
    kr.tick(&kw, 62, 0);
    let all = kr.events_of("ai1");
    let names: Vec<_> = all.iter().map(|(e, _)| e.as_str()).collect();
    assert_eq!(names, ["start", "stop", "start"]);
    let warm = &kr.conv("ai1", "D-1").unwrap()["keepwarm"];
    assert_eq!(warm["spent_usd"], 0.0, "the money counts from 0 again");
    assert!((warm["ceiling_usd"].as_f64().unwrap() - 0.12).abs() < 1e-9);
}

#[test]
fn kh52_a_new_model_or_tool_ends_it() {
    for change in [
        json!({ "model": "m2" }),
        json!({ "tools": ["read", "write"] }),
    ] {
        let mut kr = warm_rig(vec![read_step()], json!({ "tools": ["read"] }));
        let mut m2 = model_def(ModelKind::Anthropic, &kr.fake.url, 100_000);
        m2.id = "m2".into();
        add_model(&Models::open(kr.data().join("models.json")), m2).unwrap();
        kr.go("D-1");
        let kw = kr.kw();
        kr.tick(&kw, 0, 0);
        kr.set_config("ai1", &change);
        kr.tick(&kw, 50, 0);
        assert_eq!(stops(&kr), ["config_changed"], "{change}");
        assert_eq!(kr.fake.requests().len(), 1, "no ping");
    }
}
