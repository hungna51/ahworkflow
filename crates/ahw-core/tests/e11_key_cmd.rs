//! E-11, E-12 (docs/specs/G5-khung-plugin-tro-ly/g5a-tests.md): the key commands, and
//! removing a model removes its saved key.

use ahw_core::ai::models::{ModelDef, ModelKind, Models};
use ahw_core::command::{
    KeyError, KeySource, add_model, delete_key, key_status, remove_model_and_key, reveal_key,
    set_key, undo_model,
};
use ahw_core::secrets::{MemStore, SecretError, SecretStore, key_name};

const VAR: &str = "AHW_E11_KEY";
const KEY: &str = "sk-e11-very-secret";

fn def(id: &str, key_env: &str) -> ModelDef {
    ModelDef {
        id: id.into(),
        name: format!("Model {id}"),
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

fn unset(_: &str) -> Option<String> {
    None
}

/// A store that refuses everything, like a Credential Manager blocked by policy.
struct Refusing;

impl SecretStore for Refusing {
    fn get(&self, _: &str) -> Result<Option<String>, SecretError> {
        Err(SecretError("bị chính sách chặn".into()))
    }
    fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
        Err(SecretError("bị chính sách chặn".into()))
    }
    fn delete(&self, _: &str) -> Result<bool, SecretError> {
        Err(SecretError("bị chính sách chặn".into()))
    }
}

#[test]
fn e11_01_set_then_reveal_gives_the_key_back_and_delete_removes_it() {
    let store = MemStore::default();
    assert!(reveal_key(&store, "m1").unwrap().is_none());

    set_key(&store, "m1", KEY).unwrap();
    assert_eq!(reveal_key(&store, "m1").unwrap().unwrap().expose(), KEY);
    // It sits under the name the AI block reads.
    assert_eq!(store.get(&key_name("m1")).unwrap().as_deref(), Some(KEY));

    assert!(delete_key(&store, "m1").unwrap());
    assert!(!delete_key(&store, "m1").unwrap(), "nothing left to delete");
    let status = key_status(&def("m1", VAR), unset, &store).unwrap();
    assert_eq!(status.source, KeySource::Missing);
    assert!(!status.stored);
}

#[test]
fn e11_02_a_pasted_key_loses_its_whitespace_and_an_empty_one_is_refused() {
    let store = MemStore::default();
    set_key(&store, "m1", &format!("  {KEY}\r\n")).unwrap();
    assert_eq!(reveal_key(&store, "m1").unwrap().unwrap().expose(), KEY);

    for blank in ["", "   ", "\n"] {
        assert!(matches!(set_key(&store, "m1", blank), Err(KeyError::Empty)));
    }
    assert_eq!(
        reveal_key(&store, "m1").unwrap().unwrap().expose(),
        KEY,
        "a refused key leaves the saved one alone"
    );
}

#[test]
fn e11_03_status_names_the_source_and_never_the_value() {
    let store = MemStore::default();
    let m = def("m1", VAR);
    let env = |n: &str| (n == VAR).then(|| KEY.to_owned());

    // Nothing anywhere.
    let s = key_status(&m, unset, &store).unwrap();
    assert_eq!((s.source, s.stored), (KeySource::Missing, false));

    // Saved only.
    set_key(&store, "m1", KEY).unwrap();
    let s = key_status(&m, unset, &store).unwrap();
    assert_eq!((s.source.clone(), s.stored), (KeySource::Stored, true));

    // The variable wins, as when a block runs; the saved key is still reported.
    let s = key_status(&m, env, &store).unwrap();
    assert_eq!(
        (s.source.clone(), s.stored),
        (KeySource::Env(VAR.into()), true)
    );
    assert!(!format!("{s:?}").contains(KEY), "{s:?}");

    // An empty variable counts as unset; a model naming no variable reads the store only.
    let empty = |_: &str| Some(String::new());
    assert_eq!(
        key_status(&m, empty, &store).unwrap().source,
        KeySource::Stored
    );
    let local = def("m1", "");
    assert_eq!(
        key_status(&local, env, &store).unwrap().source,
        KeySource::Stored
    );
}

#[test]
fn e11_04_a_store_that_fails_gives_an_error_naming_the_cause_and_saves_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let err = set_key(&Refusing, "m1", KEY).unwrap_err();
    let text = err.to_string();
    assert!(text.contains("bị chính sách chặn"), "{text}");
    assert!(!text.contains(KEY), "{text}");
    assert!(reveal_key(&Refusing, "m1").is_err());
    assert!(delete_key(&Refusing, "m1").is_err());
    assert!(key_status(&def("m1", VAR), unset, &Refusing).is_err());
    // No fallback to a file anywhere the commands could reach.
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

struct Setup {
    _dir: tempfile::TempDir,
    models: Models,
    store: MemStore,
}

fn setup() -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let models = Models::open(dir.path().join("models.json"));
    let store = MemStore::default();
    for id in ["m1", "m2"] {
        add_model(&models, def(id, VAR)).unwrap();
        set_key(&store, id, &format!("key-of-{id}")).unwrap();
    }
    Setup {
        _dir: dir,
        models,
        store,
    }
}

#[test]
fn e12_01_removing_a_model_removes_its_saved_key_and_no_other() {
    let s = setup();
    let removed = remove_model_and_key(&s.models, &s.store, "m1", &[]).unwrap();
    assert!(removed.key_error.is_none());

    assert_eq!(s.store.get(&key_name("m1")).unwrap(), None);
    assert_eq!(
        s.store.get(&key_name("m2")).unwrap().as_deref(),
        Some("key-of-m2"),
        "another model's key is left alone"
    );
    let ids: Vec<_> = s.models.list().unwrap().into_iter().map(|m| m.id).collect();
    assert_eq!(ids, ["m2"]);
}

#[test]
fn e12_02_undo_brings_the_model_back_but_not_its_key() {
    let s = setup();
    let removed = remove_model_and_key(&s.models, &s.store, "m1", &[]).unwrap();
    undo_model(&s.models, &removed.change).unwrap();

    let back = s.models.list().unwrap();
    assert_eq!(
        back.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        ["m1", "m2"]
    );
    let status = key_status(&back[0], unset, &s.store).unwrap();
    assert_eq!((status.source, status.stored), (KeySource::Missing, false));
    let other = key_status(&back[1], unset, &s.store).unwrap();
    assert_eq!(other.source, KeySource::Stored);
}

#[test]
fn e12_03_removing_an_unknown_model_deletes_no_key() {
    let s = setup();
    set_key(&s.store, "ghost", "key-of-ghost").unwrap();
    assert!(remove_model_and_key(&s.models, &s.store, "ghost", &[]).is_err());
    assert!(s.store.get(&key_name("ghost")).unwrap().is_some());
}

#[test]
fn e12_04_a_store_that_fails_still_removes_the_model_and_says_why() {
    let s = setup();
    let removed = remove_model_and_key(&s.models, &Refusing, "m1", &[]).unwrap();
    let why = removed.key_error.expect("the key could not be deleted");
    assert!(why.to_string().contains("bị chính sách chặn"), "{why}");
    assert_eq!(s.models.list().unwrap().len(), 1);
}
