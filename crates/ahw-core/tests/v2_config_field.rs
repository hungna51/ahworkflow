//! V2: `ConfigField` and `defaults()` (G2 tests.md, V2-01 to V2-04).

use ahw_core::context::Context;
use ahw_core::registry::{self, ConfigField, FieldKind, PathKind, defaults, validate_config};
use serde_json::{Value, json};

fn field(key: &str, kind: FieldKind, default: Value, required: bool) -> ConfigField {
    ConfigField {
        key: key.to_owned(),
        label: key.to_uppercase(),
        help: String::new(),
        kind,
        default,
        required,
    }
}

fn choice(opts: &[&str]) -> FieldKind {
    FieldKind::Choice(opts.iter().map(|s| (*s).to_owned()).collect())
}

#[test]
fn v2_01_defaults_map_keys_to_defaults_and_null_for_required() {
    let fields = [
        field("name", FieldKind::Text, json!("x"), false),
        field("n", FieldKind::Number, json!(3), false),
        field("on", FieldKind::Bool, json!(true), false),
        field("mode", choice(&["a", "b"]), json!("a"), false),
        field("dir", FieldKind::Path(PathKind::Dir), json!(null), true),
        // A required field has no default, whatever `default` holds.
        field("cmd", FieldKind::Text, json!("ignored"), true),
    ];
    let expected = json!({
        "name": "x", "n": 3, "on": true, "mode": "a", "dir": null, "cmd": null
    });
    assert_eq!(Value::Object(defaults(&fields)), expected);
    assert!(defaults(&[]).is_empty());
}

fn rejects(f: &ConfigField, v: Value) {
    let err = f
        .validate(&v)
        .expect_err(&format!("{v} should be rejected"));
    assert_eq!(err.key, f.key);
    assert!(err.to_string().contains(&f.key), "{err}");
}

#[test]
fn v2_02_values_are_checked_by_kind() {
    let num = field("timeout_s", FieldKind::Number, json!(600), false);
    assert!(num.validate(&json!(5)).is_ok());
    assert!(num.validate(&json!(1.5)).is_ok());
    rejects(&num, json!("abc"));

    let on = field("enabled", FieldKind::Bool, json!(false), false);
    assert!(on.validate(&json!(true)).is_ok());
    rejects(&on, json!(1));

    let mode = field("mode", choice(&["each", "all"]), json!("each"), false);
    assert!(mode.validate(&json!("all")).is_ok());
    rejects(&mode, json!("some"));
    rejects(&mode, json!(1));

    let expr = field("expr", FieldKind::Expr, json!(null), true);
    assert!(expr.validate(&json!("1 + 1 == 2")).is_ok());
    rejects(&expr, json!("1 +"));
    rejects(&expr, json!(5));

    let text = field("command", FieldKind::Text, json!(null), false);
    assert!(text.validate(&json!("echo")).is_ok());
    rejects(&text, json!(5));
    let path = field("dir", FieldKind::Path(PathKind::Dir), json!(null), false);
    assert!(path.validate(&json!("C:/in")).is_ok());
    rejects(&path, json!(true));
}

#[test]
fn v2_03_required_field_left_empty_is_rejected() {
    let fields = [
        field("dir", FieldKind::Path(PathKind::Dir), json!(null), true),
        field("note", FieldKind::Text, json!(""), false),
    ];
    let none = serde_json::Map::new();
    let err = validate_config(&fields, &none).unwrap_err();
    assert_eq!(err.key, "dir");
    assert!(err.to_string().contains("dir"));

    let empty = json!({ "dir": "" });
    assert_eq!(
        validate_config(&fields, empty.as_object().unwrap())
            .unwrap_err()
            .key,
        "dir"
    );
    let null = json!({ "dir": null });
    assert_eq!(
        validate_config(&fields, null.as_object().unwrap())
            .unwrap_err()
            .key,
        "dir"
    );

    // Filled in, and an optional field left empty, both pass.
    let ok = json!({ "dir": "C:/out" });
    assert!(validate_config(&fields, ok.as_object().unwrap()).is_ok());
}

#[test]
fn v2_04_defaults_match_the_config_g1_blocks_read() {
    let ctx = Context::new();
    let _regs = registry::register_builtins(&ctx).unwrap();
    let process = [
        field("command", FieldKind::Text, json!(null), true),
        field("timeout_s", FieldKind::Number, json!(600), false),
        field("env", FieldKind::Map, json!({}), false),
    ];
    let ty = registry::get(&ctx, "process").unwrap();
    assert_eq!(defaults(&process), ty.config);

    let merge = [field(
        "mode",
        choice(&["branch", "gather"]),
        json!("branch"),
        false,
    )];
    assert_eq!(
        defaults(&merge),
        registry::get(&ctx, "merge").unwrap().config
    );
}
