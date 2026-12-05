//! V3: Vietnamese labels for block config, `files_per_job`, jobs from many
//! files (G2 tests.md, V3-01 to V3-05).

use std::fs;
use std::path::{Path, PathBuf};

use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::plugin;
use ahw_core::registry::{self, FieldKind, defaults};
use ahw_core::store::Queue;
use serde_json::{Value, json};

#[test]
fn v3_01_builtins_and_test_plugin_have_vietnamese_labels_and_kinds() {
    let ctx = Context::new();
    let _regs = registry::register_builtins(&ctx).unwrap();
    let plugins = tempfile::tempdir().unwrap();
    let dir = plugins.path().join("echo");
    fs::create_dir(&dir).unwrap();
    let manifest = format!(
        "[[block]]\nkind = \"test_echo\"\ncommand = ['{}']\ninputs = [{{ name = \"in\", type = \"json\" }}]\n",
        env!("CARGO_BIN_EXE_ahw-test-plugin")
    );
    fs::write(dir.join("plugin.toml"), manifest).unwrap();
    let _plugin = plugin::load_dir(&ctx, plugins.path()).unwrap();

    let kinds = registry::kinds(&ctx);
    assert_eq!(kinds.len(), 8);
    for kind in kinds {
        let ty = registry::get(&ctx, &kind).unwrap();
        let fields = ty.fields();
        assert_eq!(fields.len(), ty.config.len(), "{kind}");
        for f in &fields {
            // A table label, not the bare key; diacritics mark it Vietnamese.
            assert!(
                !f.label.is_empty() && f.label != f.key && !f.label.is_ascii(),
                "{kind}.{}: label `{}`",
                f.key,
                f.label
            );
            assert!(!f.help.is_empty(), "{kind}.{}", f.key);
        }
        assert_eq!(defaults(&fields), ty.config, "{kind}");
    }

    let process = registry::get(&ctx, "process").unwrap().fields();
    let kind = |key: &str| process.iter().find(|f| f.key == key).unwrap().kind.clone();
    assert_eq!(kind("command"), FieldKind::Text);
    assert_eq!(kind("timeout_s"), FieldKind::Number);
    let iff = registry::get(&ctx, "if").unwrap().fields();
    assert_eq!(iff[0].kind, FieldKind::Expr);
    assert!(iff[0].required);
}

/// V3-01 "has a kind": the kind must accept the value the type itself ships,
/// or a form built from it rejects an untouched block.
#[test]
fn v3_01_every_kind_accepts_its_own_default() {
    let ctx = Context::new();
    let _regs = registry::register_builtins(&ctx).unwrap();
    let plugins = tempfile::tempdir().unwrap();
    let dir = plugins.path().join("echo");
    fs::create_dir(&dir).unwrap();
    let manifest = format!(
        "[[block]]\nkind = \"test_echo\"\ncommand = ['{}']\ninputs = [{{ name = \"in\", type = \"json\" }}]\n",
        env!("CARGO_BIN_EXE_ahw-test-plugin")
    );
    fs::write(dir.join("plugin.toml"), manifest).unwrap();
    let _plugin = plugin::load_dir(&ctx, plugins.path()).unwrap();

    for kind in registry::kinds(&ctx) {
        for f in registry::get(&ctx, &kind).unwrap().fields() {
            if !f.required {
                assert!(
                    f.validate(&f.default).is_ok(),
                    "{kind}.{}: kind {:?} rejects its default {}",
                    f.key,
                    f.kind,
                    f.default
                );
            }
        }
    }
}

/// `command` is program plus args: a list of strings is text, a list with a
/// number is not.
#[test]
fn v3_01_text_kind_takes_a_string_list_but_not_mixed() {
    let ctx = Context::new();
    let _regs = registry::register_builtins(&ctx).unwrap();
    let process = registry::get(&ctx, "process").unwrap().fields();
    let command = process.iter().find(|f| f.key == "command").unwrap();
    assert!(command.validate(&json!(["prog", "--flag"])).is_ok());
    assert!(command.validate(&json!(["prog", 1])).is_err());
}

#[test]
fn v3_02_manual_input_has_files_per_job_each_or_all_default_each() {
    let ctx = Context::new();
    let _regs = registry::register_builtins(&ctx).unwrap();
    let fields = registry::get(&ctx, "manual_input").unwrap().fields();
    let f = fields.iter().find(|f| f.key == "files_per_job").unwrap();
    assert_eq!(
        f.kind,
        FieldKind::Choice(vec!["each".to_owned(), "all".to_owned()])
    );
    assert_eq!(f.default, json!("each"));
    assert!(!f.required);
    assert!(f.validate(&json!("all")).is_ok());
    assert!(f.validate(&json!("some")).is_err());
}

/// A workflow with one manual input `a`, its `files_per_job` set when given,
/// and three files to send.
fn setup(files_per_job: Option<&str>) -> (tempfile::TempDir, Vec<PathBuf>) {
    let tmp = tempfile::tempdir().unwrap();
    let mut block = json!({ "id": "a", "kind": "manual_input", "outputs": [
        { "name": "text", "type": "text" }, { "name": "file", "type": "file" }] });
    if let Some(v) = files_per_job {
        block["config"] = json!({ "files_per_job": v });
    }
    let wf = json!({ "schema_version": 1, "blocks": [block], "wires": [] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let files = ["1.txt", "2.txt", "3.txt"]
        .map(|name| {
            let p = tmp.path().join(name);
            fs::write(&p, name).unwrap();
            p
        })
        .to_vec();
    (tmp, files)
}

fn inbox(wf: &Path, job: &str) -> PathBuf {
    wf.join("workspaces/a").join(job).join("in")
}

fn names(dir: &Path) -> Vec<String> {
    let mut n: Vec<String> = fs::read_dir(dir)
        .map(|rd| {
            rd.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    n.sort();
    n
}

fn text(wf: &Path, job: &str) -> Value {
    serde_json::from_slice(&fs::read(inbox(wf, job).join("text/value.json")).unwrap()).unwrap()
}

#[test]
fn v3_03_three_files_each_makes_three_jobs_one_file_each_same_text() {
    // Default and explicit `each` behave the same.
    for setting in [None, Some("each")] {
        let (tmp, files) = setup(setting);
        let wf = tmp.path();
        let engine = Engine::open(wf).unwrap();
        let refs: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
        let jobs = engine.trigger_files("a", Some("ghi chú"), &refs).unwrap();
        assert_eq!(jobs.len(), 3);
        assert_eq!(Queue::open(wf, "a").unwrap().jobs().unwrap(), jobs);
        for (job, name) in jobs.iter().zip(["1.txt", "2.txt", "3.txt"]) {
            assert_eq!(names(&inbox(wf, job).join("file")), [name]);
            assert_eq!(text(wf, job), json!("ghi chú"));
        }
    }
}

#[test]
fn v3_04_three_files_all_makes_one_job_with_every_file() {
    let (tmp, files) = setup(Some("all"));
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    let refs: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
    let jobs = engine.trigger_files("a", Some("x"), &refs).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(Queue::open(wf, "a").unwrap().jobs().unwrap(), jobs);
    assert_eq!(
        names(&inbox(wf, &jobs[0]).join("file")),
        ["1.txt", "2.txt", "3.txt"]
    );
    assert_eq!(text(wf, &jobs[0]), json!("x"));
}

#[test]
fn v3_05_text_only_makes_one_job_like_g1() {
    for setting in [None, Some("all")] {
        let (tmp, _) = setup(setting);
        let wf = tmp.path();
        let engine = Engine::open(wf).unwrap();
        let jobs = engine.trigger_files("a", Some("chỉ chữ"), &[]).unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(names(&inbox(wf, &jobs[0])), ["text"]);
        assert_eq!(text(wf, &jobs[0]), json!("chỉ chữ"));

        // The job runs through the block as a G1 trigger job does.
        engine.step().unwrap();
        let out = wf.join("workspaces/a").join(&jobs[0]).join("out");
        assert_eq!(
            fs::read_to_string(out.join("text/value.json")).unwrap(),
            "\"chỉ chữ\""
        );
    }
}

#[test]
fn v3_unknown_block_is_rejected() {
    let (tmp, files) = setup(None);
    let engine = Engine::open(tmp.path()).unwrap();
    assert!(engine.trigger_files("nope", None, &[&files[0]]).is_err());
}
