//! G5b P8: the plugin commands each write one line to `actions.jsonl`, never holding a key (PL-28).

use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;

use ahw_core::actions::{self, ActionLog, Filter};
use ahw_core::command::{
    install_plugin_as, remove_plugin_as, set_plugin_enabled_as, set_plugin_setting_as,
};
use ahw_core::context::Context;
use ahw_core::engine::Actor;
use ahw_core::plugins::{PluginManager, StoreKeys};
use ahw_core::retention::Remover;
use ahw_core::secrets::{self, MemStore, SecretStore};
use serde_json::json;

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;

const KEY: &str = "sk-test-9f8e7d6c5b4a";

#[derive(Default)]
struct Trash(RefCell<Vec<String>>);

impl Remover for Trash {
    fn remove(&self, path: &Path) -> io::Result<()> {
        self.0.borrow_mut().push(path.display().to_string());
        Ok(())
    }
}

#[test]
fn pl28_each_plugin_command_writes_one_line_with_the_right_actor_and_no_key() {
    let data = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let toml = format!(
        "{}\n[[setting]]\nkey = \"api\"\nlabel = \"A\"\nkind = \"secret\"\n\n[[setting]]\nkey = \"n\"\nlabel = \"N\"\nkind = \"number\"\nmin = 1\nmax = 5\n",
        rig::block("k_one")
    );
    let one = rig::make(src.path(), "one", &toml);
    let ctx = Context::new();
    let store: Arc<dyn SecretStore> = Arc::new(MemStore::default());
    let _store = secrets::provide(&ctx, store.clone());
    let _log = actions::provide(&ctx, ActionLog::open(data.path()));
    let manager = PluginManager::new(ctx.clone(), data.path());
    let set = |by: Actor, key: &str, value: serde_json::Value| {
        set_plugin_setting_as(&ctx, by, &manager, Some(&*store), "one", key, &value)
    };

    let id = install_plugin_as(&ctx, Actor::User, &manager, &one).unwrap();
    assert_eq!(id, "one");
    set_plugin_enabled_as(&ctx, Actor::Assistant, &manager, "one", false).unwrap();
    set_plugin_enabled_as(&ctx, Actor::User, &manager, "one", true).unwrap();
    set(Actor::User, "api", json!(KEY)).unwrap();
    set(Actor::Assistant, "n", json!(3)).unwrap();
    // A refused value is a failed line, and still no key.
    assert!(set(Actor::User, "n", json!(99)).is_err());
    let trash = Trash::default();
    let keys = StoreKeys(Some(store.clone()));
    remove_plugin_as(&ctx, Actor::User, &manager, &trash, &keys, "one").unwrap();
    assert_eq!(trash.0.borrow().len(), 1);

    let mut lines = ActionLog::open(data.path()).read(&Filter::default());
    lines.reverse(); // oldest first
    let seen: Vec<_> = lines
        .iter()
        .map(|a| (a.command.as_str(), a.by.as_str(), a.target.as_str(), a.ok))
        .collect();
    assert_eq!(
        seen,
        [
            ("install_plugin", "user", "plugin/one", true),
            ("set_plugin_enabled", "assistant", "plugin/one", true),
            ("set_plugin_enabled", "user", "plugin/one", true),
            ("set_plugin_setting", "user", "plugin/one/api", true),
            ("set_plugin_setting", "assistant", "plugin/one/n", true),
            ("set_plugin_setting", "user", "plugin/one/n", false),
            ("remove_plugin", "user", "plugin/one", true),
        ]
    );
    let raw = fs::read_to_string(data.path().join("actions.jsonl")).unwrap();
    assert!(!raw.contains(KEY), "a key reached actions.jsonl: {raw}");
    assert!(!raw.contains("9f8e7d6c5b4a"));
}

#[test]
fn pl28_a_failed_install_is_a_failed_line() {
    let data = tempfile::tempdir().unwrap();
    let ctx = Context::new();
    let _log = actions::provide(&ctx, ActionLog::open(data.path()));
    let manager = PluginManager::new(ctx.clone(), data.path());
    let nothing = data.path().join("nope");
    assert!(install_plugin_as(&ctx, Actor::User, &manager, &nothing).is_err());
    let lines = ActionLog::open(data.path()).read(&Filter::default());
    assert_eq!(lines.len(), 1);
    assert!(!lines[0].ok && lines[0].command == "install_plugin");
}
