//! KH-76, KH-77, KH-78 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B5; items 52 to 54, K17):
//! the block that ends a kept conversation.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use ahw_core::context::Context;
use ahw_core::registry::{self, RunInput};
use keep_rig::{read_step, warm_rig};
use serde_json::{Map, json};

#[test]
fn kh76_the_block_has_its_ports_and_passes_the_data_on() {
    let ctx = Context::new();
    let builtins = registry::register_builtins(&ctx).unwrap();
    assert!(!registry::kinds(&ctx).contains(&"end_conversation".to_owned()));
    let _ai = registry::register_ai(&ctx).unwrap();
    let _end = registry::register_end_conversation(&ctx).unwrap();
    assert!(!builtins.is_empty());
    let ty = registry::get(&ctx, "end_conversation").unwrap();
    assert_eq!(ty.inputs, [registry::Port::new("in", "json")]);
    assert_eq!(ty.outputs, [registry::Port::new("out", "json")]);
    assert!(ty.config.contains_key("target") && ty.config.contains_key("key"));

    let dir = tempfile::tempdir().unwrap();
    let ws = dir.path().join("workspaces/end1/J1");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(
        dir.path().join("workflow.json"),
        r#"{"schema_version":1,"blocks":[],"wires":[]}"#,
    )
    .unwrap();
    let config = json!({ "target": "ai1", "key": "D-1" })
        .as_object()
        .cloned()
        .unwrap();
    let inputs: Map<_, _> = json!({ "in": { "a": 1, "b": "x" } })
        .as_object()
        .cloned()
        .unwrap();
    let out = (ty.run)(&RunInput {
        job: "J1",
        workspace: &ws,
        config: &config,
        inputs: &inputs,
    })
    .unwrap();
    assert_eq!(out["out"], json!({ "a": 1, "b": "x" }));
}

#[test]
fn kh77_a_job_through_it_ends_the_conversation_and_the_warm_keeping() {
    let mut kr = warm_rig(vec![read_step()], json!({ "keepwarm_breakeven": false }));
    kr.add_end("end1", "ai1", "{{in.ma}}");
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    kr.tick(&kw, 50, 0);
    assert_eq!(kr.pings("ai1").len(), 1);

    let job = kr.go_end("D-1");
    assert!(!kr.conv_path("ai1", "D-1").exists());
    assert!(
        kr.events_of("ai1")
            .contains(&("stop".to_owned(), "ended".to_owned()))
    );
    let sent = kr.fake.requests().len();
    kr.tick(&kw, 100, 0);
    kr.tick(&kw, 300, 0);
    assert_eq!(kr.fake.requests().len(), sent, "no ping after it");
    let ev = &kr.of_kind(&job, "ai_keep")[0];
    assert_eq!(
        (ev["action"].as_str(), ev["key"].as_str()),
        (Some("end"), Some("D-1"))
    );

    // No conversation of that key; an empty key: the job goes on, the log says why.
    let none = kr.go_end("D-9");
    assert_eq!(kr.of_kind(&none, "ai_keep")[0]["reason"], "none");
    let empty = kr.go_end("");
    assert_eq!(kr.of_kind(&empty, "ai_keep")[0]["reason"], "bad_key");
    for j in [&job, &none, &empty] {
        assert!(!kr.kinds(j).contains(&"block_paused".to_owned()));
        assert!(kr.done("end1", j));
    }
}

#[test]
fn kh78_a_target_that_is_gone_or_not_an_ai_module_ends_nothing() {
    for target in ["ai9", "a"] {
        let mut kr = warm_rig(vec![read_step()], json!({}));
        kr.add_end("end1", target, "D-1");
        kr.go("D-1");
        let job = kr.go_end("D-1");
        assert_eq!(
            kr.of_kind(&job, "ai_keep")[0]["reason"],
            "bad_target",
            "{target}"
        );
        assert!(kr.conv_path("ai1", "D-1").is_file());
        assert!(kr.done("end1", &job));
    }
}
