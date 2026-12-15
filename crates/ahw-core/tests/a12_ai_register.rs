//! A-12 (docs/specs/G4-phong-ai-model/tests.md): the `ai` block type is
//! registered like `approval`, with ports `in` and `out`, its config defaults,
//! and fields that `FieldKind::Model` and `FieldKind::List` describe well
//! enough to build a form. Older blocks do not change.

use ahw_core::context::Context;
use ahw_core::registry::{self, FieldKind};
use serde_json::json;

fn ctx() -> (Context, Vec<ahw_core::context::Registration>) {
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_approval(&ctx).unwrap());
    regs.push(registry::register_ai(&ctx).unwrap());
    (ctx, regs)
}

#[test]
fn a12_01_ai_is_a_registered_kind_with_in_and_out_ports() {
    let (ctx, _r) = ctx();
    assert!(registry::kinds(&ctx).contains(&"ai".to_owned()));
    let ty = registry::get(&ctx, "ai").unwrap();
    assert_eq!(ty.inputs, [registry::Port::new("in", "json")]);
    assert_eq!(ty.outputs, [registry::Port::new("out", "json")]);
}

#[test]
fn a12_02_config_defaults_match_the_plan() {
    let (ctx, _r) = ctx();
    let c = &registry::get(&ctx, "ai").unwrap().config;
    assert_eq!(c["model"], json!(null));
    assert_eq!(c["prompt"], json!(null));
    assert_eq!(c["skills"], json!([]));
    assert_eq!(c["tools"], json!([]));
    assert_eq!(c["allow_irreversible"], json!([]));
    assert_eq!(c["max_steps"], json!(20));
    assert_eq!(c["timeout_s"], json!(600));
}

#[test]
fn a12_03_model_and_list_describe_the_form_and_check_values() {
    let (ctx, _r) = ctx();
    let fields = registry::get(&ctx, "ai").unwrap().fields();
    let f = |k: &str| fields.iter().find(|f| f.key == k).unwrap();
    assert_eq!(f("model").kind, FieldKind::Model);
    assert!(f("model").required && f("prompt").required);
    for k in ["skills", "tools", "allow_irreversible"] {
        assert_eq!(f(k).kind, FieldKind::List, "{k}");
        assert!(!f(k).required, "{k}");
        assert!(f(k).validate(&json!(["a", "b"])).is_ok());
        assert!(f(k).validate(&json!([])).is_ok());
        assert!(f(k).validate(&json!("a")).is_err());
        assert!(f(k).validate(&json!([1])).is_err());
    }
    assert!(f("model").validate(&json!("gpt-4o")).is_ok());
    assert!(f("model").validate(&json!(5)).is_err());
    assert!(
        f("model").validate(&json!(null)).is_err(),
        "no model chosen"
    );
    // Every field has a Vietnamese label and help.
    for field in &fields {
        assert!(!field.help.is_empty(), "{}", field.key);
        assert_ne!(field.label, field.key, "{}", field.key);
    }
}

#[test]
fn a12_04_ai_twice_is_refused_and_older_blocks_are_unchanged() {
    let (ctx, _r) = ctx();
    assert!(registry::register_ai(&ctx).is_err());
    let kinds = registry::kinds(&ctx);
    for k in [
        "manual_input",
        "folder_watch",
        "process",
        "if",
        "split",
        "merge",
        "write_files",
        "approval",
    ] {
        assert!(kinds.contains(&k.to_owned()), "{k}");
    }
    // The G1 set is still what register_builtins alone gives.
    let plain = Context::new();
    let _g = registry::register_builtins(&plain).unwrap();
    assert!(!registry::kinds(&plain).contains(&"ai".to_owned()));
    let prompt = registry::get(&ctx, "approval").unwrap().fields();
    assert_eq!(prompt[0].kind, FieldKind::Text);
}
