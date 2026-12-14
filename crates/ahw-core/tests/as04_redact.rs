//! G5d1 D1: the redactor (AS-04).

use std::collections::HashMap;

use ahw_core::ai::models::{ModelDef, ModelKind};
use ahw_core::assistant::Redactor;
use ahw_core::secrets::{MemStore, SecretStore, key_name};

fn def(id: &str, var: &str) -> ModelDef {
    ModelDef {
        id: id.into(),
        name: id.into(),
        kind: ModelKind::OpenAi,
        model_id: "x".into(),
        endpoint: String::new(),
        key_env: var.into(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 1000,
        max_parallel: 1,
    }
}

#[test]
fn as04_masks_every_known_key_everywhere() {
    let r = Redactor::new(["sk-secret-123", "abc"]);
    assert_eq!(r.redact("use sk-secret-123 now"), "use *** now");
    assert_eq!(r.redact("xsk-secret-123y sk-secret-123"), "x***y ***");
    assert_eq!(
        r.redact("short abc key"),
        "short *** key",
        "keys under 6 chars still masked"
    );
    assert_eq!(
        r.redact("sk-secr\net-123"),
        "***",
        "a key wrapped over lines"
    );
    assert_eq!(
        r.redact("sk-secr\r\net-123 and sk-secret-123"),
        "*** and ***"
    );
    assert_eq!(r.redact("nothing to hide"), "nothing to hide");
    assert_eq!(
        Redactor::new([""]).redact("same"),
        "same",
        "an empty key masks nothing"
    );
}

#[test]
fn as04_collects_env_store_and_plugin_keys() {
    let store = MemStore::default();
    store.set(&key_name("m2"), "stored-key-2").unwrap();
    store.set("plugin:p:token", "plugin-token-9").unwrap();
    let env: HashMap<&str, &str> = [("VAR1", "env-key-1")].into();
    let r = Redactor::collect(
        &[def("m1", "VAR1"), def("m2", "VAR2"), def("m3", "")],
        |n| env.get(n).map(|v| (*v).to_owned()),
        Some(&store),
        &["plugin:p:token".to_owned(), "plugin:p:gone".to_owned()],
    );
    for key in ["env-key-1", "stored-key-2", "plugin-token-9"] {
        assert_eq!(r.redact(&format!("a {key} b")), "a *** b", "{key}");
    }
    assert_eq!(r.redact("other-value"), "other-value");
}

#[test]
fn as04_the_chat_log_never_holds_a_key() {
    use ahw_core::assistant::session::{SessionEvent, SessionLog};
    use std::sync::Arc;
    let dir = tempfile::tempdir().unwrap();
    let log = SessionLog::open(dir.path().join("s"))
        .unwrap()
        .with_redactor(Arc::new(Redactor::new(["sk-secret-123"])));
    log.append(&SessionEvent::User {
        text: "my key is sk-secret-123".into(),
    })
    .unwrap();
    log.append(&SessionEvent::ToolCall {
        id: "t".into(),
        tool: "x".into(),
        args: serde_json::json!({"v": "sk-secret-123"}),
        level: "direct".into(),
    })
    .unwrap();
    let file = std::fs::read_to_string(dir.path().join("s/events.jsonl")).unwrap();
    assert!(
        !file.contains("sk-secret-123") && file.contains("***"),
        "{file}"
    );
}
