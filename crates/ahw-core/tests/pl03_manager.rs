//! G5b P2: `PluginManager` list (PL-03) and enable/disable without a restart (PL-04).

use std::fs;
use std::path::Path;

use ahw_core::ai::tool;
use ahw_core::context::Context;
use ahw_core::plugins::{PluginManager, Status};
use ahw_core::registry;

fn plugin(data: &Path, name: &str, toml: &str) {
    let d = data.join("plugins").join(name);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("plugin.toml"), toml).unwrap();
}

fn simple(kind: &str, tool: &str) -> String {
    format!(
        "[[block]]\nkind = \"{kind}\"\ncommand = [\"x\"]\n\n[[tool]]\nname = \"{tool}\"\ndescription = \"d\"\ncommand = [\"x\"]\n"
    )
}

fn data() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    plugin(
        d.path(),
        "zeta",
        &format!(
            "[plugin]\ntitle = \"Z\"\nversion = \"2.0\"\ndescription = \"desc\"\n{}",
            simple("kz", "tz")
        ),
    );
    plugin(d.path(), "alpha", &simple("ka", "ta"));
    plugin(
        d.path(),
        "tabby",
        "[[tab]]\nname = \"t\"\ntitle = \"T\"\ncommand = [\"x\"]\n",
    );
    plugin(d.path(), "broken", "[[block]]\nkind = \n");
    d
}

#[test]
fn pl03_list_has_every_plugin_sorted_with_counts_and_status() {
    let d = data();
    let m = PluginManager::new(Context::new(), d.path());
    let rows = m.list();
    let ids: Vec<_> = rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["alpha", "broken", "tabby", "zeta"]);
    let z = &rows[3];
    assert_eq!(
        (z.title.as_str(), z.version.as_str(), z.description.as_str()),
        ("Z", "2.0", "desc")
    );
    assert_eq!((z.blocks, z.tools, z.tabs), (1, 1, 0));
    assert_eq!(z.status, Status::Enabled);
    // No `[plugin]`: the folder name is the title.
    assert_eq!(rows[0].title, "alpha");
    assert_eq!(rows[2].tabs, 1);
    let Status::Error(why) = &rows[1].status else {
        panic!("broken should be an error: {:?}", rows[1].status)
    };
    assert!(why.contains("plugin.toml"), "{why}");
}

#[test]
fn pl04_disabling_removes_only_that_plugin_and_survives_a_restart() {
    let d = data();
    let ctx = Context::new();
    let m = PluginManager::new(ctx.clone(), d.path());
    let has = |kind: &str| registry::kinds(&ctx).contains(&kind.to_owned());
    let has_tool = |t: &str| tool::names(&ctx).contains(&t.to_owned());
    assert!(has("ka") && has("kz") && has_tool("ta") && has_tool("tz"));

    m.set_enabled("zeta", false).unwrap();
    assert!(!has("kz") && !has_tool("tz"));
    assert!(has("ka") && has_tool("ta"), "the others stay");
    let state = fs::read_to_string(d.path().join("plugins.json")).unwrap();
    assert!(state.contains("zeta"), "{state}");
    assert!(!d.path().join("plugins.json.tmp").exists());

    // A new manager (a restart) reads plugins.json and keeps zeta off.
    drop(m);
    let ctx2 = Context::new();
    let m2 = PluginManager::new(ctx2.clone(), d.path());
    assert!(!registry::kinds(&ctx2).contains(&"kz".to_owned()));
    let rows = m2.list();
    assert_eq!(rows[3].status, Status::Disabled);
    assert_eq!(
        rows[3].blocks, 1,
        "a disabled plugin still shows what it has"
    );

    m2.set_enabled("zeta", true).unwrap();
    assert!(registry::kinds(&ctx2).contains(&"kz".to_owned()));
    assert!(tool::names(&ctx2).contains(&"tz".to_owned()));
    assert_eq!(m2.list()[3].status, Status::Enabled);
    assert!(m2.set_enabled("nope", false).is_err());
}
