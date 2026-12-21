//! The Inspector's config form (G2 V27): one control per `ConfigField` of the selected block.
//! A value is written (`SetBlockConfig`) when the user commits it (leaves the box, presses Enter,
//! flips the switch), so typing is one undo step; while typing, a wrong value only shows its error.

use ahw_core::registry::{BlockType, ConfigField, FieldKind};
use dioxus::prelude::*;
use serde_json::{Map, Number, Value};

use ahw_core::ai::models::{ModelKind, Models};
use ahw_core::context::Context;

use crate::dialogs::pick_path;
use crate::strings::t;

/// The fields to show for a block of type `ty`. A key the type does not describe (a plugin's)
/// gets its control from the kind of its default value; a block whose type is not registered
/// gets one field per key of its own `config`.
pub fn form_fields(ty: Option<&BlockType>, config: &Value) -> Vec<ConfigField> {
    let infer = |v: &Value| match v {
        Value::Number(_) => FieldKind::Number,
        Value::Bool(_) => FieldKind::Bool,
        _ => FieldKind::Text,
    };
    match ty {
        Some(ty) => (ty.fields().into_iter())
            .map(|f| {
                if f.label == f.key && f.help.is_empty() {
                    ConfigField {
                        kind: infer(&f.default),
                        ..f
                    }
                } else {
                    f
                }
            })
            .collect(),
        None => (config.as_object().into_iter().flatten())
            .map(|(key, v)| ConfigField {
                key: key.clone(),
                label: key.clone(),
                help: String::new(),
                kind: infer(v),
                default: v.clone(),
                required: false,
            })
            .collect(),
    }
}

fn is_empty(v: &Value) -> bool {
    v.is_null() || v.as_str() == Some("")
}

/// The text of a stored value as the box shows it; a command list reads as words.
fn show(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(a) => (a.iter().filter_map(Value::as_str))
            .collect::<Vec<_>>()
            .join(" "),
        other => other.to_string(),
    }
}

/// `value` if it fits `f`, else the Vietnamese reason to show under the box.
pub fn check(f: &ConfigField, value: Value) -> Result<Value, String> {
    match f.validate(&value) {
        Ok(()) => Ok(value),
        Err(_) if is_empty(&value) => Err(t("config.required").to_owned()),
        Err(e) if f.kind == FieldKind::Expr => {
            Err(format!("{}: {}", t("config.bad_expr"), e.reason))
        }
        Err(_) => Err(t("config.bad_value").to_owned()),
    }
}

/// The value typed in a text box. `list`: the stored value is a command list, so the words
/// stay a list. Empty text is `null` for a number and `""` for the rest.
pub fn parse_text(f: &ConfigField, text: &str, list: bool) -> Result<Value, String> {
    let text = text.trim();
    let list = list || f.kind == FieldKind::List;
    let value = if text.is_empty() {
        if f.kind == FieldKind::Number {
            Value::Null
        } else if f.kind == FieldKind::List {
            Value::Array(Vec::new())
        } else {
            Value::String(String::new())
        }
    } else if f.kind == FieldKind::Map {
        serde_json::from_str(text).map_err(|_| t("config.bad_value").to_owned())?
    } else if f.kind == FieldKind::Number {
        let n = text.parse::<i64>().map(Number::from).ok();
        let n = n.or_else(|| text.parse::<f64>().ok().and_then(Number::from_f64));
        Value::Number(n.ok_or_else(|| t("config.not_number").to_owned())?)
    } else if list {
        // shortcut: arguments that contain spaces cannot be written, until a plugin needs it.
        Value::Array(text.split_whitespace().map(|w| w.into()).collect())
    } else {
        Value::String(text.to_owned())
    };
    check(f, value)
}

/// `parse_text` for a box whose browser `validity.badInput` is `bad_input`: a number box holding
/// unfinished text (`1e`, `-`) reports its value as empty, which must not clear the value.
pub fn parse_box(
    f: &ConfigField,
    text: &str,
    list: bool,
    bad_input: bool,
) -> Result<Value, String> {
    if bad_input {
        return Err(t("config.not_number").to_owned());
    }
    parse_text(f, text, list)
}

/// An empty value from a number box may hide unfinished text the webview did not pass on.
fn may_hide(f: &ConfigField, text: &str) -> bool {
    f.kind == FieldKind::Number && text.trim().is_empty()
}

/// Whether the box `id` holds text the browser cannot read as a number.
async fn bad_input(id: &str) -> bool {
    let js = format!("return document.getElementById({id:?})?.validity.badInput === true;");
    document::eval(&js).join::<bool>().await.unwrap_or(false)
}

/// `config` with `key` set to `value`.
pub fn with_key(config: &Value, key: &str, value: Value) -> Value {
    let mut map: Map<String, Value> = config.as_object().cloned().unwrap_or_default();
    map.insert(key.to_owned(), value);
    Value::Object(map)
}

/// Ends an edit: a wrong value shows its error and writes nothing; a right one clears the
/// draft and is handed on, unless it equals what is stored.
fn submit(
    result: Result<Value, String>,
    stored: &Value,
    mut draft: Signal<Option<String>>,
    mut error: Signal<Option<String>>,
    on_commit: EventHandler<Value>,
) {
    match result {
        Ok(v) => {
            draft.set(None);
            error.set(None);
            if &v != stored {
                on_commit.call(v);
            }
        }
        Err(e) => error.set(Some(e)),
    }
}

/// The form of block `block_id`; `on_config` gets (block id, the whole new config).
#[component]
pub fn ConfigForm(
    block_id: String,
    fields: Vec<ConfigField>,
    config: Value,
    on_config: EventHandler<(String, Value)>,
) -> Element {
    // The models a `Model` field offers, and whether the chosen one is a CLI agent, which
    // brings its own skills and tools (G4 spec B12).
    let models: Vec<ahw_core::ai::models::ModelDef> = try_use_context::<Context>()
        .and_then(|c| c.service::<Models>("ai.models"))
        .and_then(|m| m.list().ok())
        .unwrap_or_default();
    let chosen = config.get("model").and_then(Value::as_str).unwrap_or("");
    let cli = models
        .iter()
        .any(|m| m.id == chosen && m.kind == ModelKind::Cli);
    let options: Vec<(String, String)> = models.into_iter().map(|m| (m.id, m.name)).collect();
    // With "Giữ hội thoại" off the other cells of it have nothing to do (G12 item 1).
    let keep_off = fields.iter().any(|f| f.key == "keep")
        && !config.get("keep").and_then(Value::as_bool).unwrap_or(false);
    rsx! {
        div { class: "flex flex-col gap-3", "data-role": "config-form",
            h3 { class: "text-xs font-semibold text-[var(--text-muted)]", {t("config.title")} }
            if cli {
                p { class: "text-xs text-[var(--text-muted)]", "data-role": "config-cli-note", {t("config.cli_note")} }
            }
            {fields.into_iter().map(|f| {
                let (id, whole, key) = (block_id.clone(), config.clone(), f.key.clone());
                let value = config.get(&f.key).cloned().unwrap_or_else(|| {
                    if f.required {
                        Value::Null
                    } else {
                        f.default.clone()
                    }
                });
                rsx! {
                    FieldRow {
                        key: "{block_id}/{f.key}",
                        block_id: block_id.clone(),
                        off: (cli && matches!(f.key.as_str(), "skills" | "tools" | "allow_irreversible"))
                            || (keep_off && matches!(f.key.as_str(), "keep_key" | "keep_hours" | "keepwarm" | "keepwarm_cap_usd" | "keepwarm_breakeven")),
                        models: options.clone(),
                        field: f,
                        value,
                        on_commit: move |v: Value| on_config.call((id.clone(), with_key(&whole, &key, v))),
                    }
                }
            })}
        }
    }
}

#[component]
fn FieldRow(
    block_id: String,
    field: ConfigField,
    value: Value,
    on_commit: EventHandler<Value>,
    #[props(default)] models: Vec<(String, String)>,
    #[props(default)] off: bool,
) -> Element {
    let mut draft = use_signal(|| None::<String>);
    let mut error = use_signal(|| None::<String>);
    let list = value.is_array();
    let text = draft().unwrap_or_else(|| show(&value));
    // Until the user types, a stored value that does not fit (or a required one left empty) is
    // marked too.
    let problem = error().or_else(|| {
        draft()
            .is_none()
            .then(|| check(&field, value.clone()).err())
            .flatten()
    });
    let id = format!("cfg-{block_id}-{}", field.key);
    let err_id = format!("{id}-err");
    let input = "w-full rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1 disabled:cursor-not-allowed disabled:opacity-50";
    let (f, stored, box_id) = (field.clone(), value.clone(), id.clone());
    let typed = move |e: FormEvent| {
        let text = e.value();
        if !may_hide(&f, &text) {
            draft.set(Some(text.clone()));
            error.set(parse_text(&f, &text, list).err());
            return;
        }
        let (f, box_id) = (f.clone(), box_id.clone());
        spawn(async move {
            let bad = bad_input(&box_id).await;
            // Keep the draft as it was, so a re-render does not wipe the text in the box.
            if !bad {
                draft.set(Some(text.clone()));
            }
            error.set(parse_box(&f, &text, list, bad).err());
        });
    };
    let (f, stored2, box_id) = (field.clone(), stored.clone(), id.clone());
    let committed = move |e: FormEvent| {
        let text = e.value();
        if !may_hide(&f, &text) {
            submit(
                parse_text(&f, &text, list),
                &stored2,
                draft,
                error,
                on_commit,
            );
            return;
        }
        let (f, stored2, box_id) = (f.clone(), stored2.clone(), box_id.clone());
        spawn(async move {
            let bad = bad_input(&box_id).await;
            submit(
                parse_box(&f, &text, list, bad),
                &stored2,
                draft,
                error,
                on_commit,
            );
        });
    };
    let (f, stored3) = (field.clone(), stored.clone());
    let chosen = move |e: FormEvent| {
        let r = check(&f, Value::String(e.value()));
        submit(r, &stored3, draft, error, on_commit);
    };
    let (f, stored4) = (field.clone(), stored.clone());
    let flipped = move |e: FormEvent| {
        let r = check(&f, Value::Bool(e.checked()));
        submit(r, &stored4, draft, error, on_commit);
    };
    let (f, stored5) = (field.clone(), stored);
    let kind = field.kind.clone();
    let pick = move |_| {
        if let FieldKind::Path(path_kind) = f.kind
            && let Some(p) = pick_path(path_kind)
        {
            let r = parse_text(&f, &p.to_string_lossy(), false);
            submit(r, &stored5, draft, error, on_commit);
        }
    };
    let bad = problem.is_some();
    rsx! {
        div {
            class: "flex flex-col gap-1",
            "data-role": "config-field",
            "data-key": "{field.key}",
            match kind {
                FieldKind::Bool => rsx! {
                    label { class: "flex items-center gap-2",
                        input {
                            r#type: "checkbox",
                            role: "switch",
                            disabled: off,
                            id: "{id}",
                            "data-role": "config-input",
                            checked: value.as_bool().unwrap_or(false),
                            "aria-invalid": "{bad}",
                            onchange: flipped,
                        }
                        span { class: "text-xs font-semibold text-[var(--text-muted)]", {field.label.as_str()} }
                    }
                },
                FieldKind::Choice(options) => rsx! {
                    label { class: "flex flex-col gap-1", r#for: "{id}",
                        span { class: "text-xs font-semibold text-[var(--text-muted)]", {field.label.as_str()} }
                        select {
                            class: input,
                            id: "{id}",
                            "data-role": "config-input",
                            "aria-invalid": "{bad}",
                            "aria-describedby": "{err_id}",
                            onchange: chosen,
                            {options.iter().map(|o| rsx! {
                                option { key: "{o}", value: "{o}", selected: value.as_str() == Some(o.as_str()), {o.as_str()} }
                            })}
                        }
                    }
                },
                FieldKind::Model => rsx! {
                    label { class: "flex flex-col gap-1", r#for: "{id}",
                        span { class: "text-xs font-semibold text-[var(--text-muted)]", {field.label.as_str()} }
                        select {
                            class: input,
                            id: "{id}",
                            "data-role": "config-input",
                            "aria-invalid": "{bad}",
                            "aria-describedby": "{err_id}",
                            onchange: chosen,
                            option { value: "", selected: value.as_str().is_none_or(str::is_empty), {t("config.no_model")} }
                            {models.iter().map(|(mid, name)| rsx! {
                                option { key: "{mid}", value: "{mid}", selected: value.as_str() == Some(mid.as_str()), {name.as_str()} }
                            })}
                        }
                    }
                },
                other => rsx! {
                    label { class: "flex flex-col gap-1", r#for: "{id}",
                        span { class: "text-xs font-semibold text-[var(--text-muted)]", {field.label.as_str()} }
                        div { class: "flex gap-2",
                            input {
                                class: input,
                                r#type: if other == FieldKind::Number { "number" } else { "text" },
                                step: "any",
                                min: if field.key == "keep_hours" { Some("1") } else { None },
                                max: if field.key == "keep_hours" { Some("72") } else { None },
                                id: "{id}",
                                disabled: off,
                                "data-role": "config-input",
                                "aria-invalid": "{bad}",
                                "aria-describedby": "{err_id}",
                                value: "{text}",
                                oninput: typed,
                                onchange: committed,
                            }
                            if matches!(other, FieldKind::Path(_)) {
                                button {
                                    class: "shrink-0 rounded border border-[var(--border-c)] px-3 py-1 hover:bg-[var(--hover-bg)]",
                                    r#type: "button",
                                    "data-role": "config-pick",
                                    onclick: pick,
                                    {t("config.pick")}
                                }
                            }
                        }
                    }
                },
            }
            if !field.help.is_empty() {
                p { class: "text-xs text-[var(--text-muted)]", "data-role": "config-help", {field.help.as_str()} }
            }
            if let Some(msg) = problem {
                p { class: "text-xs text-[var(--err)]", role: "alert", id: "{err_id}", "data-role": "config-error", {msg} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::command::{Command, Editor};
    use ahw_core::context::Context;
    use ahw_core::model::Position;
    use ahw_core::registry::{self, PathKind};
    use ahw_core::types::PortTypes;
    use serde_json::json;

    fn field(key: &str, kind: FieldKind, default: Value, required: bool) -> ConfigField {
        ConfigField {
            key: key.to_owned(),
            label: format!("Nhãn {key}"),
            help: format!("Mô tả {key}"),
            kind,
            default,
            required,
        }
    }

    fn choice(opts: &[&str]) -> FieldKind {
        FieldKind::Choice(opts.iter().map(|s| (*s).to_owned()).collect())
    }

    #[component]
    fn Page(fields: Vec<ConfigField>, config: Value) -> Element {
        rsx! { ConfigForm { block_id: "b-1", fields, config, on_config: |_| {} } }
    }

    fn html(fields: Vec<ConfigField>, config: Value) -> String {
        let mut dom = VirtualDom::new_with_props(Page, PageProps { fields, config });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// The markup of the field row for `key`.
    fn row(html: &str, key: &str) -> String {
        let at = html
            .find(&format!("data-key=\"{key}\""))
            .unwrap_or_else(|| panic!("no row {key}"));
        let rest = &html[at..];
        let end = rest[1..]
            .find("data-role=\"config-field\"")
            .map_or(rest.len(), |n| n + 1);
        rest[..end].to_owned()
    }

    #[test]
    fn v39_01_every_kind_of_config_control_has_a_name() {
        let fields = vec![
            field("name", FieldKind::Text, json!("x"), false),
            field("n", FieldKind::Number, json!(3), false),
            field("on", FieldKind::Bool, json!(true), false),
            field("mode", choice(&["each", "all"]), json!("each"), false),
            field("dir", FieldKind::Path(PathKind::Dir), json!(""), false),
            field("expr", FieldKind::Expr, json!(""), true),
        ];
        crate::a11y::assert_controls_named(&html(fields, json!({})));
    }

    #[test]
    fn v27_01_each_kind_gets_its_own_control() {
        let fields = vec![
            field("name", FieldKind::Text, json!("x"), false),
            field("n", FieldKind::Number, json!(3), false),
            field("on", FieldKind::Bool, json!(true), false),
            field("mode", choice(&["each", "all"]), json!("each"), false),
            field("dir", FieldKind::Path(PathKind::Dir), json!(""), false),
            field("expr", FieldKind::Expr, json!(""), false),
        ];
        let config = json!({"name":"x","n":3,"on":true,"mode":"all","dir":"C:/in","expr":"1 +"});
        let h = html(fields, config);

        let text = row(&h, "name");
        assert!(text.contains("type=\"text\"") && text.contains("value=\"x\""));
        assert!(!text.contains("config-pick"));

        let num = row(&h, "n");
        assert!(num.contains("type=\"number\"") && num.contains("value=\"3\""));

        let on = row(&h, "on");
        assert!(on.contains("type=\"checkbox\"") && on.contains("role=\"switch\""));
        assert!(
            on.contains("checked") && on.contains(">Nhãn on<"),
            "labelled switch"
        );

        let mode = row(&h, "mode");
        assert!(mode.contains("<select"));
        assert_eq!(mode.matches("<option").count(), 2);
        assert!(mode.contains("value=\"each\"") && mode.contains("value=\"all\""));
        assert!(mode.contains("selected"));

        let dir = row(&h, "dir");
        assert!(dir.contains("value=\"C:/in\""), "{dir}");
        assert!(dir.contains("data-role=\"config-pick\"") && dir.contains(t("config.pick")));

        let expr = row(&h, "expr");
        assert!(expr.contains("role=\"alert\"") && expr.contains(t("config.bad_expr")));
        assert!(expr.contains("aria-invalid=\"true\""));
    }

    #[test]
    fn v27_02_labels_and_help_come_from_the_field_not_the_key() {
        let ctx = Context::new();
        let _regs = registry::register_builtins(&ctx).unwrap();
        let ty = registry::get(&ctx, "process").unwrap();
        let fields = form_fields(Some(&ty), &Value::Object(ty.config.clone()));
        assert_eq!(fields.len(), ty.config.len());
        let h = html(fields.clone(), Value::Object(ty.config.clone()));
        for f in &fields {
            assert!(h.contains(&format!(">{}<", f.label)), "{}", f.key);
            assert!(h.contains(&format!(">{}<", f.help)), "{}", f.key);
            assert!(!h.contains(&format!(">{}<", f.key)), "raw key {}", f.key);
        }
    }

    #[test]
    fn v27_03_a_wrong_value_shows_an_error_and_is_not_handed_on() {
        let num = field("n", FieldKind::Number, json!(3), false);
        assert_eq!(
            parse_text(&num, "abc", false),
            Err(t("config.not_number").into())
        );
        assert_eq!(
            parse_text(&num, "NaN", false),
            Err(t("config.not_number").into())
        );
        // `1e` or `-` in a number box reaches us as "" with `validity.badInput` set.
        assert!(may_hide(&num, ""));
        assert_eq!(
            parse_box(&num, "", false, true),
            Err(t("config.not_number").into())
        );
        assert_eq!(parse_box(&num, "", false, false), Ok(Value::Null));
        let expr = field("expr", FieldKind::Expr, json!(""), false);
        assert!(!may_hide(&expr, ""));
        let err = parse_text(&expr, "1 +", false).unwrap_err();
        assert!(err.starts_with(t("config.bad_expr")), "{err}");
        let mode = field("mode", choice(&["a", "b"]), json!("a"), false);
        assert_eq!(check(&mode, json!("c")), Err(t("config.bad_value").into()));
        // The core refuses it too: nothing reaches workflow.json.
        let (_tmp, mut ed, id, _regs) = editor();
        let err = ed.apply(Command::SetBlockConfig {
            id,
            config: json!({"command": null, "timeout_s": "abc"}),
        });
        assert!(err.is_err());
    }

    /// An editor over a workflow with one `process` block.
    fn editor() -> (tempfile::TempDir, Editor, String, impl Sized) {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("workflow.json"),
            r#"{"schema_version":1,"blocks":[]}"#,
        )
        .unwrap();
        let ctx = Context::new();
        // Dropping the registrations would unregister the types.
        let regs = registry::register_builtins(&ctx).unwrap();
        let mut ed = Editor::open(tmp.path(), ctx, PortTypes::default()).unwrap();
        ed.apply(Command::AddBlock {
            kind: "process".to_owned(),
            position: Position { x: 0.0, y: 0.0 },
        })
        .unwrap();
        let id = ed.workflow().blocks[0].id.clone();
        (tmp, ed, id, regs)
    }

    #[test]
    fn v27_04_a_right_value_is_one_set_block_config_with_that_key() {
        let timeout = field("timeout_s", FieldKind::Number, json!(600), false);
        assert_eq!(parse_text(&timeout, " 90 ", false), Ok(json!(90)));
        assert_eq!(parse_text(&timeout, "1.5", false), Ok(json!(1.5)));
        let command = field("command", FieldKind::Text, json!(null), true);
        assert_eq!(
            parse_text(&command, "python run.py", false),
            Ok(json!("python run.py"))
        );
        // A command list stays a list.
        assert_eq!(
            parse_text(&command, "python  run.py", true),
            Ok(json!(["python", "run.py"]))
        );
        let (_tmp, mut ed, id, _regs) = editor();
        let whole = with_key(&ed.workflow().blocks[0].config, "timeout_s", json!(90));
        assert_eq!(whole, json!({"command": null, "timeout_s": 90, "env": {}}));
        ed.apply(Command::SetBlockConfig { id, config: whole })
            .unwrap();
        assert_eq!(ed.workflow().blocks[0].config["timeout_s"], json!(90));
        // Committing once (on leaving the box) is one undo step, however long the typing was.
        assert!(ed.undo().unwrap());
        assert_eq!(ed.workflow().blocks[0].config["timeout_s"], json!(600));
        assert_eq!(ed.workflow().blocks.len(), 1, "the block itself stays");
    }

    #[test]
    fn v27_04_the_same_value_is_not_handed_on() {
        let f = field("n", FieldKind::Number, json!(3), false);
        let stored = json!(3);
        assert_eq!(parse_text(&f, "3", false).as_ref(), Ok(&stored));
    }

    #[test]
    fn v27_05_a_required_field_left_empty_is_marked() {
        let fields = vec![field("command", FieldKind::Text, json!(null), true)];
        for config in [json!({}), json!({"command": null}), json!({"command": ""})] {
            let h = html(fields.clone(), config);
            let r = row(&h, "command");
            assert!(r.contains("aria-invalid=\"true\""), "{r}");
            assert!(r.contains("role=\"alert\"") && r.contains(t("config.required")));
        }
        let h = html(fields.clone(), json!({"command": "echo"}));
        assert!(!row(&h, "command").contains("role=\"alert\""));
        // Emptying it later is refused with the same reason.
        assert_eq!(
            parse_text(&fields[0], "  ", false),
            Err(t("config.required").into())
        );
        let optional = field("note", FieldKind::Text, json!(""), false);
        assert_eq!(parse_text(&optional, "", false), Ok(json!("")));
    }

    #[test]
    fn v27_06_a_plugin_key_without_description_takes_its_kind_from_the_default() {
        let config = json!({"name": "x", "count": 2, "flag": true});
        let fields = form_fields(None, &config);
        let kind = |k: &str| fields.iter().find(|f| f.key == k).unwrap().kind.clone();
        assert_eq!(kind("name"), FieldKind::Text);
        assert_eq!(kind("count"), FieldKind::Number);
        assert_eq!(kind("flag"), FieldKind::Bool);
        let h = html(fields, config);
        assert!(row(&h, "count").contains("type=\"number\""));
        assert!(row(&h, "flag").contains("role=\"switch\""));
        assert!(row(&h, "name").contains("type=\"text\""));

        // A registered type with an undescribed key gets the same treatment.
        let ty = registry::BlockType {
            kind: "plug".to_owned(),
            inputs: vec![],
            outputs: vec![],
            config: json!({"retries": 3, "loud": false})
                .as_object()
                .unwrap()
                .clone(),
            run: std::sync::Arc::new(|_| Ok(Map::new())),
        };
        let fields = form_fields(Some(&ty), &Value::Object(ty.config.clone()));
        let kind = |k: &str| fields.iter().find(|f| f.key == k).unwrap().kind.clone();
        assert_eq!(kind("retries"), FieldKind::Number);
        assert_eq!(kind("loud"), FieldKind::Bool);
    }
}

/// G7 L5, LN-33 (docs/specs/G7-tien-trinh-nghe-cua-plugin/tests.md).
#[cfg(test)]
mod g7_tests {
    use super::*;
    use ahw_core::command::{Command, Editor};
    use ahw_core::model::Position;
    use ahw_core::registry;
    use ahw_core::types::PortTypes;
    use serde_json::json;

    const G7_PLUGIN: &str = r#"
    [listen]
    command = ["nghe.exe", "listen"]
    
    [[block]]
    kind = "ln-nguon"
    source = true
    outputs = [{ name = "don", type = "json" }]
    config = { nguon = "N1", so = 5, bat = true }
    
    [[block]]
    kind = "ln-cho"
    wait = true
    inputs = [{ name = "in", type = "json" }]
    outputs = [{ name = "out", type = "json" }]
    
    [[block]]
    kind = "ln-thuong"
    command = ["x"]
    inputs = [{ name = "in", type = "json" }]
    "#;

    /// The listening test plugin, loaded into `ctx` from a temp folder.
    fn plugin(ctx: &Context) -> (tempfile::TempDir, Vec<ahw_core::context::Registration>) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plugin.toml"), G7_PLUGIN).unwrap();
        let regs = ahw_core::plugin::load_info(ctx, &dir).unwrap().regs;
        (tmp, regs)
    }

    #[component]
    fn Page(fields: Vec<ConfigField>, config: Value) -> Element {
        rsx! { ConfigForm { block_id: "n1", fields, config, on_config: |_| {} } }
    }

    fn row(html: &str, key: &str) -> String {
        let at = html
            .find(&format!("data-key=\"{key}\""))
            .unwrap_or_else(|| panic!("no row {key}"));
        let rest = &html[at..];
        let end = rest[1..]
            .find("data-role=\"config-field\"")
            .map_or(rest.len(), |n| n + 1);
        rest[..end].to_owned()
    }

    #[test]
    fn ln_33_a_source_block_has_the_limit_box_and_a_box_per_declared_key() {
        let ctx = Context::new();
        let (_tmp, _regs) = plugin(&ctx);
        let ty = registry::get(&ctx, "ln-nguon").unwrap();
        let fields = form_fields(Some(&ty), &json!({}));
        let kind_of = |key: &str| fields.iter().find(|f| f.key == key).map(|f| f.kind.clone());
        let limit = fields.iter().find(|f| f.key == "max_in_flight").unwrap();
        assert_eq!(limit.label, "Số job chạy cùng lúc tối đa");
        assert_eq!(limit.kind, FieldKind::Number);
        assert_eq!(kind_of("nguon"), Some(FieldKind::Text));
        assert_eq!(kind_of("so"), Some(FieldKind::Number));
        assert_eq!(kind_of("bat"), Some(FieldKind::Bool));
        assert_eq!(kind_of("command"), None, "a source block runs no command");

        let config = json!({ "max_in_flight": 1, "nguon": "N1", "so": 5, "bat": true });
        let mut dom = VirtualDom::new_with_props(Page, PageProps { fields, config });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        let limit = row(&h, "max_in_flight");
        assert!(
            limit.contains("Số job chạy cùng lúc tối đa") && limit.contains("type=\"number\""),
            "{limit}"
        );
        assert!(row(&h, "nguon").contains("type=\"text\""));
        assert!(row(&h, "so").contains("type=\"number\""));
        assert!(row(&h, "bat").contains("type=\"checkbox\""));
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn ln_33_changing_one_box_writes_that_key_and_is_one_undo_step() {
        let ctx = Context::new();
        let (_plugin, _regs) = plugin(&ctx);
        let tmp = tempfile::tempdir().unwrap();
        let flow = json!({ "schema_version": 1, "blocks": [], "wires": [] });
        std::fs::write(tmp.path().join("workflow.json"), flow.to_string()).unwrap();
        let mut ed = Editor::open(tmp.path(), ctx.clone(), PortTypes::default()).unwrap();
        let position = Position { x: 0.0, y: 0.0 };
        ed.apply(Command::AddBlock {
            kind: "ln-nguon".to_owned(),
            position,
        })
        .unwrap();
        let id = ed.workflow().blocks[0].id.clone();

        let ty = registry::get(&ctx, "ln-nguon").unwrap();
        let fields = form_fields(Some(&ty), &ed.workflow().blocks[0].config);
        let so = fields.iter().find(|f| f.key == "so").unwrap();
        let value = parse_text(so, "9", false).unwrap();
        let whole = with_key(&ed.workflow().blocks[0].config, "so", value);
        ed.apply(Command::SetBlockConfig { id, config: whole })
            .unwrap();
        let config = &ed.workflow().blocks[0].config;
        assert_eq!(
            (&config["so"], &config["nguon"], &config["max_in_flight"]),
            (&json!(9), &json!("N1"), &json!(1))
        );
        assert!(ed.undo().unwrap());
        assert_eq!(ed.workflow().blocks[0].config["so"], json!(5));
        assert_eq!(
            ed.workflow().blocks.len(),
            1,
            "one step: the block itself stays"
        );
    }
}
