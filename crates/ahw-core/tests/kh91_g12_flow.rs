//! KH-91 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B5; items 7, 29, 38, 53): the whole story.
//! J1 does the first turn and the cache is kept warm; J2 goes on from it and reads the cache;
//! the order is done and the conversation ends. The money adds up at the convention prices.
//!
//! J2 goes through `ai1` and then a second job through `end_conversation` on a source `b`
//! (the rig has no wire from an `ai` block to the end block).

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use ahw_core::ai::cost::cost_report;
use keep_rig::{read_step, warm_rig};
use serde_json::json;

#[test]
fn kh91_a_turn_pings_a_second_turn_and_the_end() {
    let mut kr = warm_rig(vec![read_step()], json!({}));
    kr.add_end("end1", "ai1", "{{in.ma}}");
    let j1 = kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    kr.tick(&kw, 50, 0);
    kr.tick(&kw, 100, 0);
    assert_eq!(kr.pings("ai1").len(), 2);

    kr.clock.set(keep_rig::T0 + 110 * keep_rig::MIN);
    let j2 = kr.go("D-1");
    assert_eq!(kr.keep_event(&j2), ("resume".into(), String::new()));
    assert_eq!(kr.of_kind(&j2, "ai_cache")[0]["cache_read"], 100_000);
    let sent = kr.fake.requests().len();

    kr.go_end("D-1");
    for m in (120..=480).step_by(10) {
        kr.tick(&kw, m, 0);
    }
    assert_eq!(kr.fake.requests().len(), sent, "no ping after the end");
    assert!(!kr.conv_path("ai1", "D-1").exists());

    let report = cost_report(&kr.wf(), 0).unwrap();
    // J1 wrote 100 000 tokens for one hour (6), J2 read them (0.3), two pings read them too.
    assert!(
        (report.by_block["ai1"].usd - (0.60 + 0.03)).abs() < 1e-9,
        "{:?}",
        report.by_block
    );
    assert!((report.keepwarm.usd - 0.06).abs() < 1e-9);
    assert!((report.total.usd - 0.69).abs() < 1e-9);
    assert!(!kr.of_kind(&j1, "ai_cache").is_empty());
}
