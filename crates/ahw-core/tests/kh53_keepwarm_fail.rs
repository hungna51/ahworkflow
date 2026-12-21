//! KH-53, KH-54, KH-55, KH-63 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B3; items 34, 36, 57,
//! Analyze 17): a ping that misses, fails, comes too late, or is refused.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::collections::BTreeMap;

use ahw_core::ai::models::{ModelOptions, Models};
use keep_rig::{Kr, read_step, warm_rig};
use serde_json::json;

fn stops(kr: &Kr) -> Vec<String> {
    let all = kr.events_of("ai1");
    all.into_iter()
        .filter(|(e, _)| e == "stop")
        .map(|(_, r)| r)
        .collect()
}

fn results(kr: &Kr) -> Vec<String> {
    kr.pings("ai1")
        .iter()
        .map(|p| p["result"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn kh53_a_ping_that_wrote_instead_of_read_stops_it() {
    let miss = json!({ "text": "p", "tokens_in": 0, "tokens_out": 0, "cache_write": 100_000 });
    let kr = warm_rig(vec![miss, read_step()], json!({}));
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    for m in [50, 100, 150] {
        kr.tick(&kw, m, 0);
    }
    assert_eq!(results(&kr), ["miss"]);
    assert_eq!(stops(&kr), ["miss"]);
}

#[test]
fn kh54_two_failed_pings_in_a_row_stop_it() {
    let boom = json!({ "status": 500 });
    let kr = warm_rig(vec![boom], json!({ "keepwarm_breakeven": false }));
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    kr.tick(&kw, 50, 0);
    assert_eq!(results(&kr), ["error"]);
    let sent = kr.fake.requests().len();
    for m in [51, 70, 99] {
        kr.tick(&kw, m, 0);
    }
    assert_eq!(
        kr.fake.requests().len(),
        sent,
        "a failed ping is not sent again at once"
    );
    kr.tick(&kw, 100, 0);
    assert_eq!(results(&kr), ["error", "error"]);
    assert_eq!(stops(&kr), ["errors"]);
}

#[test]
fn kh54_errors_not_in_a_row_do_not_stop_it() {
    let steps = vec![
        json!({ "status": 500 }),
        read_step(),
        json!({ "status": 500 }),
    ];
    let kr = warm_rig(steps, json!({ "keepwarm_breakeven": false }));
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    for n in 1..=3 {
        kr.tick(&kw, 50 * n, 0);
    }
    assert_eq!(results(&kr), ["error", "hit", "error"]);
    assert!(stops(&kr).is_empty());
}

#[test]
fn kh55_a_sleeping_machine_finds_the_cache_cold() {
    let kr = warm_rig(vec![read_step()], json!({}));
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    kr.tick(&kw, 40, 0);
    kr.tick(&kw, 130, 0);
    assert_eq!(stops(&kr), ["cold"]);
    assert_eq!(kr.fake.requests().len(), 1, "no ping");
}

#[test]
fn kh63_a_ping_has_no_thinking_and_asks_for_one_token_when_zero_is_refused() {
    let steps = vec![json!({ "status": 400 }), read_step()];
    let kr = warm_rig(steps, json!({ "keepwarm_breakeven": false }));
    let options = ModelOptions {
        reasoning_enabled: true,
        ..ModelOptions::default()
    };
    let models = Models::open(kr.data().join("models.json"));
    models
        .save_options(&BTreeMap::from([("m1".to_owned(), options)]))
        .unwrap();
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    kr.tick(&kw, 50, 0);
    kr.tick(&kw, 100, 0);
    let bodies = kr.bodies();
    // (J1 sends no `thinking`: the provider never did; out of the scope of G12, review of PR 498.)
    for ping in &bodies[1..3] {
        for k in ["thinking", "stream", "tool_choice"] {
            assert!(ping.get(k).is_none(), "{k}");
        }
    }
    assert_eq!(
        (
            bodies[1]["max_tokens"].as_u64(),
            bodies[2]["max_tokens"].as_u64()
        ),
        (Some(0), Some(1))
    );
    assert_eq!(results(&kr), ["error", "hit"]);
}
