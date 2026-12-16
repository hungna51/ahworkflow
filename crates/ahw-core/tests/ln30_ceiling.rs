//! G7 L4, LN-30 and LN-31: the ceiling of a plugin over every workflow of the app (spec items 25, 27, 48).

use ahw_core::host::Host;
use ahw_core::plugin_settings::{ceiling, set_ceiling};
use serde_json::{Value, json};

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{ListenRig, files_in, wait_until};

/// A script that sends one `job` line per key at `n1`, each with `don`.
fn jobs(keys: &[&str], don: Value) -> Vec<Value> {
    let mut script = vec![json!({ "expect": "ready" })];
    for key in keys {
        let job = json!({ "block": "n1", "key": key, "outputs": { "don": don } });
        script.push(json!({ "send": { "job": job } }));
    }
    script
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

    let at_x = |wf: &std::path::Path| {
        files_in(&wf.join("state/queues/x")) + files_in(&wf.join("state/inflight/x"))
    };
    let finished = |wf: &std::path::Path| {
        let jobs = std::fs::read_dir(wf.join("workspaces/x"))
            .into_iter()
            .flatten()
            .flatten();
        jobs.filter(|j| j.path().join("done.json").exists()).count()
    };
    let mut most = 0;
    wait_until("the four jobs to finish", || {
        most = most.max(at_x(&rig.wf()) + at_x(&second));
        finished(&rig.wf()) + finished(&second) == 4
    });
    other.stop().unwrap();
    assert!(most <= 2, "{most} jobs ran at once under a ceiling of 2");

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
