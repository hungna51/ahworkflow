//! G7 L4, LN-30 and LN-31: the ceiling of a plugin over every workflow of the app (spec items 25, 27, 48).

use ahw_core::host::Host;
use ahw_core::plugin_settings::{ceiling, set_ceiling};
use serde_json::{Value, json};

use crate::plugin_rig as rig;
use rig::{ListenRig, wait_until};

/// A script that sends one `job` line per key at `n1`, each with `don`.
fn jobs(keys: &[&str], don: Value) -> Vec<Value> {
    let mut script = vec![json!({ "expect": "ready" })];
    for key in keys {
        let job = json!({ "block": "n1", "key": key, "outputs": { "don": don } });
        script.push(json!({ "send": { "job": job } }));
    }
    script
}

/// When each job of the workflow in `wf` came to `block` and when it was done there, in ms.
fn spans(wf: &std::path::Path, block: &str) -> Vec<(u64, u64)> {
    use ahw_core::events::{EventKind, read};
    let jobs = std::fs::read_dir(wf.join("workspaces").join(block)).unwrap();
    jobs.map(|j| {
        let job = j.unwrap().file_name().into_string().unwrap();
        let events = read(wf, &job).unwrap();
        let at = |kind: EventKind| {
            let hit = events.iter().find(|e| e.block == block && e.kind == kind);
            hit.unwrap_or_else(|| panic!("{job}: no {kind:?}")).time_ms
        };
        (at(EventKind::Queued), at(EventKind::Finished))
    })
    .collect()
}

#[test]
fn ln_30_two_workflows_share_the_ceiling_of_the_plugin() {
    let script = jobs(&["k1", "k2"], json!(1));
    let rig = ListenRig::limited(&script, &["sleep", "1"], json!({ "max_in_flight": 2 }));
    assert_eq!(
        ceiling(&rig.plugin_dir()),
        3,
        "nothing saved: the ceiling is 3"
    );
    set_ceiling(&rig.plugin_dir(), 2).unwrap();
    assert_eq!(ceiling(&rig.plugin_dir()), 2);
    let _limits = ahw_core::plugin_limits::provide(&rig.ctx);

    // A second workflow, the same as the first, run in the same context.
    let second = rig.tmp.path().join("wf2");
    std::fs::create_dir_all(&second).unwrap();
    std::fs::copy(rig.wf().join("workflow.json"), second.join("workflow.json")).unwrap();
    let other = Host::new(&second, rig.ctx.clone());
    rig.host.start().unwrap();
    other.start().unwrap();

    let finished = |wf: &std::path::Path| {
        let jobs = std::fs::read_dir(wf.join("workspaces/x"))
            .into_iter()
            .flatten()
            .flatten();
        jobs.filter(|j| j.path().join("done.json").exists()).count()
    };
    wait_until("the four jobs to finish", || {
        finished(&rig.wf()) + finished(&second) == 4
    });
    other.stop().unwrap();
    // From the times the engine wrote: counting files folder by folder while jobs move sees one
    // that just ended next to the one let in for it.
    let ran: Vec<(u64, u64)> = [rig.wf(), second]
        .iter()
        .flat_map(|wf| spans(wf, "x"))
        .collect();
    assert_eq!(ran.len(), 4, "{ran:?}");
    let most = (ran.iter())
        .map(|a| ran.iter().filter(|b| b.0 <= a.0 && a.0 < b.1).count())
        .max();
    assert_eq!(most, Some(2), "jobs at once under a ceiling of 2: {ran:?}");

    let start = rig.starts().remove(0);
    let names: Vec<&String> = start["settings"].as_object().unwrap().keys().collect();
    assert!(
        !names.iter().any(|n| n.contains("MAX_IN_FLIGHT")),
        "the ceiling is not a setting of the plugin: {names:?}"
    );
}

#[test]
fn ln_31_under_a_full_ceiling_one_source_block_keeps_its_order() {
    let keys = ["k1", "k2", "k3"];
    let config = json!({ "max_in_flight": 3 });
    let rig = ListenRig::limited(&jobs(&keys, json!(1)), &["sleep", "0.3"], config);
    set_ceiling(&rig.plugin_dir(), 1).unwrap();
    let _limits = ahw_core::plugin_limits::provide(&rig.ctx);
    rig.host.start().unwrap();
    wait_until("the three jobs to finish", || {
        keys.iter()
            .all(|k| rig.job_of(k).is_some_and(|j| rig.done("x", &j)))
    });
    let ran: Vec<(u64, u64)> = (keys.iter())
        .map(|k| rig.ran("x", &rig.job_of(k).unwrap()))
        .collect();
    assert!(
        ran[0].1 <= ran[1].0 && ran[1].1 <= ran[2].0,
        "in the order they came: {ran:?}"
    );
}
