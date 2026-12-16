//! KH-22 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1; item 22, N8): no secret the app knows
//! (a model key, a secret setting of a plugin) is saved in a kept conversation, in the events
//! of a job or in a log.
//!
//! The scan covers what the app writes about a run: `state/` and `runs/` of the workflow and any
//! log file. `workspaces/*/*/in` holds the data the job was given as it came, which is not a
//! place the app writes a secret into.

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

fn scan(dir: &Path, hits: &mut Vec<String>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.ends_with("workspaces") {
                continue;
            }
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
    let tool = json!({ "tool": { "name": "read", "input": { "data": both } },
                       "tokens_in": 5, "tokens_out": 2 });
    let kr = Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [tool, { "text": "xong", "tokens_in": 9, "tokens_out": 3 }] }),
        &[("ai1", json!({ "prompt": "{{in.ma}}", "keep_key": "D-1" }))],
    );
    kr.store.set("model:m1", API).unwrap();
    kr.store
        .set(&secret_name("plugin", "bi_mat"), PLUGIN)
        .unwrap();

    kr.go(&both);
    let mut hits = vec![];
    scan(&kr.wf(), &mut hits);
    assert!(hits.is_empty(), "{hits:?}");
    let raw = fs::read_to_string(kr.conv_path("ai1", "D-1")).unwrap();
    assert!(raw.matches("***").count() >= 2, "{raw}");

    kr.go(&both);
    let second = &kr.bodies()[2];
    let old = &texts(second)[0].1;
    assert!(
        old.contains("***") && !old.contains(API) && !old.contains(PLUGIN),
        "{old}"
    );
}
