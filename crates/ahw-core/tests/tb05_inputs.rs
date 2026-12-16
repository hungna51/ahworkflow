//! G8 B1, TB-05 to TB-08, TB-10, TB-11: the inputs a button declares and the check of what is typed (spec items 3, 4, 6, 8, 25, 29 to 31, 33).

use std::fs;
use std::path::Path;
use std::time::Duration;

use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{Choice, InputDecl, InputError, InputKind, MAX_INPUT, clip};
use ahw_core::plugin_tab::{Screen, TabError, run_screen};
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");
const T: Duration = Duration::from_secs(20);

fn cmd(mode: &[&str]) -> Vec<String> {
    std::iter::once(PLUGIN)
        .chain(mode.iter().copied())
        .map(str::to_owned)
        .collect()
}

/// Runs a command that prints `view` as it is.
fn show(dir: &Path, view: &Value, env: &ProcessEnv) -> Result<Screen, TabError> {
    // A button's program must be a file of the plugin folder.
    fs::write(dir.join("x.cmd"), "").unwrap();
    run_screen(dir, &cmd(&["tab", &view.to_string()]), &json!({}), env, T)
}

fn no_env() -> ProcessEnv {
    ProcessEnv::default()
}

/// A text screen with one button that has `inputs`.
fn button(inputs: Value) -> Value {
    json!({ "view": "text", "text": "x", "actions": [
        { "label": "Làm mới", "command": ["x.cmd"] },
        { "label": "Gửi", "command": ["x.cmd"], "inputs": inputs } ] })
}

fn decls(inputs: Value) -> Vec<InputDecl> {
    let d = tempfile::tempdir().unwrap();
    show(d.path(), &button(inputs), &no_env())
        .unwrap()
        .more
        .inputs
        .remove(1)
}

/// The reason the screen with these inputs is refused.
fn refused(inputs: Value) -> String {
    let d = tempfile::tempdir().unwrap();
    match show(d.path(), &button(inputs), &no_env()) {
        Err(TabError::Shape(why)) => why,
        other => panic!("not refused: {other:?}"),
    }
}

fn one(kind: &str, more: Value) -> Value {
    let mut o = json!({ "name": "a", "label": "A", "kind": kind });
    o.as_object_mut()
        .unwrap()
        .extend(more.as_object().cloned().unwrap());
    json!([o])
}

#[test]
fn tb_05_the_five_kinds_are_read_in_order() {
    let d = tempfile::tempdir().unwrap();
    let inputs = json!([
        { "name": "ten", "label": "Tên", "kind": "text", "default": "abc", "required": true },
        { "name": "ghi_chu", "label": "Ghi chú", "kind": "multiline" },
        { "name": "loai", "label": "Loại", "kind": "choice", "choices": ["A", "B"], "default": "B" },
        { "name": "ngay", "label": "Ngày", "kind": "date", "default": "2026-12-16" },
        { "name": "tep", "label": "Tệp", "kind": "file" },
    ]);
    let s = show(d.path(), &button(inputs), &no_env()).unwrap();
    assert_eq!(s.more.inputs.len(), 2, "one list per button");
    assert!(s.more.inputs[0].is_empty(), "the first button has no input");
    let o = &s.more.inputs[1];
    let ten: Vec<&str> = o.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(ten, ["ten", "ghi_chu", "loai", "ngay", "tep"]);
    assert_eq!(
        (o[0].label.as_str(), o[0].default.as_str(), o[0].required),
        ("Tên", "abc", true)
    );
    assert_eq!(
        (&o[0].kind, &o[1].kind),
        (&InputKind::Text, &InputKind::Multiline)
    );
    assert!(!o[1].required && o[1].default.is_empty());
    let ab = ["A", "B"]
        .map(|v| Choice {
            value: v.into(),
            label: v.into(),
        })
        .to_vec();
    assert_eq!(
        (&o[2].kind, o[2].default.as_str()),
        (&InputKind::Choice(ab), "B")
    );
    assert_eq!(
        (&o[3].kind, o[3].default.as_str()),
        (&InputKind::Date, "2026-12-16")
    );
    assert_eq!(o[4].kind, InputKind::File);
}

#[test]
fn tb_06_choices_as_strings_as_pairs_or_empty() {
    let cap = decls(one(
        "choice",
        json!({ "choices": ["A", { "value": "u1", "label": "Nguyễn Văn A" }] }),
    ));
    let want = vec![
        Choice {
            value: "A".into(),
            label: "A".into(),
        },
        Choice {
            value: "u1".into(),
            label: "Nguyễn Văn A".into(),
        },
    ];
    assert_eq!(cap[0].kind, InputKind::Choice(want));
    assert_eq!(
        decls(one("choice", json!({ "choices": [] })))[0].kind,
        InputKind::Choice(vec![])
    );
    let why = refused(one("choice", json!({ "choices": ["A"], "default": "Z" })));
    assert!(
        why.contains("actions[1].inputs[0]") && why.contains("default"),
        "{why}"
    );
}

#[test]
fn tb_07_a_wrong_declaration_refuses_the_screen_and_says_where() {
    let o = |name: &str| json!({ "name": name, "label": "L", "kind": "text" });
    let sai = [
        (one("mat-khau", json!({})), "kind"),
        (json!([o("")]), "name"),
        (json!([o("a"), o("b"), o("a")]), "inputs[2]"),
        (
            Value::Array((0..21).map(|i| o(&format!("o{i}"))).collect()),
            "20",
        ),
        (json!({ "name": "a" }), "inputs"),
    ];
    for (inputs, chua) in sai {
        let why = refused(inputs.clone());
        assert!(
            why.contains("actions[1]") && why.contains(chua),
            "{inputs}: {why}"
        );
    }
    assert_eq!(
        decls(Value::Array((0..20).map(|i| o(&format!("o{i}"))).collect())).len(),
        20
    );
}

#[test]
fn tb_08_a_date_default_must_be_a_real_date() {
    assert_eq!(
        decls(one("date", json!({ "default": "2026-12-16" })))[0].default,
        "2026-12-16"
    );
    for sai in ["16/12/2026", "2026-13-40"] {
        let why = refused(one("date", json!({ "default": sai })));
        assert!(
            why.contains("actions[1].inputs[0]") && why.contains("default"),
            "{sai}: {why}"
        );
    }
}

#[test]
fn tb_10_check_of_what_the_user_typed() {
    let decl = |kind: InputKind, required: bool| InputDecl {
        name: "a".into(),
        label: "A".into(),
        kind,
        default: String::new(),
        required,
    };
    let bat_buoc = decl(InputKind::Text, true);
    assert_eq!(bat_buoc.check(""), Err(InputError::Required));
    assert_eq!(bat_buoc.check("  \t "), Err(InputError::Required));
    assert_eq!(bat_buoc.check("x"), Ok(()));
    assert_eq!(decl(InputKind::Multiline, false).check(""), Ok(()));

    let ngay = decl(InputKind::Date, false);
    assert_eq!(ngay.check("2026-02-30"), Err(InputError::BadDate));
    assert_eq!(ngay.check("abc"), Err(InputError::BadDate));
    assert_eq!(ngay.check("2026-02-28"), Ok(()));
    assert_eq!(
        ngay.check(""),
        Ok(()),
        "empty passes when the box is not required"
    );
    assert_eq!(
        decl(InputKind::Date, true).check(""),
        Err(InputError::Required)
    );

    let chon = decl(
        InputKind::Choice(vec![Choice {
            value: "A".into(),
            label: "A".into(),
        }]),
        false,
    );
    assert_eq!(chon.check("Z"), Err(InputError::NotAChoice));
    assert_eq!((chon.check("A"), chon.check("")), (Ok(()), Ok(())));
}

#[test]
fn tb_11_text_is_cut_at_the_limit_on_a_character() {
    assert_eq!(MAX_INPUT, 100_000);
    assert_eq!(clip(&"a".repeat(MAX_INPUT + 1)).chars().count(), MAX_INPUT);
    let viet = "ế".repeat(MAX_INPUT + 5);
    let cat = clip(&viet);
    assert_eq!(cat.chars().count(), MAX_INPUT, "characters, not bytes");
    assert!(cat.chars().all(|c| c == 'ế'), "cut between characters");
    assert_eq!(clip("ngắn"), "ngắn");
}
