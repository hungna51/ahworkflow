//! The engine calls the app makes through `Host` (approve, reject, cancel, pending) do what
//! the `Engine` ones do, with the engine stopped (docs/specs/G3-tool-duyet-tay, B14).

use std::fs;

use ahw_core::engine::Engine;
use ahw_core::events::{self, EventKind};
use ahw_core::host::Host;
use serde_json::json;

fn waiting() -> (tempfile::TempDir, Vec<String>) {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "src", "kind": "manual_input", "outputs": [{ "name": "text", "type": "json" }] },
        { "id": "ap", "kind": "approval", "inputs": [{ "name": "in", "type": "json" }],
          "outputs": [{ "name": "approved", "type": "json" }, { "name": "rejected", "type": "json" }] }
    ], "wires": [{ "from": "src.text", "to": "ap.in" }] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let engine = Engine::open(tmp.path()).unwrap();
    let jobs = (0..3)
        .map(|i| engine.trigger("src", Some(&i.to_string()), None).unwrap())
        .collect();
    while engine.step().unwrap() > 0 {}
    (tmp, jobs)
}

#[test]
fn w05_08_host_approve_reject_cancel_and_pending_match_the_engine() {
    let (tmp, jobs) = waiting();
    let host = Host::open(tmp.path()).unwrap();
    assert_eq!(host.pending().unwrap().len(), 3);

    host.approve("ap", &jobs[0]).unwrap();
    host.reject("ap", &jobs[1], Some("sai")).unwrap();
    assert_eq!(host.cancel(&jobs[2]).unwrap(), 1);
    assert!(host.pending().unwrap().is_empty());

    let kinds = |j: &str| -> Vec<EventKind> {
        events::read(tmp.path(), j)
            .unwrap()
            .into_iter()
            .map(|e| e.kind)
            .collect()
    };
    assert!(kinds(&jobs[0]).contains(&EventKind::Approved {
        by: "user".to_owned()
    }));
    assert!(kinds(&jobs[1]).contains(&EventKind::Rejected {
        by: "user".to_owned(),
        reason: "sai".to_owned()
    }));
    assert!(
        kinds(&jobs[2])
            .iter()
            .any(|k| matches!(k, EventKind::Cancelled { .. }))
    );

    // A job decided twice, or one that was never waiting, is refused.
    let err = host.approve("ap", &jobs[0]).unwrap_err().to_string();
    assert!(err.contains("not waiting"), "{err}");
    assert!(host.reject("ap", "nope", None).is_err());
}
