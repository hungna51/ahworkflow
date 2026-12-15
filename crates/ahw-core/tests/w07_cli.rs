//! W-19: `ahw approve | reject | pending | cancel` do what the engine calls do.

use std::fs;
use std::process::Command;

use serde_json::json;

const AHW: &str = env!("CARGO_BIN_EXE_ahw");

fn ahw(args: &[&str]) -> (bool, String) {
    let out = Command::new(AHW).args(args).output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

#[test]
fn w07_01_cli_lists_approves_rejects_and_cancels() {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "src", "kind": "manual_input", "outputs": [{ "name": "text", "type": "json" }] },
        { "id": "ap", "kind": "approval", "inputs": [{ "name": "in", "type": "json" }],
          "outputs": [{ "name": "approved", "type": "json" }, { "name": "rejected", "type": "json" }] }
    ], "wires": [{ "from": "src.text", "to": "ap.in" }] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let dir = tmp.path().to_str().unwrap();
    let trigger = |t: &str| {
        ahw(&["trigger", dir, "src", "--text", t])
            .1
            .trim()
            .to_owned()
    };
    let (a, b, c) = (trigger("a"), trigger("b"), trigger("c"));
    while ahw(&["step", dir]).1.trim() != "stepped 0 block(s)" {}

    let (ok, list) = ahw(&["pending", dir]);
    assert!(ok);
    for j in [&a, &b, &c] {
        assert!(list.contains(j.as_str()), "{list}");
    }
    assert!(ahw(&["approve", dir, "ap", &a]).0);
    assert!(ahw(&["reject", dir, "ap", &b, "--reason", "no"]).0);
    assert!(ahw(&["cancel", dir, &c]).0);
    let (_, list) = ahw(&["pending", dir]);
    assert!(
        !list.contains(a.as_str()) && !list.contains(b.as_str()) && !list.contains(c.as_str()),
        "{list}"
    );
    assert!(ahw(&["approve", dir, "ap", &a]).1.contains("not waiting"));
}
