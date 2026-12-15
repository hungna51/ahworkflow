//! G7 L1, LN-02 and LN-03: when a listener runs and what it is started with (spec items 2, 3, 38).

use serde_json::json;

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{ListenRig, alive, listen_toml, scripted, wait_until};

fn three() -> serde_json::Value {
    json!([
        { "id": "n1", "kind": "ln-nguon" },
        { "id": "n2", "kind": "ln-nguon" },
        { "id": "t1", "kind": "ln-thuong" },
    ])
}

#[test]
fn ln_02_three_blocks_of_the_plugin_make_one_listener() {
    let rig = ListenRig::new(&listen_toml(&scripted()), &[], three());
    rig.host.start().unwrap();
    assert!(alive(rig.pid(1)));
    rig.wait_received(2);
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(rig.starts().len(), 1, "exactly one listener");
}

#[test]
fn ln_02_the_listener_follows_the_first_and_the_last_block() {
    let blocks = json!([{ "id": "a", "kind": "manual_input" }]);
    let mut rig = ListenRig::new(&listen_toml(&scripted()), &[], blocks);
    rig.host.start().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(
        rig.starts().is_empty(),
        "no block of the plugin, no listener"
    );

    let id = rig.add("ln-nguon");
    let pid = rig.pid(1);
    assert!(alive(pid), "the first block starts the listener");

    rig.remove(&id);
    wait_until("the listener to stop", || !alive(pid));
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(rig.starts().len(), 1);
    assert_eq!(rig.host.status(), ahw_core::host::Status::Running);
}

#[test]
fn ln_02_a_plugin_without_listen_never_has_a_listener() {
    // Only an ordinary block: a source or wait block needs `[listen]` to load at all.
    let toml = format!(
        "[[block]]\nkind = \"ln-thuong\"\ncommand = ['{}', 'echo']\n",
        rig::TEST_PLUGIN
    );
    let rig = ListenRig::new(&toml, &[], json!([{ "id": "t1", "kind": "ln-thuong" }]));
    rig.host.start().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(rig.starts().is_empty());
    assert!(!rig.wf().join("runs/listen").exists());
    assert_eq!(rig.host.status(), ahw_core::host::Status::Running);
}

#[test]
fn ln_03_the_listener_gets_the_settings_and_runs_in_the_plugin_folder() {
    let rig = ListenRig::new(&listen_toml(&scripted()), &[], three());
    rig.host.start().unwrap();
    rig.pid(1);
    let start = rig.starts().remove(0);
    assert_eq!(start["settings"]["AHW_SETTING_TEN"], "abc");
    assert_eq!(
        start["settings"]["AHW_SETTING_KHOA"],
        rig::SECRET,
        "the secret too"
    );
    let cwd = std::path::PathBuf::from(start["cwd"].as_str().unwrap());
    assert_eq!(
        cwd.canonicalize().unwrap(),
        rig.plugin_dir().canonicalize().unwrap()
    );
}
