//! G7 L1, LN-08: a listener that ends by itself pauses the plugin's blocks and nothing else (spec items 9, 40, N1).

use ahw_core::engine::BlockState;
use ahw_core::events::EventKind;
use ahw_core::host::Status;
use serde_json::json;

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{ListenRig, listen_toml, scripted, wait_until};

fn blocks() -> serde_json::Value {
    json!([
        { "id": "n1", "kind": "ln-nguon" },
        { "id": "c1", "kind": "ln-cho" },
        { "id": "t1", "kind": "ln-thuong" },
        { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
    ])
}

fn exits(code: u64) -> [serde_json::Value; 3] {
    [
        json!({ "expect": "ready" }),
        json!({ "stderr": "hong roi" }),
        json!({ "exit": code }),
    ]
}

fn error_of(rig: &ListenRig, block: &str) -> Option<String> {
    match rig.state(block) {
        BlockState::PausedError { error } => Some(error),
        _ => None,
    }
}

fn wait_paused(rig: &ListenRig) -> String {
    wait_until("the plugin's blocks to pause", || {
        ["n1", "c1", "t1"]
            .iter()
            .all(|b| error_of(rig, b).is_some())
    });
    error_of(rig, "n1").unwrap()
}

#[test]
fn ln_08_exit_3_pauses_the_plugins_blocks_and_one_resume_brings_all_back() {
    let rig = ListenRig::new(&listen_toml(&scripted()), &exits(3), blocks());
    rig.host.start().unwrap();
    let error = wait_paused(&rig);
    assert!(
        error.contains("mã thoát 3") && error.contains("hong roi"),
        "{error}"
    );
    assert_eq!(error_of(&rig, "t1").unwrap(), error);
    assert_eq!(
        rig.state("a"),
        BlockState::Running,
        "a block of another type runs on"
    );
    // The event follows the pauses, so it may be a moment behind them.
    wait_until("ListenerExited", || {
        rig.events.lock().unwrap().iter().any(|e| {
            matches!(&e.kind, EventKind::ListenerExited { plugin, error: why } if plugin == "p" && *why == error)
        })
    });

    // The engine and the other blocks carry on.
    let job = rig.host.trigger("a", Some("x"), &[]).unwrap().remove(0);
    let done = rig.wf().join("workspaces/a").join(&job).join("done.json");
    wait_until("block a to run its job", || done.exists());
    assert_eq!(rig.host.status(), Status::Running);
    assert_eq!(rig.starts().len(), 1, "no restart by itself");

    rig.script(&[]);
    rig.host.resume("c1").unwrap();
    rig.pid(2);
    wait_until("every block of the plugin to run again", || {
        ["n1", "c1", "t1"]
            .iter()
            .all(|b| rig.state(b) == BlockState::Running)
    });
}

#[test]
fn ln_08_exit_0_pauses_them_too() {
    let rig = ListenRig::new(&listen_toml(&scripted()), &exits(0), blocks());
    rig.host.start().unwrap();
    let error = wait_paused(&rig);
    assert!(error.contains("mã thoát 0"), "{error}");
    assert_eq!(rig.host.status(), Status::Running);
}

#[test]
fn ln_08_a_listen_command_that_does_not_exist_counts_as_an_exit() {
    let toml = listen_toml("[listen]\ncommand = ['khong-co-chuong-trinh-nay.exe']\n");
    let rig = ListenRig::new(&toml, &[], blocks());
    rig.host.start().unwrap();
    let error = wait_paused(&rig);
    assert!(error.contains("khong-co-chuong-trinh-nay.exe"), "{error}");
    assert_eq!(rig.host.status(), Status::Running);
    wait_until("ListenerExited", || {
        let events = rig.events.lock().unwrap();
        events
            .iter()
            .any(|e| matches!(e.kind, EventKind::ListenerExited { .. }))
    });
}

#[test]
fn ln_08_the_next_run_brings_back_only_the_blocks_the_listener_paused() {
    let rig = ListenRig::new(&listen_toml(&scripted()), &exits(3), blocks());
    rig.host.start().unwrap();
    wait_paused(&rig);
    // Paused for another reason: by hand.
    rig.host.pause("c1").unwrap();
    rig.host.stop().unwrap();

    rig.script(&[]);
    rig.host.start().unwrap();
    rig.pid(2);
    wait_until("n1 and t1 to run again", || {
        rig.state("n1") == BlockState::Running && rig.state("t1") == BlockState::Running
    });
    assert_eq!(rig.state("c1"), BlockState::PausedManual);
}
