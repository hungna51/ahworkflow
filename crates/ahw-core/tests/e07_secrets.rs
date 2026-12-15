//! E-07, E-08 (docs/specs/G5-khung-plugin-tro-ly/g5a-tests.md): the in-memory key store,
//! and where a model's key comes from: its environment variable first, then the store.

use ahw_core::ai::models::{ModelDef, ModelKind};
use ahw_core::ai::provider::ProviderError;
use ahw_core::secrets::{MemStore, SecretStore, key_name, resolve_key};

const VAR: &str = "AHW_E08_KEY";

fn def(key_env: &str) -> ModelDef {
    ModelDef {
        id: "m1".into(),
        name: "M1".into(),
        kind: ModelKind::OpenAi,
        model_id: "x".into(),
        endpoint: "http://127.0.0.1:1/v1".into(),
        key_env: key_env.into(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 1000,
        max_parallel: 1,
    }
}

fn exposed(key: Option<ahw_core::secrets::Secret>) -> Option<String> {
    key.map(|k| k.expose().to_owned())
}

#[test]
fn e07_01_mem_store_sets_gets_overwrites_and_deletes() {
    let store = MemStore::default();
    assert_eq!(store.get("model:a").unwrap(), None);

    store.set("model:a", "one").unwrap();
    assert_eq!(store.get("model:a").unwrap().as_deref(), Some("one"));
    store.set("model:a", "two").unwrap();
    assert_eq!(store.get("model:a").unwrap().as_deref(), Some("two"));

    assert!(store.delete("model:a").unwrap());
    assert!(!store.delete("model:a").unwrap());
    assert_eq!(store.get("model:a").unwrap(), None);
}

#[test]
fn e08_01_a_set_variable_wins_over_the_store() {
    let store = MemStore::default();
    store.set(&key_name("m1"), "from-store").unwrap();
    let env = |n: &str| (n == VAR).then(|| "from-env".to_owned());
    let key = resolve_key(&def(VAR), env, Some(&store)).unwrap();
    assert_eq!(exposed(key).as_deref(), Some("from-env"));
}

#[test]
fn e08_02_an_unset_or_empty_variable_falls_back_to_the_store() {
    let store = MemStore::default();
    store.set(&key_name("m1"), "from-store").unwrap();
    let unset = |_: &str| None;
    let empty = |_: &str| Some(String::new());
    let key = resolve_key(&def(VAR), unset, Some(&store)).unwrap();
    assert_eq!(exposed(key).as_deref(), Some("from-store"));
    let key = resolve_key(&def(VAR), empty, Some(&store)).unwrap();
    assert_eq!(exposed(key).as_deref(), Some("from-store"));
    // A model that names no variable still uses its stored key.
    let key = resolve_key(&def(""), unset, Some(&store)).unwrap();
    assert_eq!(exposed(key).as_deref(), Some("from-store"));
}

#[test]
fn e08_03_neither_is_missing_key_naming_the_variable_only() {
    let store = MemStore::default();
    // Another model's key is in the store; it must not be used or shown.
    store.set(&key_name("other"), "sk-other-secret").unwrap();
    let err = resolve_key(&def(VAR), |_| None, Some(&store)).unwrap_err();
    assert!(
        matches!(err, ProviderError::MissingKey(ref v) if v == VAR),
        "{err}"
    );
    let shown = format!("{err} {err:?}");
    assert!(
        shown.contains(VAR) && !shown.contains("sk-other-secret"),
        "{shown}"
    );

    let err = resolve_key(&def(VAR), |_| None, None).unwrap_err();
    assert!(
        matches!(err, ProviderError::MissingKey(ref v) if v == VAR),
        "{err}"
    );
}

#[test]
fn e08_04_no_variable_and_no_stored_key_sends_none_as_in_g4() {
    let store = MemStore::default();
    assert!(
        resolve_key(&def(""), |_| None, Some(&store))
            .unwrap()
            .is_none()
    );
    assert!(resolve_key(&def(""), |_| None, None).unwrap().is_none());
}
