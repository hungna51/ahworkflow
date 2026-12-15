//! G7 L1, LN-05: the listener's stderr goes to `runs/listen/<plugin>.log` (spec items 5, 39, N5).

use serde_json::json;

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{ListenRig, listen_toml, scripted, wait_until};

fn one() -> serde_json::Value {
    json!([{ "id": "n1", "kind": "ln-nguon" }])
}

#[test]
fn ln_05_stderr_is_logged_with_secrets_hidden() {
    let script = [
        json!({ "stderr": "xin chao" }),
        json!({ "stderr_env": "AHW_SETTING_KHOA" }),
    ];
    let rig = ListenRig::new(&listen_toml(&scripted()), &script, one());
    rig.host.start().unwrap();
    wait_until("the secret line in the log", || rig.log().contains("***"));
    let log = rig.log();
    assert!(log.contains("xin chao"), "{log}");
    assert!(!log.contains(rig::SECRET), "{log}");
}

#[test]
fn ln_05_the_log_keeps_the_newest_megabyte() {
    let script = [
        json!({ "stderr_bytes": 3_000_000 }),
        json!({ "stderr": "dong-cuoi" }),
    ];
    let rig = ListenRig::new(&listen_toml(&scripted()), &script, one());
    rig.host.start().unwrap();
    wait_until("the last line in the log", || {
        rig.log().contains("dong-cuoi")
    });
    let size = std::fs::metadata(rig.wf().join("runs/listen/p.log"))
        .unwrap()
        .len();
    assert!(size <= 1 << 20, "{size} bytes");
}
