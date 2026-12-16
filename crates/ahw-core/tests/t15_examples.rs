//! T15-02: every workflow in `examples/` validates and, run with the `ahw`
//! commands, ends as `examples/<name>/expected/` says.
//! `input.json` lists the texts to trigger at `src`; each `expected/<block>.<port>.json`
//! lists, in trigger order, what that unwired output holds; `paused.json` names the
//! block that must stop with an error. `approve.json` (G3) names an `approval` block and
//! one decision (`approve` or `reject`) per job, in trigger order; they are made once the
//! run has gone idle, then the run goes on. `model.json` (G4) is the script of a fake model
//! the run asks instead of a real one; the tool `read` it may call echoes its arguments.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[path = "support/fake_model.rs"]
mod fake_model;

use serde_json::{Map, Value};

fn ahw(args: &[&str], wf: &Path) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ahw"));
    cmd.arg(args[0]).arg(wf).args(&args[1..]);
    cmd.env("AHW_DATA_DIR", wf.join("ahw-data"));
    // Never read the real Windows Credential Manager from a test (G5a E-30 owns that).
    cmd.env("AHW_SECRETS", "memory");
    cmd.output().unwrap()
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap_or_else(|e| panic!("{path:?}: {e}"))).unwrap()
}

/// Copies the example to a temp dir, triggers its inputs, steps until idle or
/// stopped by an error, and returns what the run left.
fn run_example(
    name: &str,
) -> (
    tempfile::TempDir,
    Vec<String>,
    bool,
    Option<fake_model::FakeModel>,
) {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    let tmp = tempfile::tempdir().unwrap();
    fs::copy(src.join("workflow.json"), tmp.path().join("workflow.json")).unwrap();
    let fake = src
        .join("model.json")
        .exists()
        .then(|| fake_ai(&src, tmp.path()));
    let valid = ahw(&["validate"], tmp.path());
    assert!(
        valid.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&valid.stderr)
    );
    let mut jobs = Vec::new();
    for text in read_json(&src.join("input.json")).as_array().unwrap() {
        let out = ahw(
            &["trigger", "src", "--text", text.as_str().unwrap()],
            tmp.path(),
        );
        assert!(out.status.success(), "{name}: trigger failed");
        jobs.push(String::from_utf8(out.stdout).unwrap().trim().to_owned());
    }
    let mut stopped = false;
    let decisions = src.join("expected/approve.json");
    // The first pass ends when the run is idle (jobs may wait for a person);
    // with decisions to make, a second pass follows them.
    for pass in 0..if decisions.exists() { 2 } else { 1 } {
        if pass == 1 {
            let d = read_json(&decisions);
            let block = d["block"].as_str().unwrap();
            for (job, what) in jobs.iter().zip(d["decisions"].as_array().unwrap()) {
                let out = ahw(&[what.as_str().unwrap(), block, job], tmp.path());
                assert!(out.status.success(), "{name}: {what} {job}");
            }
        }
        for _ in 0..50 {
            let out = ahw(&["step"], tmp.path());
            stopped = !out.status.success();
            if stopped || String::from_utf8_lossy(&out.stdout).contains("stepped 0 ") {
                break;
            }
        }
    }
    (tmp, jobs, stopped, fake)
}

/// Starts the fake model of an `ai` example and declares it, as model `fake`, together with
/// the tool `read` (echoes its arguments), in the data folder the `ahw` commands use.
fn fake_ai(src: &Path, wf: &Path) -> fake_model::FakeModel {
    let fake = fake_model::FakeModel::from_file(&src.join("model.json"));
    let data = wf.join("ahw-data");
    let add = Command::new(env!("CARGO_BIN_EXE_ahw"))
        .env("AHW_DATA_DIR", &data)
        .env("AHW_SECRETS", "memory")
        .args([
            "model",
            "add",
            "fake",
            "Fake",
            "openai",
            "gpt-fake",
            "--endpoint",
        ])
        .arg(format!("{}/v1", fake.url))
        .output()
        .unwrap();
    assert!(
        add.status.success(),
        "{}",
        String::from_utf8_lossy(&add.stderr)
    );
    let exe = env!("CARGO_BIN_EXE_ahw-test-plugin").replace('\\', "/");
    let plugin = data.join("plugins/read");
    fs::create_dir_all(&plugin).unwrap();
    let toml = format!(
        "[[tool]]\nname = \"read\"\ndescription = \"echoes\"\nlevel = \"read\"\ncommand = [\"{exe}\", \"tool\", \"echo\"]\n"
    );
    fs::write(plugin.join("plugin.toml"), toml).unwrap();
    fake
}

/// Every unwired output holding a value, as `<block>.<port>` to the values in job order.
fn unwired(wf: &Path, jobs: &[String]) -> Map<String, Value> {
    let w = read_json(&wf.join("workflow.json"));
    let wired = |from: &str| {
        w["wires"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["from"] == from)
    };
    let mut found = Map::new();
    for b in w["blocks"].as_array().unwrap() {
        for p in b["outputs"].as_array().unwrap() {
            let key = format!(
                "{}.{}",
                b["id"].as_str().unwrap(),
                p["name"].as_str().unwrap()
            );
            if wired(&key) {
                continue;
            }
            let values: Vec<Value> = jobs
                .iter()
                .filter_map(|j| {
                    let dir = format!(
                        "workspaces/{}/{j}/out/{}",
                        b["id"].as_str().unwrap(),
                        p["name"].as_str().unwrap()
                    );
                    fs::read(wf.join(dir).join("value.json")).ok()
                })
                .map(|bytes| serde_json::from_slice(&bytes).unwrap())
                .collect();
            if !values.is_empty() {
                found.insert(key, Value::Array(values));
            }
        }
    }
    found
}

#[test]
fn t15_02_examples_run_to_their_expected_results() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut names: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| root.join(n).join("workflow.json").exists())
        .collect();
    names.sort();
    assert_eq!(names.len(), 8, "{names:?}");

    for name in names {
        let (tmp, jobs, stopped, fake) = run_example(&name);
        let expected = root.join(&name).join("expected");
        let paused = expected.join("paused.json");
        assert_eq!(stopped, paused.exists(), "{name}: stopped by an error?");
        if paused.exists() {
            let block = read_json(&paused)["block"].as_str().unwrap().to_owned();
            let state = read_json(&tmp.path().join(format!("state/blocks/{block}.json")));
            assert_eq!(state["state"], "paused_error", "{name}");
        }
        let mut want = Map::new();
        for e in fs::read_dir(&expected).unwrap() {
            let path = e.unwrap().path();
            let stem = path.file_stem().unwrap().to_str().unwrap().to_owned();
            if stem != "paused" && stem != "approve" {
                want.insert(stem, read_json(&path));
            }
        }
        assert_eq!(unwired(tmp.path(), &jobs), want, "{name}");
        if let Some(fake) = fake {
            // The model was asked twice (the tool call, then the answer) and the tool result
            // went back to it.
            let asked = fake.requests();
            assert_eq!(asked.len(), 2, "{name}");
            assert!(asked[1].body.to_string().contains("ghi-chu.txt"), "{name}");
        }
        for job in &jobs {
            assert!(
                ahw(&["job", job], tmp.path()).status.success(),
                "{name}: ahw job"
            );
        }
    }
}
