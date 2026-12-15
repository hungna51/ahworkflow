//! A-10 (docs/specs/G4-phong-ai-model/tests.md): the model command layer
//! lists, adds, updates and removes models, writes `models.json`, and hands
//! back a change object that undoes it.

use std::fs;

use ahw_core::ai::models::{ModelDef, ModelKind, Models};
use ahw_core::command::{add_model, list_models, remove_model, undo_model, update_model};

fn def(id: &str) -> ModelDef {
    ModelDef {
        id: id.to_owned(),
        name: format!("Model {id}"),
        kind: ModelKind::OpenAi,
        model_id: "gpt-x".to_owned(),
        endpoint: "https://api.example.test/v1".to_owned(),
        key_env: "AHW_TEST_KEY".to_owned(),
        price_in: 2.5,
        price_out: 10.0,
        context_tokens: 128_000,
        max_parallel: 4,
    }
}

fn open() -> (tempfile::TempDir, Models) {
    let tmp = tempfile::tempdir().unwrap();
    let models = Models::open(tmp.path().join("models.json"));
    (tmp, models)
}

fn on_disk(tmp: &tempfile::TempDir) -> Vec<ModelDef> {
    let bytes = fs::read(tmp.path().join("models.json")).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn a10_01_a_missing_file_is_an_empty_list() {
    let (tmp, models) = open();
    assert_eq!(list_models(&models).unwrap(), vec![]);
    assert!(
        !tmp.path().join("models.json").exists(),
        "listing writes nothing"
    );
}

#[test]
fn a10_02_add_update_remove_write_models_json_in_order() {
    let (tmp, models) = open();
    add_model(&models, def("a")).unwrap();
    add_model(&models, def("b")).unwrap();
    assert_eq!(list_models(&models).unwrap(), vec![def("a"), def("b")]);
    assert_eq!(on_disk(&tmp), vec![def("a"), def("b")]);

    let cheaper = ModelDef {
        price_in: 0.5,
        ..def("a")
    };
    update_model(&models, cheaper.clone()).unwrap();
    assert_eq!(on_disk(&tmp), vec![cheaper, def("b")]);

    remove_model(&models, "a", &[]).unwrap();
    assert_eq!(on_disk(&tmp), vec![def("b")]);
    // Written atomically: no temp file stays behind.
    assert!(!tmp.path().join("models.json.tmp").exists());
}

#[test]
fn a10_03_the_change_object_undoes_each_command() {
    let (tmp, models) = open();
    let added = add_model(&models, def("a")).unwrap();
    add_model(&models, def("b")).unwrap();
    add_model(&models, def("c")).unwrap();

    // Undo an update: the old model comes back.
    let changed = update_model(
        &models,
        ModelDef {
            name: "Renamed".to_owned(),
            ..def("b")
        },
    )
    .unwrap();
    undo_model(&models, &changed).unwrap();
    assert_eq!(on_disk(&tmp), vec![def("a"), def("b"), def("c")]);

    // Undo a remove: the model returns to the position it had.
    let removed = remove_model(&models, "a", &[]).unwrap();
    assert_eq!(on_disk(&tmp), vec![def("b"), def("c")]);
    undo_model(&models, &removed.change).unwrap();
    assert_eq!(on_disk(&tmp), vec![def("a"), def("b"), def("c")]);

    // Undo an add: gone again.
    undo_model(&models, &added).unwrap();
    assert_eq!(on_disk(&tmp), vec![def("b"), def("c")]);
}

#[test]
fn a10_04_a_wrong_command_changes_nothing() {
    let (tmp, models) = open();
    add_model(&models, def("a")).unwrap();
    let before = fs::read(tmp.path().join("models.json")).unwrap();

    assert!(add_model(&models, def("a")).is_err(), "duplicate id");
    assert!(update_model(&models, def("nope")).is_err(), "unknown id");
    assert!(remove_model(&models, "nope", &[]).is_err(), "unknown id");
    for bad in [
        ModelDef {
            id: String::new(),
            ..def("x")
        },
        ModelDef {
            id: "has space".to_owned(),
            ..def("x")
        },
        ModelDef {
            name: String::new(),
            ..def("x")
        },
        ModelDef {
            max_parallel: 0,
            ..def("x")
        },
        ModelDef {
            context_tokens: 0,
            ..def("x")
        },
        ModelDef {
            price_in: -1.0,
            ..def("x")
        },
        ModelDef {
            price_out: f64::NAN,
            ..def("x")
        },
    ] {
        assert!(add_model(&models, bad.clone()).is_err(), "{bad:?}");
    }
    assert_eq!(fs::read(tmp.path().join("models.json")).unwrap(), before);
}

#[test]
fn a10_05_the_file_keeps_the_name_of_the_key_variable() {
    let (tmp, models) = open();
    add_model(&models, def("a")).unwrap();
    let text = fs::read_to_string(tmp.path().join("models.json")).unwrap();
    assert!(text.contains("AHW_TEST_KEY"));
    assert!(!text.to_lowercase().contains("secret"));
}
