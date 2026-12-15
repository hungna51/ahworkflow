//! G7 L1, LN-09: an ordinary plugin block gets its declared config on stdin (spec item 37).

use std::fs;

use ahw_core::context::Context;
use ahw_core::plugin::load_info;
use ahw_core::registry::{self, RunInput};
use serde_json::{Map, Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

/// Loads a one-block plugin whose command answers `{ "request": <its stdin> }`, runs the block
/// with the type's config overlaid by `dat` (what the user set), and returns that stdin.
fn stdin_of(config_decl: &str, dat: Value) -> Value {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("p");
    fs::create_dir_all(&dir).unwrap();
    let toml = format!(
        "[[block]]\nkind = \"ln9\"\ncommand = ['{PLUGIN}', 'request']\ninputs = [{{ name = \"in\", type = \"json\" }}]\noutputs = [{{ name = \"request\", type = \"json\" }}]\n{config_decl}"
    );
    fs::write(dir.join("plugin.toml"), toml).unwrap();
    let ctx = Context::new();
    let _l = load_info(&ctx, &dir).unwrap();
    let ty = registry::get(&ctx, "ln9").unwrap();

    let mut config = ty.config.clone();
    config.extend(dat.as_object().cloned().unwrap_or_default());
    let ws = tmp.path().join("ws");
    fs::create_dir_all(&ws).unwrap();
    let mut inputs = Map::new();
    inputs.insert("in".to_owned(), json!({"don": "7"}));
    let out = (ty.run)(&RunInput {
        job: "j1",
        workspace: &ws,
        config: &config,
        inputs: &inputs,
    })
    .unwrap();
    out["request"].clone()
}

#[test]
fn ln_09_declared_config_reaches_the_block_on_stdin() {
    let yc = stdin_of(
        "config = { nguon = \"N1\", so = 5, bat = true }\n",
        json!({"nguon": "N2", "retry": 2}),
    );
    assert_eq!(yc["job"], "j1");
    assert_eq!(yc["inputs"], json!({"in": {"don": "7"}}));
    assert_eq!(
        yc["config"],
        json!({"nguon": "N2", "so": 5, "bat": true}),
        "what the user set, else the default; only declared keys"
    );
}

#[test]
fn ln_09_no_declared_config_means_the_old_stdin() {
    let yc = stdin_of("", json!({"retry": 2}));
    let mut keys: Vec<&str> = yc.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["inputs", "job"],
        "no `config` key when the plugin declares none"
    );
}
