//! KH-37, KH-38 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B2; items 15, 26, 29, 47): a turn
//! that meets a cold cache goes on and pays for the write; a summary call is costed too.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::fs;

use ahw_core::ai::cost::cost_report;
use ahw_core::ai::models::ModelKind;
use keep_rig::{HOUR, Kr};
use serde_json::{Value, json};

#[test]
fn kh37_a_cold_cache_is_paid_and_not_a_stop() {
    let step = |w: u64| json!({ "text": "x", "tokens_in": 0, "tokens_out": 0, "cache_write": w });
    let kr = Kr::new(
        ModelKind::Anthropic,
        json!({ "steps": [step(0), step(2000)] }),
        &[("ai1", json!({ "tools": null }))],
    );
    kr.convention_prices();
    kr.go("D-1");
    kr.clock.advance(2 * HOUR);
    let j2 = kr.go("D-1");
    assert_eq!(kr.keep_event(&j2).0, "resume");
    let kinds = kr.kinds(&j2);
    assert!(
        !kinds.contains(&"awaiting_approval".to_owned())
            && !kinds.contains(&"block_paused".to_owned())
    );
    assert_eq!(kr.of_kind(&j2, "ai_cache")[0]["cache_write"], 2000);
    let r = cost_report(&kr.wf(), 0).unwrap();
    assert!((r.total.usd - 0.0075).abs() < 1e-12, "{}", r.total.usd);
    let cold = kr.conv("ai1", "D-1").unwrap()["cold_write_usd"]
        .as_f64()
        .unwrap();
    assert!((cold - 0.0075).abs() < 1e-12, "{cold}");
}

#[test]
fn kh38_the_summary_call_is_logged_and_costed() {
    let step =
        |t: &str, w: u64| json!({ "text": t, "tokens_in": 0, "tokens_out": 0, "cache_write": w });
    let kr = Kr::with(
        ModelKind::Anthropic,
        json!({ "steps": [step("xong", 0), step("tóm tắt", 1000), step("xong2", 0)] }),
        &[("ai1", json!({ "tools": null }))],
        1000,
    );
    kr.convention_prices();
    kr.go("D-1");
    let mut conv = kr.conv("ai1", "D-1").unwrap();
    let turn = |n: u32| {
        [
            json!({ "role": "user", "text": format!("u{n}") }),
            json!({ "role": "assistant", "text": "b".repeat(1800), "tool_calls": [] }),
        ]
    };
    conv["turns"] = Value::Array(turn(1).into_iter().chain(turn(2)).collect());
    fs::write(kr.conv_path("ai1", "D-1"), conv.to_string()).unwrap();
    let j2 = kr.go("D-1");
    let kinds = kr.kinds(&j2);
    assert_eq!(kr.of_kind(&j2, "ai_call").len(), 2);
    for (i, k) in kinds.iter().enumerate() {
        if k == "ai_call" {
            assert_eq!(kinds[i + 1], "ai_cache", "{kinds:?}");
        }
    }
    let r = cost_report(&kr.wf(), 0).unwrap();
    assert!((r.total.usd - 0.00375).abs() < 1e-12, "{}", r.total.usd);
}
