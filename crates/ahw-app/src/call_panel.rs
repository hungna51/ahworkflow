//! The panel of a `run_workflow` module (G11): which workflow and module it calls, which of
//! the module's ports get the data and the files, and how many calls deep a job may go. The
//! facts come from the workflow folders beside this one, read each time the panel is drawn.

use std::path::{Path, PathBuf};

use ahw_core::catalog;
use ahw_core::engine::calling::SELF;
use ahw_core::model::{self, Block, Workflow};
use dioxus::prelude::*;
use serde_json::{Value, json};

use crate::strings::{kind_label, t};

/// One entry of a list box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// What the panel shows for a `config`.
#[derive(Debug, Default, PartialEq)]
pub struct CallView {
    pub workflows: Vec<Choice>,
    pub blocks: Vec<Choice>,
    /// The ports of the target that take a value (json or text), and those that take files.
    pub data_ports: Vec<Choice>,
    pub files_ports: Vec<Choice>,
    pub warnings: Vec<String>,
}

fn text<'a>(config: &'a Value, key: &str) -> &'a str {
    config.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// The folder of workflow `name` seen from `dir`: `dir` itself for the workflow of the module.
fn folder_of(dir: &Path, name: &str) -> Option<PathBuf> {
    if name == SELF {
        return Some(dir.to_owned());
    }
    let ok = !name.is_empty() && !name.contains(['/', '\\']) && !name.contains("..");
    ok.then(|| dir.parent().map(|p| p.join(name))).flatten()
}

/// The ports a call feeds: the output ports of a module with no input ports, else its inputs
/// (spec item 7). Split into those for a value and those for files.
fn ports_of(b: &Block) -> (Vec<Choice>, Vec<Choice>) {
    let ports = if b.inputs.is_empty() {
        &b.outputs
    } else {
        &b.inputs
    };
    let choice = |p: &model::Port| Choice {
        value: p.name.clone(),
        label: format!("{} ({})", p.name, crate::strings::type_label(&p.port_type)),
    };
    let is_value = |p: &&model::Port| matches!(p.port_type.as_str(), "json" | "text");
    let data = ports.iter().filter(is_value).map(choice).collect();
    let files = ports.iter().filter(|p| !is_value(p)).map(choice).collect();
    (data, files)
}

fn block_label(b: &Block) -> String {
    let name = if b.title.is_empty() {
        kind_label(&b.kind)
    } else {
        b.title.clone()
    };
    format!("{name} ({})", b.id)
}

/// The panel for `config` of a module in the workflow folder `dir`.
pub fn view(dir: &Path, config: &Value) -> CallView {
    let (workflow, block) = (text(config, "workflow"), text(config, "block"));
    let (data, files) = (text(config, "data_port"), text(config, "files_port"));
    let mut v = CallView {
        workflows: vec![Choice {
            value: SELF.to_owned(),
            label: t("call.self").to_owned(),
        }],
        ..CallView::default()
    };
    let others = dir.parent().and_then(|root| catalog::list(root).ok());
    for e in others.into_iter().flatten().filter(|e| e.dir != dir) {
        let folder = e
            .dir
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let label = if e.name == folder {
            folder.clone()
        } else {
            format!("{} ({folder})", e.name)
        };
        v.workflows.push(Choice {
            value: folder,
            label,
        });
    }
    let Some(target) = folder_of(dir, workflow) else {
        return v;
    };
    let wf = match Workflow::load(&target) {
        Ok(wf) => wf,
        Err(e) => {
            let key = if target.join("workflow.json").is_file() {
                "call.warn_workflow_bad"
            } else {
                "call.warn_workflow_gone"
            };
            v.warnings.push(
                t(key)
                    .replace("{name}", workflow)
                    .replace("{why}", &e.to_string()),
            );
            return v;
        }
    };
    v.blocks = wf
        .blocks
        .iter()
        .map(|b| Choice {
            value: b.id.clone(),
            label: block_label(b),
        })
        .collect();
    let Some(b) = wf.blocks.iter().find(|b| b.id == block) else {
        if !block.is_empty() {
            v.warnings.push(
                t("call.warn_block_gone")
                    .replace("{name}", block)
                    .replace("{workflow}", workflow),
            );
        }
        return v;
    };
    (v.data_ports, v.files_ports) = ports_of(b);
    for (port, list) in [(data, &v.data_ports), (files, &v.files_ports)] {
        if !port.is_empty() && !list.iter().any(|c| c.value == port) {
            v.warnings.push(
                t("call.warn_port_gone")
                    .replace("{name}", port)
                    .replace("{block}", block),
            );
        }
    }
    for p in b
        .inputs
        .iter()
        .filter(|p| p.name != data && p.name != files)
    {
        v.warnings.push(
            t("call.warn_unset_input")
                .replace("{name}", &p.name)
                .replace("{block}", block),
        );
    }
    if let Some((split, gather)) = model::between_split_and_gather(&wf, block) {
        v.warnings.push(
            t("call.warn_between")
                .replace("{block}", block)
                .replace("{split}", &split)
                .replace("{gather}", &gather),
        );
    }
    v
}

/// The ports to choose at once for module `block` of `workflow`: a group with exactly one
/// fitting port has it chosen (spec item 36); the other stays empty.
pub fn auto_ports(dir: &Path, workflow: &str, block: &str) -> (String, String) {
    let found = folder_of(dir, workflow).and_then(|d| Workflow::load(&d).ok());
    let (data, files) = found
        .as_ref()
        .and_then(|wf| wf.blocks.iter().find(|b| b.id == block))
        .map(ports_of)
        .unwrap_or_default();
    let only = |l: Vec<Choice>| match l.as_slice() {
        [one] => one.value.clone(),
        _ => String::new(),
    };
    (only(data), only(files))
}

/// The line on the card of the module on the canvas: the workflow and the module it calls.
pub fn note_of(config: &Value) -> String {
    let (workflow, block) = (text(config, "workflow"), text(config, "block"));
    if workflow.is_empty() {
        return t("call.none_chosen").to_owned();
    }
    let workflow = if workflow == SELF {
        t("call.self")
    } else {
        workflow
    };
    if block.is_empty() {
        return format!("{workflow} → {}", t("call.no_block"));
    }
    format!("{workflow} → {block}")
}

const FIELD: &str =
    "w-full min-w-0 rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1";

/// A labelled list box. A stored value the list no longer has stays in it, so it can be seen.
fn pick(
    role: &'static str,
    label: &'static str,
    choices: &[Choice],
    current: &str,
    none: &'static str,
    on_pick: EventHandler<String>,
) -> Element {
    let lost = !current.is_empty() && !choices.iter().any(|c| c.value == current);
    rsx! {
        label { class: "flex min-w-0 flex-col gap-1",
            span { class: "text-xs font-semibold text-[var(--text-muted)]", {t(label)} }
            select {
                class: FIELD,
                "data-role": role,
                onchange: move |e| on_pick.call(e.value()),
                option { value: "", selected: current.is_empty(), {t(none)} }
                if lost {
                    option { value: "{current}", selected: true, "{current}" }
                }
                for c in choices.iter() {
                    option { key: "{c.value}", value: "{c.value}", selected: c.value == current, "{c.label}" }
                }
            }
        }
    }
}

/// The panel in the inspector; `on_config` gets the whole new config.
#[component]
pub fn CallPanel(dir: PathBuf, config: Value, on_config: EventHandler<Value>) -> Element {
    let v = view(&dir, &config);
    let (workflow, block) = (
        text(&config, "workflow").to_owned(),
        text(&config, "block").to_owned(),
    );
    let (data, files) = (
        text(&config, "data_port").to_owned(),
        text(&config, "files_port").to_owned(),
    );
    let depth = config
        .get("max_depth")
        .and_then(Value::as_u64)
        .unwrap_or(ahw_core::engine::calling::MAX_DEPTH);
    let with = {
        let config = config.clone();
        move |changes: &[(&str, Value)]| {
            let mut c = config.clone();
            for (k, val) in changes {
                c = crate::config_form::with_key(&c, k, val.clone());
            }
            c
        }
    };
    let on_workflow = {
        let with = with.clone();
        move |w: String| {
            on_config.call(with(&[
                ("workflow", json!(w)),
                ("block", json!("")),
                ("data_port", json!("")),
                ("files_port", json!("")),
            ]))
        }
    };
    let on_block = {
        let (with, dir, workflow) = (with.clone(), dir.clone(), workflow.clone());
        move |b: String| {
            let (d, f) = auto_ports(&dir, &workflow, &b);
            on_config.call(with(&[
                ("block", json!(b)),
                ("data_port", json!(d)),
                ("files_port", json!(f)),
            ]));
        }
    };
    let on_data = {
        let with = with.clone();
        move |p: String| on_config.call(with(&[("data_port", json!(p))]))
    };
    let on_files = {
        let with = with.clone();
        move |p: String| on_config.call(with(&[("files_port", json!(p))]))
    };
    let on_depth = move |e: FormEvent| {
        if let Ok(n) = e.value().trim().parse::<u64>().map(|n| n.max(1)) {
            on_config.call(with(&[("max_depth", json!(n))]));
        }
    };
    rsx! {
        div { class: "flex min-w-0 flex-col gap-3 border-t border-[var(--border-c)] p-3", "data-role": "call-panel",
            {pick("call-workflow", "call.workflow", &v.workflows, &workflow, "call.pick", EventHandler::new(on_workflow))}
            {pick("call-block", "call.block", &v.blocks, &block, "call.pick", EventHandler::new(on_block))}
            {pick("call-data-port", "call.data_port", &v.data_ports, &data, "call.not_used", EventHandler::new(on_data))}
            {pick("call-files-port", "call.files_port", &v.files_ports, &files, "call.not_used", EventHandler::new(on_files))}
            label { class: "flex min-w-0 flex-col gap-1",
                span { class: "text-xs font-semibold text-[var(--text-muted)]", {t("call.max_depth")} }
                input { class: FIELD, r#type: "number", min: "1", "data-role": "call-max-depth", value: "{depth}", onchange: on_depth }
            }
            for w in v.warnings.iter() {
                p { key: "{w}", class: "min-w-0 break-words text-xs text-[var(--warn)]", role: "status", "data-role": "call-warning", "{w}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::{Value, json};

    use super::*;
    use crate::strings::t;

    fn port(n: &str, ty: &str) -> Value {
        json!({ "name": n, "type": ty })
    }

    /// A data folder with `wfa` (where the module sits), `wfb` (a `manual_input` `m` with a
    /// text and a file port, a `process` `p` with two inputs) and `wfc` (empty).
    fn folders() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let w = |name: &str, blocks: Value, wires: Value| {
            fs::create_dir_all(d.path().join(name)).unwrap();
            let flow = json!({ "schema_version": 1, "blocks": blocks, "wires": wires });
            fs::write(d.path().join(name).join("workflow.json"), flow.to_string()).unwrap();
        };
        w(
            "wfa",
            json!([{ "id": "call", "kind": "run_workflow" }]),
            json!([]),
        );
        w(
            "wfb",
            json!([
                { "id": "m", "kind": "manual_input", "outputs": [port("text", "json"), port("file", "file")] },
                { "id": "p", "kind": "process", "inputs": [port("in", "json"), port("tep", "file")], "outputs": [port("out", "json")] },
                { "id": "q", "kind": "process", "inputs": [port("in", "json")], "outputs": [port("out", "json")] },
            ]),
            json!([]),
        );
        w("wfc", json!([]), json!([]));
        d
    }

    fn values(c: &[Choice]) -> Vec<&str> {
        c.iter().map(|c| c.value.as_str()).collect()
    }

    fn cfg(workflow: &str, block: &str, data: &str, files: &str) -> Value {
        json!({ "workflow": workflow, "block": block, "data_port": data, "files_port": files, "max_depth": 20 })
    }

    #[test]
    fn rw_26_the_panel_lists_workflows_modules_and_the_right_group_of_ports() {
        let d = folders();
        let dir = d.path().join("wfa");
        let v = view(&dir, &cfg("wfb", "", "", ""));
        assert_eq!(values(&v.workflows), ["__self__", "wfb", "wfc"]);
        assert_eq!(v.workflows[0].label, "Chính workflow này");
        assert_eq!(
            values(&v.blocks),
            ["m", "p", "q"],
            "every kind, none left out"
        );
        // No input ports: the output ports; with input ports: the input ports.
        let m = view(&dir, &cfg("wfb", "m", "", ""));
        assert_eq!(
            (values(&m.data_ports), values(&m.files_ports)),
            (vec!["text"], vec!["file"])
        );
        let p = view(&dir, &cfg("wfb", "p", "", ""));
        assert_eq!(
            (values(&p.data_ports), values(&p.files_ports)),
            (vec!["in"], vec!["tep"])
        );
        // Exactly one fitting port is chosen at once.
        assert_eq!(auto_ports(&dir, "wfb", "m"), ("text".into(), "file".into()));
        assert_eq!(auto_ports(&dir, "wfb", "q"), ("in".into(), String::new()));
        // The box for `max_depth` is drawn.
        let h = draw(&dir, cfg("wfb", "m", "text", "file"));
        assert!(
            h.contains(r#"data-role="call-max-depth""#) && h.contains(t("call.max_depth")),
            "{h}"
        );
        assert!(h.contains("call-workflow") && h.contains("call-block"));
    }

    #[test]
    fn rw_27_the_panel_warns_before_a_run_and_names_what_is_wrong() {
        let d = folders();
        let dir = d.path().join("wfa");
        let warns = |c: Value| view(&dir, &c).warnings.join(" | ");
        assert!(
            warns(cfg("da-xoa", "m", "", "")).contains("da-xoa"),
            "workflow gone"
        );
        assert!(
            warns(cfg("wfb", "khong-co", "", "")).contains("khong-co"),
            "module gone"
        );
        // `p` has two input ports and only one is given a value.
        let w = warns(cfg("wfb", "p", "in", ""));
        assert!(w.contains("tep") && !w.contains("`in`"), "{w}");
        assert_eq!(warns(cfg("wfb", "p", "in", "tep")), "");
        // Between a split and the gather of it.
        let flow = json!({ "schema_version": 1, "blocks": [
            { "id": "sp", "kind": "split", "inputs": [port("in", "json")], "outputs": [port("item", "json")] },
            { "id": "mid", "kind": "process", "inputs": [port("in", "json")], "outputs": [port("out", "json")] },
            { "id": "mg", "kind": "merge", "config": { "mode": "gather" }, "inputs": [port("in", "json")], "outputs": [port("out", "json")] }],
            "wires": [{ "from": "sp.item", "to": "mid.in" }, { "from": "mid.out", "to": "mg.in" }] });
        fs::create_dir_all(d.path().join("wfs")).unwrap();
        fs::write(d.path().join("wfs/workflow.json"), flow.to_string()).unwrap();
        let w = warns(cfg("wfs", "mid", "in", ""));
        assert!(w.contains("mid") && w.contains("split"), "{w}");
        // The warnings are drawn where the person looks.
        let h = draw(&dir, cfg("da-xoa", "m", "", ""));
        assert!(h.contains("call-warning") && h.contains("da-xoa"), "{h}");
    }

    #[test]
    fn rw_30_and_31_the_controls_are_named_in_vietnamese_and_have_no_fixed_width() {
        let d = folders();
        let dir = d.path().join("wfa");
        let h = draw(&dir, cfg("wfb", "p", "in", ""));
        crate::a11y::assert_controls_named(&h);
        for key in [
            "call.workflow",
            "call.self",
            "call.block",
            "call.data_port",
            "call.files_port",
            "call.max_depth",
            "call.not_used",
        ] {
            let text = t(key);
            assert!(
                text != key && !text.to_lowercase().contains("khối"),
                "{key}"
            );
        }
        // Theme variables and a width that follows the panel: no px width, no overflow.
        assert!(!h.contains("width:") && !h.contains("w-["), "{h}");
        assert!(h.contains("var(--border-c)") && h.contains("w-full"));
        assert!(
            h.matches("<select").count() == 4,
            "workflow, module and two ports"
        );
    }

    #[test]
    fn rw_28_the_card_names_the_target_workflow_and_module() {
        let note = |c: Value| note_of(&c);
        assert!(
            note(cfg("wfb", "m", "", "")).contains("wfb")
                && note(cfg("wfb", "m", "", "")).contains('m')
        );
        assert!(note(cfg("__self__", "p", "", "")).contains("Chính workflow này"));
        assert_eq!(note(json!({})), t("call.none_chosen"));
    }

    fn draw(dir: &Path, config: Value) -> String {
        #[component]
        fn Page(dir: std::path::PathBuf, config: Value) -> Element {
            rsx! { CallPanel { dir, config, on_config: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(
            Page,
            PageProps {
                dir: dir.to_owned(),
                config,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }
}
