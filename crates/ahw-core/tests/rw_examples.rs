//! G11 B3: the `run_workflow` example in `examples/` loads, calls another workflow once and
//! calls itself once, then stops cleanly (tests.md RW-32).

use std::fs;
use std::path::{Path, PathBuf};

use ahw_core::model::Workflow;

#[path = "support/rw_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::*;

const EXAMPLE: &str = "8-goi-workflow";
/// The folder name the example's `run_workflow` module names, and the example's subfolder.
const CALLEE: &str = "duoc-goi";

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(EXAMPLE)
}

/// Both workflows of the example, side by side in the rig's data folder.
fn setup(r: &Rig) {
    for (from, to) in [
        (example().join("workflow.json"), "wfa"),
        (example().join(CALLEE).join("workflow.json"), CALLEE),
    ] {
        let dir = r.dir(to);
        fs::create_dir_all(&dir).unwrap();
        fs::copy(from, dir.join("workflow.json")).unwrap();
    }
}

fn calls(dir: &Path) -> Vec<(String, String)> {
    let wf = Workflow::load(dir).unwrap();
    let mut found = Vec::new();
    for b in wf.blocks.iter().filter(|b| b.kind == "run_workflow") {
        let text = |k: &str| b.config[k].as_str().unwrap().to_owned();
        found.push((text("workflow"), text("block")));
    }
    found
}

#[test]
fn rw_32_example_loads_calls_another_workflow_and_itself_then_stops() {
    let r = Rig::new();
    setup(&r);
    let (a, callee) = (r.dir("wfa"), r.dir(CALLEE));
    // Loads, with one call to the other workflow and one to itself.
    let found = calls(&a);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.contains(&(CALLEE.to_owned(), "src".to_owned())));
    assert!(found.contains(&("__self__".to_owned(), "src".to_owned())));
    Workflow::load(&callee).unwrap();

    let e = r.engine("wfa");
    // The call to the other workflow makes one job there.
    e.trigger("src", Some("sang"), None).unwrap();
    assert_eq!(drain_err(&e), None);
    assert_eq!(queued(&callee, "src").len(), 1);

    // The call to itself makes one more job at `src`, which takes the way out and ends at
    // `done`; the caller's own job does not reach `done`.
    e.trigger("src", Some("vong"), None).unwrap();
    assert_eq!(drain_err(&e), None);
    assert!(queued(&a, "src").is_empty());
    let finished = fs::read_dir(a.join("workspaces/done"))
        .unwrap()
        .filter(|d| d.as_ref().unwrap().path().join("done.json").exists())
        .count();
    assert_eq!(finished, 1);
}
