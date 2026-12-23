//! KH-56, KH-57 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B3; items 35, 36): the number of
//! conversations kept warm at once, and a start from the disk.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use ahw_core::ai::keep;
use ahw_core::settings::Settings;
use keep_rig::{Kr, MIN, T0, j1_step, read_step, warm_rig};
use serde_json::json;

/// Four jobs, each writing its cache, then pings that read.
fn four() -> Kr {
    let steps = vec![j1_step(), j1_step(), j1_step(), read_step()];
    warm_rig(steps, json!({ "keepwarm_breakeven": false }))
}

fn starts(kr: &Kr) -> usize {
    kr.events_of("ai1")
        .iter()
        .filter(|(e, _)| e == "start")
        .count()
}

#[test]
fn kh56_five_by_default_and_the_one_over_the_limit_says_why() {
    assert_eq!(Settings::default().keepwarm_max, 5);
    let kr = four();
    for key in ["D-1", "D-2", "D-3", "D-4"] {
        kr.go(key);
    }
    // The limit of this test is 3, one under the four chats.
    let kw = kr.kw().with_max(3);
    kr.tick(&kw, 0, 0);
    assert_eq!(starts(&kr), 3);
    let full: Vec<_> = ["D-1", "D-2", "D-3", "D-4"]
        .into_iter()
        .filter(|k| kr.conv("ai1", k).unwrap()["keepwarm"]["reason"] == "full")
        .collect();
    assert_eq!(full.len(), 1);
    let (key, others) = (
        full[0],
        ["D-1", "D-2", "D-3", "D-4"]
            .into_iter()
            .find(|k| *k != full[0])
            .unwrap(),
    );

    // One of the three is stopped by a person: the fourth is still not pinged.
    keep::delete(&kr.wf(), "ai1", others, T0).unwrap();
    for m in 1..=10 {
        kr.tick(&kw, m, 0);
    }
    assert!(kr.pings("ai1").iter().all(|p| p["key"] != key));
    // Its next turn finishes: it starts.
    kr.go(key);
    kr.tick(&kw, 11, 0);
    assert_eq!(starts(&kr), 4);
}

#[test]
fn kh56_the_number_can_be_one() {
    let kr = four();
    for key in ["D-1", "D-2"] {
        kr.go(key);
    }
    let kw = kr.kw().with_max(1);
    kr.tick(&kw, 0, 0);
    assert_eq!(starts(&kr), 1);
}

#[test]
fn kh57_a_new_keepwarm_goes_on_from_the_disk() {
    let kr = warm_rig(vec![read_step()], json!({ "keepwarm_breakeven": false }));
    kr.go("D-1");
    kr.tick(&kr.kw(), 0, 0);

    // Another start of the app, 30 minutes after the last call: the ping is at 50.
    let again = kr.kw();
    kr.tick(&again, 30, 0);
    assert_eq!(kr.fake.requests().len(), 1);
    kr.tick(&again, 50, 0);
    assert_eq!(kr.fake.requests().len(), 2);

    // 70 minutes after the last call it is cold.
    let kr = warm_rig(vec![read_step()], json!({ "keepwarm_breakeven": false }));
    kr.go("D-1");
    kr.tick(&kr.kw(), 0, 0);
    kr.tick(&kr.kw(), 70, 0);
    assert_eq!(kr.fake.requests().len(), 1);
    assert_eq!(kr.warm_reason("ai1"), "cold");

    // A module that no longer asks for it is not pinged.
    let mut kr = warm_rig(vec![read_step()], json!({}));
    kr.go("D-1");
    kr.tick(&kr.kw(), 0, 0);
    kr.set_config("ai1", &json!({ "keepwarm": false }));
    kr.tick(&kr.kw(), 50, 0);
    assert_eq!(kr.fake.requests().len(), 1);
    assert_eq!(MIN, 60_000);
}
