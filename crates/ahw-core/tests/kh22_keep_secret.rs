//! KH-22 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1; item 22, N8): no secret the app knows
//! (a model key, a secret setting of a plugin) is saved in a kept conversation, in the events
//! of a job or in a log.
//!
//! The scan covers the whole data folder of the rig (the workflow, the models, the skills). It
//! leaves out what is the data of the job as it came in: the `in` folder of each job of a
//! block, and the `out` of the source block `a`, which holds the text the job was started with.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::fs;
use std::path::Path;

use ahw_core::ai::models::ModelKind;
use ahw_core::plugin_settings::secret_name;
use ahw_core::secrets::SecretStore;
use keep_rig::{Kr, texts};
use serde_json::json;

const API: &str = "sk-kh22-API";
const PLUGIN: &str = "bi-mat-kh22";

fn is_input_data(p: &Path) -> bool {
    let parts: Vec<_> = p
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let Some(at) = parts.iter().position(|s| s == "workspaces") else {
        return false;
    };
    let rest = &parts[at + 1..];
    // workspaces/<block>/<job>/in/...   and   workspaces/a/<job>/out/...
    rest.get(2).is_some_and(|s| s == "in")
        || (rest.first().is_some_and(|s| s == "a") && rest.get(2).is_some_and(|s| s == "out"))
}

fn scan(dir: &Path, hits: &mut Vec<String>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if is_input_data(&p) {
            continue;
        }
        if p.is_dir() {
            scan(&p, hits);
        } else if let Ok(bytes) = fs::read(&p) {
            let text = String::from_utf8_lossy(&bytes);
            for secret in [API, PLUGIN] {
                if text.contains(secret) {
                    hits.push(format!("{} has {secret}", p.display()));
                }
            }
        }
    }
}

#[test]
fn kh22_secrets_are_masked_in_the_conversation_the_events_and_the_logs() {
    let both = format!("{API} và {PLUGIN}");
    // The file the tool reads holds both secrets on purpose, outside the scanned folder.
    let outside = tempfile::tempdir().unwrap();
    let file = outside.path().join("secret.txt");
    fs::write(&file, &both).unwrap();
    let path = file.to_string_lossy().into_owned();
    let kr = Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [
            { "tool": { "name": "read_file", "input": { "path": path } }, "tokens_in": 5, "tokens_out": 2 },
            { "text": "xong", "tokens_in": 9, "tokens_out": 3 }] }),
        &[(
            "ai1",
            json!({ "prompt": "đọc tệp", "keep_key": "D-1", "tools": ["read_file"] }),
        )],
    );
    kr.store.set("model:m1", API).unwrap();
    kr.store
        .set(&secret_name("plugin", "bi_mat"), PLUGIN)
        .unwrap();

    // The job's own data holds both secrets, as `{{in.ma}}` would give them.
    kr.go(&both);
    let mut hits = vec![];
    scan(kr.dir.path(), &mut hits);
    assert!(hits.is_empty(), "{hits:?}");
    let raw = fs::read_to_string(kr.conv_path("ai1", "D-1")).unwrap();
    assert_eq!(raw.matches("***").count(), 2, "{raw}");

    kr.go(&both);
    let second = &kr.bodies()[2];
    let old: Vec<_> = texts(second).into_iter().map(|(_, t)| t).collect();
    assert!(old.iter().any(|t| t.contains("***")));
    assert!(
        old.iter().all(|t| !t.contains(API) && !t.contains(PLUGIN)),
        "{old:?}"
    );
}
