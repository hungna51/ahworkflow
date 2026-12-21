//! KH-73, KH-74, KH-75 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B4; items 43, 44, N1, N2):
//! the money and the cache numbers of a `cli` model, a module that keeps nothing, and the
//! command line of a ping.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::collections::BTreeMap;

use ahw_core::ai::cost::cost_report;
use ahw_core::ai::models::{ModelDef, ModelKind, ModelOptions, Models};
use ahw_core::ai::provider::Cli;
use keep_rig::Kr;
use serde_json::{Value, json};

fn rig(over: Value) -> Kr {
    let mut cfg = json!({ "tools": null, "keep_key": "D-1" });
    cfg.as_object_mut()
        .unwrap()
        .extend(over.as_object().unwrap().clone());
    let kr = Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [{ "text": "x" }] }),
        &[("ai1", cfg)],
    );
    kr.make_cli("session", true, 100_000);
    kr
}

fn numbers(e: &Value) -> [u64; 5] {
    [
        "input",
        "cache_write",
        "cache_write_1h",
        "cache_read",
        "output",
    ]
    .map(|k| e[k].as_u64().unwrap())
}

#[test]
fn kh73_the_money_is_the_rise_of_the_total_the_cli_reports() {
    let kr = rig(json!({}));
    let usage = |read: u64, write: u64| {
        json!({ "input_tokens": 50, "cache_creation_input_tokens": write,
                "cache_read_input_tokens": read, "output_tokens": 20 })
    };
    kr.cli_replies(&[
        json!({ "usage": usage(0, 3000), "total_cost_usd": 0.10 }),
        json!({ "usage": usage(3000, 0), "total_cost_usd": 0.25 }),
    ]);
    let j1 = kr.go("một");
    let first = cost_report(&kr.wf(), 0).unwrap().total.usd;
    let j2 = kr.go("hai");
    let second = cost_report(&kr.wf(), 0).unwrap().total.usd - first;
    assert!(
        (first - 0.10).abs() < 1e-9 && (second - 0.15).abs() < 1e-9,
        "{first} {second}"
    );
    assert_eq!(
        numbers(&kr.of_kind(&j1, "ai_cache")[0]),
        [50, 3000, 0, 0, 20]
    );
    assert_eq!(kr.of_kind(&j2, "ai_cache")[0]["cache_read"], 3000);
}

#[test]
fn kh73_without_a_total_the_price_of_each_number_is_used() {
    let kr = rig(json!({}));
    let prices = ModelOptions {
        price_cache_read: Some(0.3),
        price_cache_write_5m: Some(3.75),
        price_cache_write_1h: Some(6.0),
        resume_args: ["--resume", "{session}", "--fork-session"]
            .map(str::to_owned)
            .to_vec(),
        ..ModelOptions::default()
    };
    let models = Models::open(kr.data().join("models.json"));
    models
        .save_options(&BTreeMap::from([("m1".to_owned(), prices)]))
        .unwrap();
    let usage = json!({ "input_tokens": 100, "cache_creation_input_tokens": 2000,
                        "cache_read_input_tokens": 500, "output_tokens": 40 });
    kr.cli_replies(&[json!({ "usage": usage })]);
    kr.go("một");
    let usd = cost_report(&kr.wf(), 0).unwrap().total.usd;
    assert!((usd - 0.00855).abs() < 1e-12, "{usd}");
}

#[test]
fn kh74_a_cli_that_keeps_nothing_runs_as_before() {
    let kr = rig(json!({ "keep": null, "keep_key": null, "skills": ["s1"] }));
    kr.skill("s1", "kỹ năng một");
    kr.go("một");
    kr.go("hai");
    let calls = kr.cli_calls();
    assert_eq!(calls[0]["stdin"], "kỹ năng một\n\nhỏi: một");
    assert_eq!(calls[1]["stdin"], "kỹ năng một\n\nhỏi: hai");
    assert_eq!(
        kr.cli_args(0),
        Vec::<String>::new(),
        "no flag but those of the command"
    );
    assert_eq!(kr.cli_args(1), Vec::<String>::new());
}

#[test]
fn kh75_the_ping_of_a_session_has_the_flags_of_the_turn_and_no_prompt() {
    let def = ModelDef {
        id: "c".into(),
        name: "C".into(),
        kind: ModelKind::Cli,
        model_id: "sonnet".into(),
        endpoint: "claude --allowedTools Read --output-format json -p".into(),
        key_env: String::new(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 1000,
        max_parallel: 1,
    };
    let options = ModelOptions {
        resume_args: ["--resume", "{session}", "--fork-session"]
            .map(str::to_owned)
            .to_vec(),
        ..ModelOptions::default()
    };
    let cli = Cli::from_def(&def, std::path::Path::new("."))
        .unwrap()
        .with_options(options);
    let (args, stdin) = cli.keepwarm_invocation("s-1");
    let tail = [
        "--resume",
        "s-1",
        "--fork-session",
        "--no-session-persistence",
        "-p",
        ".",
    ];
    assert!(args.windows(6).any(|w| w == tail), "{args:?}");
    assert!(
        args.windows(2).any(|w| w == ["--allowedTools", "Read"]),
        "{args:?}"
    );
    assert!(
        args.windows(2).any(|w| w == ["--output-format", "json"]),
        "{args:?}"
    );
    assert!(stdin.is_empty());
}
