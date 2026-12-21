//! KH-86 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B5; item 44): the ping of a CLI session.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use ahw_core::ai::models::ModelKind;
use keep_rig::Kr;
use serde_json::json;

fn rig(mode: &str) -> Kr {
    let kr = Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [{ "text": "x" }] }),
        &[(
            "ai1",
            json!({ "tools": null, "keepwarm": true, "keep_key": "D-1" }),
        )],
    );
    kr.make_cli(mode, true, 100_000);
    kr
}

#[test]
fn kh86_a_ping_of_the_session_and_a_miss_stops_it_after_one() {
    let kr = rig("session");
    let read = |read: u64| {
        json!({ "usage": { "input_tokens": 10, "cache_read_input_tokens": read,
                                              "output_tokens": 1 } })
    };
    // J1 reports cache; the ping reads none: a miss.
    kr.cli_replies(&[read(3000), read(0)]);
    kr.go("một");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    kr.tick(&kw, 50, 0);
    let args = kr.cli_args(1);
    let tail = [
        "--resume",
        "s-1",
        "--fork-session",
        "--no-session-persistence",
        "-p",
        ".",
    ];
    assert!(args.windows(6).any(|w| w == tail), "{args:?}");
    assert_eq!(kr.pings("ai1")[0]["result"], "miss");
    kr.tick(&kw, 100, 0);
    assert_eq!(kr.pings("ai1").len(), 1, "one ping only");
    assert!(
        kr.events_of("ai1")
            .contains(&("stop".to_owned(), "miss".to_owned()))
    );
}

#[test]
fn kh86_a_cli_that_reports_no_cache_is_only_gone_on_in() {
    let kr = rig("plain");
    kr.go("một");
    let kw = kr.kw();
    for m in 0..=480 {
        kr.tick(&kw, m, 0);
    }
    assert!(kr.events_of("ai1").iter().all(|(e, _)| e != "start"));
    assert_eq!(kr.warm_reason("ai1"), "cli_no_cache");
}
