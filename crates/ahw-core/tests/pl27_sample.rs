//! G5b P8: the sample plugin `plugins-mau/don-mau/` loads and works (PL-27): a block runs
//! to the end through `ahw`, a tool is called by an `ai` block with a fake model, two settings
//! read, a tab gives a valid table; the sample folder is not changed.
//!
//! The sample runs `python don_mau.py`. Where `python` works the test runs the sample as it is;
//! where it does not (the Windows Store stub, a machine without Python) the commands in the
//! *copy* are swapped for `ahw-test-plugin`, which keeps everything but the sample's own script
//! under test.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use ahw_core::context::Context;
use ahw_core::plugin::load_info;
use ahw_core::plugin_settings::load_values;
use ahw_core::plugin_tab::{TabBody, run_tab};
use serde_json::{Value, json};

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;

const TEST_PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");
const TABLE: &str =
    r#"{"view":"table","columns":["Mã đơn","Trạng thái"],"rows":[["A-1001","Mới"]]}"#;

fn sample() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins-mau/don-mau")
}

fn python_works() -> bool {
    Command::new("python")
        .args(["-c", "import sys; sys.stdin.reconfigure(encoding='utf-8')"])
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Every file under `dir` with its bytes, sorted.
fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    rig::tree(dir)
        .into_iter()
        .filter(|p| dir.join(p).is_file())
        .map(|p| {
            let bytes = fs::read(dir.join(&p)).unwrap();
            (p, bytes)
        })
        .collect()
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten() {
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy(&e.path(), &dest);
        } else {
            fs::copy(e.path(), dest).unwrap();
        }
    }
}

/// The sample's `plugin.toml`, with the program of each command swapped when there is no Python.
fn manifest(python: bool) -> String {
    let toml = fs::read_to_string(sample().join("plugin.toml")).unwrap();
    if python {
        return toml;
    }
    let exe = TEST_PLUGIN.replace('\\', "/");
    toml.replace(
        r#"["python", "don_mau.py", "block"]"#,
        &format!(r#"["{exe}", "echo"]"#),
    )
    // `echo` returns its inputs as outputs, so the swapped block answers on its input port's name.
    .replace(
        r#"outputs = [{ name = "out""#,
        r#"outputs = [{ name = "in""#,
    )
    .replace(
        r#"["python", "don_mau.py", "tool"]"#,
        &format!(r#"["{exe}", "tool", "echo"]"#),
    )
    .replace(
        r#"["python", "don_mau.py", "tab"]"#,
        &format!(r#"["{exe}", "tab", '{TABLE}']"#),
    )
}

fn ahw(data: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ahw"))
        .env("AHW_DATA_DIR", data)
        // Never the real Credential Manager from a test.
        .env("AHW_SECRETS", "memory")
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Triggers `src` of `wf` with `text`, steps until idle and returns the job id.
fn run(data: &Path, wf: &Path, block: &str) -> String {
    let wf_s = wf.to_str().unwrap();
    let valid = ahw(data, &["validate", wf_s]);
    assert!(valid.status.success(), "{}", text(&valid.stderr));
    let out = ahw(data, &["trigger", wf_s, "src", "--text", block]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let job = text(&out.stdout).trim().to_owned();
    for _ in 0..30 {
        let out = ahw(data, &["step", wf_s]);
        assert!(out.status.success(), "step: {}", text(&out.stderr));
        if text(&out.stdout).contains("stepped 0 ") {
            break;
        }
    }
    job
}

fn workflow(dir: &Path, block: Value) {
    fs::create_dir_all(dir).unwrap();
    let wf = json!({
        "schema_version": 1,
        "blocks": [
            { "id": "src", "kind": "manual_input", "outputs": [{ "name": "text", "type": "json" }] },
            block
        ],
        "wires": [{ "from": "src.text", "to": "b.in" }]
    });
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
}

#[test]
fn pl27_the_sample_plugin_loads_and_its_block_tool_settings_and_tab_work() {
    let python = python_works();
    let before = snapshot(&sample());
    let data = tempfile::tempdir().unwrap();
    let dir = data.path().join("plugins/don-mau");
    copy(&sample(), &dir);
    fs::write(dir.join("plugin.toml"), manifest(python)).unwrap();

    // What it declares: one block, one tool, two settings, one tab; read through the loader.
    let loaded = load_info(&Context::new(), &dir).unwrap();
    let info = &loaded.info;
    assert_eq!(info.title, "Đơn mẫu");
    assert_eq!(info.version, "0.1.0");
    assert_eq!(info.blocks, ["don_mau"]);
    assert_eq!(info.tools, ["don_mau_tra_cuu"]);
    assert_eq!(info.tabs.len(), 1);
    assert_eq!(info.tabs[0].name, "don");

    // The two settings read, with their declared defaults.
    let keys: Vec<_> = info.settings.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(keys, ["so_dong", "che_do"]);
    let values = load_values(&dir, &info.settings);
    assert_eq!(values["so_dong"], json!(10));
    assert_eq!(values["che_do"], json!("nhanh"));

    // The tab prints a valid table (checked by `run_tab`).
    let view = run_tab(&dir, &info.tabs[0].command, Duration::from_secs(60)).unwrap();
    let TabBody::Table { columns, rows } = view.body else {
        panic!("not a table")
    };
    assert!(!columns.is_empty() && !rows.is_empty());
    assert!(rows.iter().all(|r| r.len() == columns.len()));
    assert!(rows.iter().any(|r| r.iter().any(|c| c == "A-1001")));

    // The block runs to the end through `ahw`.
    let port = if python { "out" } else { "in" };
    let wf1 = data.path().join("wf-block");
    workflow(
        &wf1,
        json!({ "id": "b", "kind": "don_mau",
            "inputs": [{ "name": "in", "type": "json" }],
            "outputs": [{ "name": port, "type": "json" }] }),
    );
    let job = run(data.path(), &wf1, "xin chào");
    let value = wf1.join(format!("workspaces/b/{job}/out/{port}/value.json"));
    let out: Value = serde_json::from_slice(&fs::read(&value).unwrap()).unwrap();
    if python {
        assert_eq!(out, json!({ "so_don": 5, "che_do": "nhanh" }));
    }

    // The tool is called by an `ai` block, with a fake model that asks for it.
    let fake = fake_model::FakeModel::from_value(json!({ "steps": [
        { "tool": { "name": "don_mau_tra_cuu", "input": { "ma": "A-1001" } }, "tokens_in": 10, "tokens_out": 5 },
        { "text": "Đơn A-1001 đang mới.", "tokens_in": 20, "tokens_out": 6 }
    ] }));
    let add = ahw(
        data.path(),
        &[
            "model",
            "add",
            "fake",
            "Fake",
            "openai",
            "gpt-fake",
            "--endpoint",
            &format!("{}/v1", fake.url),
        ],
    );
    assert!(add.status.success(), "{}", text(&add.stderr));
    let wf2 = data.path().join("wf-ai");
    workflow(
        &wf2,
        json!({ "id": "b", "kind": "ai",
            "config": { "model": "fake", "prompt": "Tra đơn: {{in.in}}", "tools": ["don_mau_tra_cuu"], "max_steps": 4 },
            "inputs": [{ "name": "in", "type": "json" }],
            "outputs": [{ "name": "out", "type": "json" }] }),
    );
    let job = run(data.path(), &wf2, "A-1001");
    assert!(
        wf2.join(format!("workspaces/b/{job}/out/out/value.json"))
            .is_file(),
        "the ai block did not finish"
    );
    let asked = fake.requests();
    assert_eq!(asked.len(), 2, "one call for the tool, one for the answer");
    let second = asked[1].body.to_string();
    assert!(
        second.contains("A-1001"),
        "the tool result reached the model: {second}"
    );

    // The sample folder is as it was.
    assert_eq!(snapshot(&sample()), before);
}

#[test]
fn pl27_the_sample_names_only_what_it_needs() {
    // A plugin folder is a manifest and a script; nothing else is shipped with it.
    let files: Vec<_> = rig::tree(&sample());
    assert_eq!(files, ["don_mau.py", "plugin.toml"]);
}
