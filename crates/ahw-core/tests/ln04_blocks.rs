//! G7 L1, LN-04: the `blocks` line, then `ready`, and `blocks` again on a change (spec items 4, 7, 43).

use serde_json::json;

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{ListenRig, listen_toml, scripted};

#[test]
fn ln_04_blocks_then_ready_and_blocks_again_when_a_plugin_block_changes() {
    let blocks = json!([
        { "id": "n1", "kind": "ln-nguon", "config": { "nguon": "N2" } },
        { "id": "c1", "kind": "ln-cho" },
        { "id": "t1", "kind": "ln-thuong" },
        { "id": "x", "kind": "process", "config": { "command": ["x"] } },
    ]);
    let mut rig = ListenRig::new(&listen_toml(&scripted()), &[], blocks);
    rig.host.start().unwrap();
    let got = rig.wait_received(2);
    assert_eq!(
        got[0],
        json!({ "blocks": [
            { "id": "n1", "kind": "ln-nguon", "config": { "nguon": "N2", "so": 5 } },
            { "id": "c1", "kind": "ln-cho", "config": {} },
            { "id": "t1", "kind": "ln-thuong", "config": { "tai_khoan": "AI" } },
        ] }),
        "every block of the plugin, with only the declared config keys"
    );
    assert_eq!(got[1], json!({ "ready": true }));

    rig.set_config("n1", json!({ "nguon": "N3", "so": 7 }));
    let got = rig.wait_received(3);
    assert_eq!(
        got[2]["blocks"][0],
        json!({ "id": "n1", "kind": "ln-nguon", "config": { "nguon": "N3", "so": 7 } })
    );

    rig.set_config("x", json!({ "command": ["y"] }));
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(
        rig.received().len(),
        3,
        "a block of another type tells the listener nothing"
    );
}
