//! A-09 (docs/specs/G4-phong-ai-model/tests.md): a key read from its environment
//! variable never reaches a file in the data folder, even when the model echoes it
//! in a 401; a missing variable is named, its value never.
//!
//! The `ai` block's agent loop comes with T10, so a stand-in block calls the
//! provider the way the loop will and hands its error to the engine, which writes
//! it to the job's events and `run.log`.

#[path = "support/fake_model.rs"]
mod fake_model;

use std::fs;
use std::path::Path;
use std::sync::Arc;

use ahw_core::ai::models::{ModelDef, ModelKind};
use ahw_core::ai::provider::{Anthropic, Message, OpenAi, Provider, Request, redact};
use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::registry::{self, BlockType, Port};
use fake_model::FakeModel;
use serde_json::{Map, json};

const VAR: &str = "AHW_A09_KEY";
const SECRET: &str = "sk-a09-7f3c9e1d-unique";

fn def(kind: ModelKind, endpoint: String) -> ModelDef {
    ModelDef {
        id: "m".into(),
        name: "M".into(),
        kind,
        model_id: "x".into(),
        endpoint,
        key_env: VAR.into(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 1000,
        max_parallel: 1,
    }
}

fn env(name: &str) -> Option<String> {
    (name == VAR).then(|| SECRET.to_owned())
}

fn request() -> Request {
    Request {
        system: String::new(),
        messages: vec![Message::User("chào".into())],
        tools: vec![],
        timeout: std::time::Duration::from_secs(10),
    }
}

/// A block that calls `provider` once and fails with its error.
fn probe(provider: Arc<dyn Provider>) -> BlockType {
    BlockType {
        kind: "ai_probe".to_owned(),
        inputs: vec![Port::new("text", "text")],
        outputs: vec![Port::new("text", "text")],
        config: Map::new(),
        run: Arc::new(move |_| {
            provider
                .complete(&request())
                .map(|r| Map::from_iter([("text".to_owned(), json!(r.text))]))
                .map_err(|e| e.to_string())
        }),
    }
}

fn files_containing(dir: &Path, needle: &str) -> Vec<String> {
    let mut hits = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            hits.extend(files_containing(&path, needle));
        } else if String::from_utf8_lossy(&fs::read(&path).unwrap()).contains(needle) {
            hits.push(path.display().to_string());
        }
    }
    hits
}

fn run_once(provider: Arc<dyn Provider>) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "p", "kind": "ai_probe",
          "inputs": [{ "name": "text", "type": "text" }],
          "outputs": [{ "name": "text", "type": "text" }] }
    ], "wires": [] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let ctx = Context::new();
    let _builtins = registry::register_builtins(&ctx).unwrap();
    let _probe = registry::register(&ctx, probe(provider)).unwrap();
    let engine = Engine::new(tmp.path(), ctx).unwrap();
    engine.trigger("p", Some("chào"), None).unwrap();
    let err = engine.step().unwrap_err().to_string();
    assert!(err.contains("401") && !err.contains(SECRET), "{err}");
    tmp
}

#[test]
fn a09_01_a_401_that_echoes_the_key_leaves_no_trace_in_the_data_folder() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "status": 401 }] }));
    let openai = OpenAi::from_def(&def(ModelKind::OpenAi, format!("{}/v1", fake.url)), env);
    let anthropic = Anthropic::from_def(&def(ModelKind::Anthropic, fake.url.clone()), env);
    let providers: [Arc<dyn Provider>; 2] =
        [Arc::new(openai.unwrap()), Arc::new(anthropic.unwrap())];
    for provider in providers {
        let err = provider.complete(&request()).unwrap_err();
        let (shown, debug) = (err.to_string(), format!("{err:?}"));
        assert!(shown.contains("401") && shown.contains("***"), "{shown}");
        assert!(
            !shown.contains(SECRET) && !debug.contains(SECRET),
            "{debug}"
        );

        let data = run_once(provider);
        assert!(
            !files_containing(data.path(), "401").is_empty(),
            "the error was logged"
        );
        assert_eq!(files_containing(data.path(), SECRET), Vec::<String>::new());
    }
    // The fake really did get the key: only the logs are clean.
    assert!(fake.requests().iter().all(|r| {
        r.header("x-api-key")
            .or(r.header("authorization"))
            .is_some_and(|k| k.contains(SECRET))
    }));
}

#[test]
fn a09_02_a_missing_variable_is_named_and_its_value_never_shown() {
    let missing = |_: &str| None;
    for kind in [ModelKind::OpenAi, ModelKind::Anthropic] {
        let d = def(kind, "http://127.0.0.1:1".into());
        let err = match kind {
            ModelKind::Anthropic => Anthropic::from_def(&d, missing).err(),
            _ => OpenAi::from_def(&d, missing).err(),
        }
        .expect("a missing key is refused");
        assert!(err.to_string().contains(VAR), "{err}");
    }
}

#[test]
fn a09_03_redact_replaces_every_copy_and_leaves_an_empty_key_alone() {
    assert_eq!(redact("k=abc; again abc", "abc"), "k=***; again ***");
    assert_eq!(redact("nothing here", ""), "nothing here");
}
