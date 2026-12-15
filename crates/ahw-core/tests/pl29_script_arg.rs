//! G5b P8 fix: a command like `python script.py` finds the script of its plugin folder even
//! when a block runs in its job folder (found when the sample plugin ran in CI).

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn ahw(data: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ahw"))
        .env("AHW_DATA_DIR", data)
        // The key store in memory: a test never reads the real Credential Manager.
        .env("AHW_SECRETS", "memory")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn pl29_a_file_argument_of_a_block_command_is_made_absolute_but_other_words_are_not() {
    let data = tempfile::tempdir().unwrap();
    let dir = data.path().join("plugins/p");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("script.txt"), "x").unwrap();
    let exe = PLUGIN.replace('\\', "/");
    fs::write(
        dir.join("plugin.toml"),
        format!(
            "[[block]]\nkind = \"kp\"\ncommand = [\"{exe}\", \"argv\", \"script.txt\", \"missing.txt\", \"word\"]\n\
             inputs = [{{ name = \"in\", type = \"json\" }}]\n\
             outputs = [{{ name = \"argv\", type = \"json\" }}, {{ name = \"env\", type = \"json\" }}]\n"
        ),
    )
    .unwrap();
    let wf = data.path().join("wf");
    fs::create_dir_all(&wf).unwrap();
    let flow = json!({ "schema_version": 1,
        "blocks": [
            { "id": "src", "kind": "manual_input", "outputs": [{ "name": "text", "type": "json" }] },
            { "id": "b", "kind": "kp", "inputs": [{ "name": "in", "type": "json" }],
              "outputs": [{ "name": "argv", "type": "json" }, { "name": "env", "type": "json" }] }
        ],
        "wires": [{ "from": "src.text", "to": "b.in" }] });
    fs::write(wf.join("workflow.json"), flow.to_string()).unwrap();
    let wf_s = wf.to_str().unwrap();
    let out = ahw(data.path(), &["trigger", wf_s, "src", "--text", "x"]);
    assert!(out.status.success());
    let job = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    for _ in 0..20 {
        let out = ahw(data.path(), &["step", wf_s]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        if String::from_utf8_lossy(&out.stdout).contains("stepped 0 ") {
            break;
        }
    }
    let value = wf.join(format!("workspaces/b/{job}/out/argv/value.json"));
    let argv: Value = serde_json::from_slice(&fs::read(&value).unwrap()).unwrap();
    let argv: Vec<&str> = argv
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(argv.len(), 3, "{argv:?}");
    // The file of the plugin folder is a full path that exists; the rest is as written.
    assert!(
        Path::new(argv[0]).is_absolute() && Path::new(argv[0]).is_file(),
        "{argv:?}"
    );
    assert!(
        argv[0].replace('\\', "/").ends_with("plugins/p/script.txt"),
        "{argv:?}"
    );
    assert_eq!(&argv[1..], ["missing.txt", "word"]);
}
