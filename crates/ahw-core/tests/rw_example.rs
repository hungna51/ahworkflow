//! G11 RW-32: validates and runs the `examples/8-run-workflow/` multi-workflow sample
//! containing both a cross-workflow call and a self-call with a stop condition.

use std::fs;
use std::path::PathBuf;

use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::model::Workflow;
use ahw_core::registry;
use ahw_core::types::PortTypes;

#[test]
fn rw32_example_workflows_load_validate_cross_call_and_self_loop_stop() {
    let repo_examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let main_src = repo_examples.join("8-run-workflow-main.json");
    let helper_src = repo_examples.join("8-run-workflow-helper.json");
    assert!(main_src.is_file(), "missing {}", main_src.display());
    assert!(helper_src.is_file(), "missing {}", helper_src.display());

    let tmp = tempfile::tempdir().unwrap();
    let main_dir = tmp.path().join("main");
    let helper_dir = tmp.path().join("helper");
    fs::create_dir_all(&main_dir).unwrap();
    fs::create_dir_all(&helper_dir).unwrap();
    fs::copy(&main_src, main_dir.join("workflow.json")).unwrap();
    fs::copy(&helper_src, helper_dir.join("workflow.json")).unwrap();

    let main_wf = Workflow::load(&main_dir).unwrap();
    let helper_wf = Workflow::load(&helper_dir).unwrap();
    assert!(main_wf.validate(&PortTypes::default()).is_ok());
    assert!(helper_wf.validate(&PortTypes::default()).is_ok());

    // Contains 1 cross-workflow call and 1 self-call.
    let calls: Vec<_> = main_wf
        .blocks
        .iter()
        .filter(|b| b.kind == "run_workflow")
        .collect();
    assert!(
        calls.iter().any(|b| b.config["workflow"] == "helper"),
        "expected cross-workflow call to `helper`"
    );
    assert!(
        calls.iter().any(|b| b.config["workflow"] == "__self__"),
        "expected self-call (`__self__`)"
    );

    let ctx_m = Context::new();
    let mut regs_m = registry::register_builtins(&ctx_m).unwrap();
    regs_m.push(registry::register_run_workflow(&ctx_m).unwrap());
    let eng_main = Engine::new(&main_dir, ctx_m).unwrap().keeping(regs_m);

    let ctx_h = Context::new();
    let mut regs_h = registry::register_builtins(&ctx_h).unwrap();
    regs_h.push(registry::register_run_workflow(&ctx_h).unwrap());
    let eng_helper = Engine::new(&helper_dir, ctx_h).unwrap().keeping(regs_h);

    // Kick off at `src` with `"go"`: iteration 1 calls `helper` + self-calls `"stop"`, iteration 2 hits stop branch cleanly.
    eng_main.trigger("src", Some("go"), None).unwrap();
    for _ in 0..20 {
        if eng_main.step().unwrap() == 0 {
            break;
        }
    }
    for _ in 0..20 {
        if eng_helper.step().unwrap() == 0 {
            break;
        }
    }

    assert!(
        fs::read_dir(helper_dir.join("workspaces/step"))
            .map(|rd| rd.flatten().any(|e| e.path().join("done.json").exists()))
            .unwrap_or(false),
        "helper target must receive and finish the cross-workflow job"
    );
    assert!(
        fs::read_dir(main_dir.join("workspaces/done"))
            .map(|rd| rd.flatten().any(|e| e.path().join("done.json").exists()))
            .unwrap_or(false),
        "self-call must reach the stop branch and finish cleanly"
    );
}
