//! G5b P3: install a plugin from a folder (PL-06, PL-07, PL-09).

use std::fs;

use ahw_core::context::Context;
use ahw_core::plugins::{InstallError, PluginManager, Status};
use ahw_core::registry;

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{block, make, tool, tree};

#[test]
fn pl06_a_valid_folder_is_copied_registered_and_listed_and_the_source_is_untouched() {
    let data = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let dir = make(
        src.path(),
        "don-mau",
        &format!("{}\n{}", block("k_don"), tool("t_don")),
    );
    let before = tree(&dir);
    let ctx = Context::new();
    let m = PluginManager::new(ctx.clone(), data.path());
    assert_eq!(m.install_dir(&dir).unwrap(), "don-mau");
    assert!(data.path().join("plugins/don-mau/plugin.toml").is_file());
    assert!(data.path().join("plugins/don-mau/run.py").is_file());
    assert!(registry::kinds(&ctx).contains(&"k_don".to_owned()));
    let rows = m.list();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].id.as_str(), rows[0].status.clone()),
        ("don-mau", Status::Enabled)
    );
    assert_eq!(tree(&dir), before);
    // No scratch folder is left.
    assert!(tree(&data.path().join("plugins.tmp")).is_empty());
}

#[test]
fn pl07_a_clash_or_bad_toml_is_refused_and_nothing_is_left() {
    let data = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let ctx = Context::new();
    let m = PluginManager::new(ctx.clone(), data.path());
    m.install_dir(&make(
        src.path(),
        "one",
        &format!("{}\n{}", block("k_one"), tool("t_one")),
    ))
    .unwrap();
    let kinds = registry::kinds(&ctx);
    let installed = tree(&data.path().join("plugins"));

    let same_block = make(src.path(), "two", &block("k_one"));
    let e = m.install_dir(&same_block).unwrap_err();
    assert!(e.to_string().contains("k_one"), "{e}");
    let same_tool = make(src.path(), "three", &tool("t_one"));
    let e = m.install_dir(&same_tool).unwrap_err();
    assert!(e.to_string().contains("t_one"), "{e}");
    let broken = make(src.path(), "four", "[[block]]\nkind = \n");
    let e = m.install_dir(&broken).unwrap_err().to_string();
    assert!(e.contains("plugin.toml") && e.contains("line"), "{e}");

    assert_eq!(registry::kinds(&ctx), kinds, "the registry did not change");
    assert_eq!(
        tree(&data.path().join("plugins")),
        installed,
        "no new folder"
    );
    assert!(
        tree(&data.path().join("plugins.tmp")).is_empty(),
        "no scratch folder"
    );
    assert_eq!(m.list().len(), 1);

    // A clash with a plugin that is switched off is found too.
    m.set_enabled("one", false).unwrap();
    let e = m
        .install_dir(&make(src.path(), "five", &block("k_one")))
        .unwrap_err();
    assert!(matches!(e, InstallError::Clash { .. }), "{e}");
    assert!(e.to_string().contains("k_one") && e.to_string().contains("one"));

    // A folder with no plugin.toml.
    let empty = src.path().join("empty");
    fs::create_dir(&empty).unwrap();
    assert!(matches!(
        m.install_dir(&empty),
        Err(InstallError::NoManifest(_))
    ));
}

#[test]
fn pl09_folder_names_are_a_to_z_digits_dash_underscore_and_never_overwrite() {
    let data = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let m = PluginManager::new(Context::new(), data.path());
    // Upper case and spaces are normalised.
    let id = m
        .install_dir(&make(src.path(), "Đơn Mẫu", &block("k_a")))
        .unwrap_err();
    assert!(
        matches!(id, InstallError::BadName(_)),
        "accents are refused with the reason"
    );
    assert!(id.to_string().contains("a-z"));
    assert_eq!(
        m.install_dir(&make(src.path(), "My Plugin_2", &block("k_b")))
            .unwrap(),
        "my-plugin_2"
    );
    assert!(matches!(
        m.install_dir(&make(src.path(), "a&b", &block("k_c"))),
        Err(InstallError::BadName(_))
    ));
    // The same name again is refused and the first stays as it was.
    let again = make(&src.path().join("other"), "my plugin_2", &block("k_d"));
    let before = fs::read_to_string(data.path().join("plugins/my-plugin_2/plugin.toml")).unwrap();
    assert!(matches!(
        m.install_dir(&again),
        Err(InstallError::Exists(_))
    ));
    assert_eq!(
        fs::read_to_string(data.path().join("plugins/my-plugin_2/plugin.toml")).unwrap(),
        before
    );
}
