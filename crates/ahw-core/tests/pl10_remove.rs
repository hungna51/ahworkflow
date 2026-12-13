//! G5b P3: removing a plugin (PL-10).

use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::Path;

use ahw_core::context::Context;
use ahw_core::plugins::{Keys, PluginManager};
use ahw_core::registry;
use ahw_core::retention::Remover;

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::block;

#[derive(Default)]
struct Trash(RefCell<Vec<String>>);

impl Remover for Trash {
    fn remove(&self, path: &Path) -> io::Result<()> {
        self.0
            .borrow_mut()
            .push(path.file_name().unwrap().to_string_lossy().into_owned());
        Ok(())
    }
}

#[derive(Default)]
struct Store(RefCell<Vec<String>>);

impl Keys for Store {
    fn delete(&self, name: &str) -> io::Result<()> {
        self.0.borrow_mut().push(name.to_owned());
        Ok(())
    }
}

#[test]
fn pl10_remove_unregisters_hands_the_folder_to_the_remover_and_deletes_its_secret_keys() {
    let data = tempfile::tempdir().unwrap();
    let dir = data.path().join("plugins/p1");
    fs::create_dir_all(&dir).unwrap();
    let toml = format!(
        "{}\n[[setting]]\nkey = \"api\"\nlabel = \"A\"\nkind = \"secret\"\n\n[[setting]]\nkey = \"n\"\nlabel = \"N\"\nkind = \"text\"\n",
        block("k_p1")
    );
    fs::write(dir.join("plugin.toml"), toml).unwrap();
    fs::write(dir.join("settings.json"), r#"{"n":"x"}"#).unwrap();
    let other = data.path().join("plugins/p2");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("plugin.toml"), block("k_p2")).unwrap();
    // Two workflows: one uses the plugin's block twice, one does not.
    for (name, kinds) in [
        ("wf-a", vec!["k_p1", "k_p1", "k_p2"]),
        ("wf-b", vec!["k_p2"]),
    ] {
        let wf = data.path().join("workflows").join(name);
        fs::create_dir_all(&wf).unwrap();
        let blocks: Vec<_> = kinds
            .iter()
            .enumerate()
            .map(|(i, k)| serde_json::json!({ "id": format!("b{i}"), "kind": k }))
            .collect();
        fs::write(
            wf.join("workflow.json"),
            serde_json::json!({ "schema_version": 1, "blocks": blocks, "wires": [] }).to_string(),
        )
        .unwrap();
    }
    let ctx = Context::new();
    let m = PluginManager::new(ctx.clone(), data.path());
    assert_eq!(m.usage("p1").blocks, 2);
    assert_eq!(m.usage("p1").workflows, ["wf-a"]);

    let (trash, store) = (Trash::default(), Store::default());
    let usage = m.remove("p1", &trash, &store).unwrap();
    assert_eq!(
        (usage.blocks, usage.workflows.as_slice()),
        (2, ["wf-a".to_owned()].as_slice())
    );
    assert_eq!(*trash.0.borrow(), ["p1"]);
    assert_eq!(
        *store.0.borrow(),
        ["plugin:p1:api"],
        "only the secret setting's key"
    );
    let kinds = registry::kinds(&ctx);
    assert!(!kinds.contains(&"k_p1".to_owned()) && kinds.contains(&"k_p2".to_owned()));
    let ids: Vec<_> = m.list().into_iter().map(|r| r.id).collect();
    assert_eq!(ids, ["p2"]);
    assert!(m.remove("p1", &trash, &store).is_err(), "already gone");

    // A workflow that used the block still opens; the block just has no type now.
    assert!(ahw_core::engine::Engine::new(&data.path().join("workflows/wf-a"), ctx).is_ok());
}

#[test]
fn pl10_when_the_folder_cannot_be_moved_the_plugin_stays() {
    struct Fails;
    impl Remover for Fails {
        fn remove(&self, _: &Path) -> io::Result<()> {
            Err(io::Error::other("locked"))
        }
    }
    let data = tempfile::tempdir().unwrap();
    let dir = data.path().join("plugins/p1");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("plugin.toml"), block("k_p1")).unwrap();
    let ctx = Context::new();
    let m = PluginManager::new(ctx.clone(), data.path());
    let store = Store::default();
    let e = m.remove("p1", &Fails, &store).unwrap_err();
    assert!(e.to_string().contains("locked"));
    assert!(
        store.0.borrow().is_empty(),
        "keys are kept when nothing was removed"
    );
    assert!(registry::kinds(&ctx).contains(&"k_p1".to_owned()));
    assert_eq!(m.list().len(), 1);
}
