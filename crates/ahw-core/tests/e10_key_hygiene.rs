//! E-10 (docs/specs/G5-khung-plugin-tro-ly/g5a-tests.md): a key from the store never
//! reaches a file in the data folder, even when the model echoes it in a 401; the error
//! shows `***`; a `Secret` prints as `***` with `Debug`.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/key_rig.rs"]
mod key_rig;

use std::fs;

use ahw_core::ai::models::ModelKind;
use ahw_core::secrets::{MemStore, SecretStore, key_name, resolve_key};
use fake_model::FakeModel;
use key_rig::{files_containing, key_rig, model};
use serde_json::json;

const KEY: &str = "sk-e10-7d1f0b2a-unique";

#[test]
fn e10_01_a_401_echoing_the_stored_key_leaves_no_trace() {
    for kind in [ModelKind::OpenAi, ModelKind::Anthropic] {
        let fake = FakeModel::from_value(json!({ "steps": [{ "status": 401 }] }));
        let endpoint = match kind {
            ModelKind::OpenAi => format!("{}/v1", fake.url),
            _ => fake.url.clone(),
        };
        let rig = key_rig(model(kind, &endpoint), KEY);
        // The data folder files the spec names exist (`models.json` holds `m1`), so the
        // scan below covers them.
        let data = rig.dir.path().join("data");
        assert!(data.join("models.json").is_file());
        fs::write(data.join("settings.json"), "{}").unwrap();
        fs::write(data.join("actions.jsonl"), "").unwrap();

        let err = rig.run().unwrap_err();
        assert!(err.contains("401") && err.contains("***"), "{err}");
        assert!(!err.contains(KEY), "{err}");

        // The fake really got the key: only what was written is clean.
        assert!(fake.requests().iter().all(|r| {
            r.header("x-api-key")
                .or(r.header("authorization"))
                .is_some_and(|k| k.contains(KEY))
        }));
        assert!(
            !files_containing(&rig.wf(), "401").is_empty(),
            "the error was logged"
        );
        for dir in [rig.wf(), data] {
            assert_eq!(files_containing(&dir, KEY), Vec::<String>::new());
        }
    }
}

#[test]
fn e10_02_a_secret_debug_prints_stars() {
    let store = MemStore::default();
    store.set(&key_name("m1"), KEY).unwrap();
    let def = model(ModelKind::OpenAi, "http://127.0.0.1:1/v1");
    let secret = resolve_key(&def, |_| None, Some(&store)).unwrap().unwrap();
    assert_eq!(format!("{secret:?}"), "***");
    assert_eq!(format!("{:?}", Some(&secret)), "Some(***)");
}
