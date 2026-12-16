//! G9 B1: replacing an installed plugin while keeping its settings, secrets and workflow state
//! (PL28-01 through PL28-20 from `docs/specs/G9-cai-de-plugin/tests.md`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ahw_core::actions::{self, ActionLog};
use ahw_core::command::replace_plugin_as;
use ahw_core::context::Context;
use ahw_core::engine::{Actor, BlockState};
use ahw_core::host::Host;
use ahw_core::plugin_limits::{self, PluginLimits};
use ahw_core::plugin_settings::{self, CEILING_KEY, load_values, save_value, secret_name};
use ahw_core::plugins::{
    InstallError, Keys, MAX_ZIP_ENTRIES, PluginManager, Status, StoreKeys, disabled_owner,
};
use ahw_core::registry;
use ahw_core::retention::Remover;
use ahw_core::secrets::{self, MemStore, SecretStore};
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{block, make, tool, tree};

const TEST_PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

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
struct MemKeys(Mutex<HashMap<String, String>>);

impl MemKeys {
    fn insert(&self, k: &str, v: &str) {
        self.0.lock().unwrap().insert(k.to_owned(), v.to_owned());
    }
    fn get(&self, k: &str) -> Option<String> {
        self.0.lock().unwrap().get(k).cloned()
    }
}

impl Keys for MemKeys {
    fn delete(&self, name: &str) -> io::Result<()> {
        self.0.lock().unwrap().remove(name);
        Ok(())
    }
}

fn zip_of(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let path = dir.join(name);
    let mut z = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (n, bytes) in files {
        z.start_file(*n, opts).unwrap();
        z.write_all(bytes).unwrap();
    }
    z.finish().unwrap();
    path
}

fn setup() -> (
    tempfile::TempDir,
    tempfile::TempDir,
    Context,
    Vec<ahw_core::context::Registration>,
    PluginManager,
) {
    let data = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let ctx = Context::new();
    let builtins = registry::register_builtins(&ctx).unwrap();
    let m = PluginManager::new(ctx.clone(), data.path());
    (data, src, ctx, builtins, m)
}

fn make_with(parent: &Path, name: &str, toml: &str, extra: &[(&str, &[u8])]) -> PathBuf {
    let d = make(parent, name, toml);
    for (rel, bytes) in extra {
        let p = d.join(rel);
        if let Some(p_dir) = p.parent() {
            fs::create_dir_all(p_dir).unwrap();
        }
        fs::write(p, bytes).unwrap();
    }
    d
}

fn manifest(title: &str, version: &str, body: &str) -> String {
    format!("[plugin]\ntitle = \"{title}\"\nversion = \"{version}\"\n\n{body}\n")
}

#[test]
fn pl28_01_existing_install_apis_still_refuse_duplicate_names() {
    let (data, src, _ctx, _regs, m) = setup();
    let v1 = make(
        src.path(),
        "alpha",
        &manifest("Alpha", "1.0.0", &block("k_a")),
    );
    m.install_dir(&v1).unwrap();
    let v2 = make(
        &src.path().join("next"),
        "alpha",
        &manifest("Alpha", "2.0.0", &block("k_a")),
    );
    assert!(matches!(m.install_dir(&v2), Err(InstallError::Exists(_))));
    assert!(matches!(m.preview_dir(&v2), Err(InstallError::Exists(_))));
    let z = zip_of(
        src.path(),
        "alpha.zip",
        &[(
            "plugin.toml",
            manifest("Alpha", "2.0.0", &block("k_a")).as_bytes(),
        )],
    );
    assert!(matches!(m.install_zip(&z), Err(InstallError::Exists(_))));
    assert!(matches!(m.preview_zip(&z), Err(InstallError::Exists(_))));
    assert_eq!(m.info("alpha").unwrap().version, "1.0.0");
    assert!(tree(&data.path().join("plugins.tmp")).is_empty());
}

#[test]
fn pl28_02_replace_when_absent_installs_as_new() {
    let (data, src, ctx, _regs, m) = setup();
    let d = make(
        src.path(),
        "moi",
        &manifest("Mới", "1.0.0", &block("k_moi")),
    );
    let (trash, keys) = (Trash::default(), MemKeys::default());
    let rep = m.replace_dir(&d, &trash, &keys).unwrap();
    assert!(!rep.replaced);
    assert_eq!(rep.old_version, None);
    assert_eq!(rep.info.id, "moi");
    assert!(trash.0.borrow().is_empty());
    assert!(registry::kinds(&ctx).contains(&"k_moi".to_owned()));

    let z = zip_of(
        src.path(),
        "tu-zip.zip",
        &[(
            "plugin.toml",
            manifest("Zip", "1.1.0", &block("k_zip")).as_bytes(),
        )],
    );
    let rep2 = m.replace_zip(&z, &trash, &keys).unwrap();
    assert!(!rep2.replaced);
    assert_eq!(rep2.info.id, "tu-zip");
    assert!(tree(&data.path().join("plugins.tmp")).is_empty());
}

#[test]
fn pl28_03_replace_zip_honors_unpack_and_safety_limits() {
    let (data, src, _ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());
    let v1 = make(src.path(), "pz", &manifest("PZ", "1.0.0", &block("k_pz")));
    m.install_dir(&v1).unwrap();

    // Valid zip with one subfolder.
    let z_ok = zip_of(
        src.path(),
        "pz.zip",
        &[(
            "pz/plugin.toml",
            manifest("PZ", "1.2.0", &block("k_pz")).as_bytes(),
        )],
    );
    let rep = m.replace_zip(&z_ok, &trash, &keys).unwrap();
    assert!(rep.replaced);
    assert_eq!(rep.info.version, "1.2.0");

    // Path traversal, missing manifest, too many entries, bad name: all refused, v1.2.0 stays.
    let evil = zip_of(
        src.path(),
        "evil.zip",
        &[
            (
                "plugin.toml",
                manifest("PZ", "9.0.0", &block("k_pz")).as_bytes(),
            ),
            ("../escape.txt", b"x"),
        ],
    );
    let evil_pz = src.path().join("pz.zip");
    fs::copy(&evil, &evil_pz).unwrap();
    assert!(matches!(
        m.replace_zip(&evil_pz, &trash, &keys),
        Err(InstallError::Zip(_))
    ));

    let no_toml = zip_of(src.path(), "pz_none.zip", &[("readme.txt", b"hi")]);
    fs::copy(&no_toml, &evil_pz).unwrap();
    assert!(matches!(
        m.replace_zip(&evil_pz, &trash, &keys),
        Err(InstallError::NoManifest(_))
    ));

    let mut many: Vec<(String, Vec<u8>)> = (0..=MAX_ZIP_ENTRIES)
        .map(|i| (format!("f{i}.txt"), vec![]))
        .collect();
    many.push((
        "plugin.toml".into(),
        manifest("PZ", "9.0.0", &block("k_pz")).into_bytes(),
    ));
    let refs: Vec<(&str, &[u8])> = many
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    let big = zip_of(src.path(), "many.zip", &refs);
    fs::copy(&big, &evil_pz).unwrap();
    assert!(matches!(
        m.replace_zip(&evil_pz, &trash, &keys),
        Err(InstallError::Zip(_))
    ));

    let bad_name = make(
        src.path(),
        "a&b",
        &manifest("Bad", "1.0.0", &block("k_bad")),
    );
    assert!(matches!(
        m.replace_dir(&bad_name, &trash, &keys),
        Err(InstallError::BadName(_))
    ));
    assert_eq!(m.info("pz").unwrap().version, "1.2.0");
    assert!(tree(&data.path().join("plugins.tmp")).is_empty());
}

#[test]
fn pl28_04_versions_files_ceiling_and_secrets_kept_across_replace() {
    let (data, src, _ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());
    let decls = "[[setting]]\nkey = \"ten\"\nlabel = \"Tên\"\nkind = \"text\"\n\n[[setting]]\nkey = \"api\"\nlabel = \"API\"\nkind = \"secret\"\n";
    let v1 = make_with(
        src.path(),
        "teams",
        &format!(
            "[listen]\ncommand = [\"x\"]\n{}",
            manifest("Teams", "1.0.0", &format!("{}\n{decls}", block("k_t")))
        ),
        &[("legacy.txt", b"old")],
    );
    m.install_dir(&v1).unwrap();
    let pdir = m.plugin_dir("teams");
    save_value(
        &pdir,
        &m.info("teams").unwrap().settings,
        "ten",
        &json!("giá trị cũ"),
        None,
    )
    .unwrap();
    plugin_settings::set_ceiling(&pdir, 7).unwrap();
    keys.insert(&secret_name("teams", "api"), "SECRET-KEY-999");

    // Equal, higher, and lower versions all work; decoy settings.json in source is ignored.
    for (ver, expected_old) in [("2.0.0", "1.0.0"), ("2.0.0", "2.0.0"), ("0.9.0", "2.0.0")] {
        let next = make_with(
            &src.path().join(ver),
            "teams",
            &manifest("Teams", ver, &format!("{}\n{decls}", block("k_t"))),
            &[
                ("settings.json", br#"{"ten":"GIA-MAO"}"#),
                ("fresh.txt", b"new"),
            ],
        );
        let rep = m.replace_dir(&next, &trash, &keys).unwrap();
        assert!(rep.replaced);
        assert_eq!(rep.old_version.as_deref(), Some(expected_old));
        assert_eq!(rep.info.version, ver);
        assert!(!format!("{rep:?}").contains("SECRET-KEY-999"));
    }

    assert!(!pdir.join("legacy.txt").exists(), "old extra file removed");
    assert!(pdir.join("fresh.txt").is_file());
    assert_eq!(
        load_values(&pdir, &m.info("teams").unwrap().settings).get("ten"),
        Some(&json!("giá trị cũ"))
    );
    assert_eq!(plugin_settings::ceiling(&pdir), 7);
    let saved_raw = fs::read_to_string(pdir.join("settings.json")).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&saved_raw).unwrap()[CEILING_KEY],
        json!(7)
    );
    assert_eq!(
        keys.get(&secret_name("teams", "api")).as_deref(),
        Some("SECRET-KEY-999")
    );
    assert_eq!(trash.0.borrow().len(), 3);
    assert!(tree(&data.path().join("plugins.tmp")).is_empty());
}

#[test]
fn pl28_05_enabled_and_disabled_states_are_preserved() {
    let (_data, src, ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());

    let p_on = make(src.path(), "on_p", &manifest("On", "1.0.0", &block("k_on")));
    let p_off = make(
        src.path(),
        "off_p",
        &manifest("Off", "1.0.0", &block("k_off")),
    );
    m.install_dir(&p_on).unwrap();
    m.install_dir(&p_off).unwrap();
    m.set_enabled("off_p", false).unwrap();

    let p_on_2 = make(
        &src.path().join("v2"),
        "on_p",
        &manifest("On", "2.0.0", &block("k_on_2")),
    );
    let p_off_2 = make(
        &src.path().join("v2"),
        "off_p",
        &manifest("Off", "2.0.0", &block("k_off_2")),
    );
    m.replace_dir(&p_on_2, &trash, &keys).unwrap();
    m.replace_dir(&p_off_2, &trash, &keys).unwrap();

    let rows = m.list();
    assert_eq!(
        rows.iter().find(|r| r.id == "on_p").unwrap().status,
        Status::Enabled
    );
    assert_eq!(
        rows.iter().find(|r| r.id == "off_p").unwrap().status,
        Status::Disabled
    );
    assert!(registry::kinds(&ctx).contains(&"k_on_2".to_owned()));
    assert!(!registry::kinds(&ctx).contains(&"k_off_2".to_owned()));
    assert_eq!(disabled_owner(&ctx, "k_off_2").as_deref(), Some("off_p"));
}

#[test]
fn pl28_06_clashes_and_single_plugin_rename_hint() {
    let (_data, src, _ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());

    m.install_dir(&make(
        src.path(),
        "alpha",
        &manifest(
            "Alpha",
            "1.0.0",
            &format!("{}\n{}", block("k_a"), tool("t_a")),
        ),
    ))
    .unwrap();
    m.install_dir(&make(
        src.path(),
        "beta",
        &manifest("Beta", "1.0.0", &block("k_b")),
    ))
    .unwrap();
    m.set_enabled("beta", false).unwrap();

    // Same block and tool names on replace of `alpha` are allowed.
    let alpha2 = make(
        &src.path().join("r"),
        "alpha",
        &manifest(
            "Alpha",
            "2.0.0",
            &format!("{}\n{}", block("k_a"), tool("t_a")),
        ),
    );
    assert!(m.replace_dir(&alpha2, &trash, &keys).is_ok());

    // Clash with built-in (`manual_input`) or another plugin (enabled or disabled) is refused.
    let builtin_clash = make(
        &src.path().join("c1"),
        "alpha",
        &manifest("Alpha", "3.0.0", &block("manual_input")),
    );
    assert!(m.replace_dir(&builtin_clash, &trash, &keys).is_err());

    let other_clash = make(
        &src.path().join("c2"),
        "alpha",
        &manifest("Alpha", "3.0.0", &block("k_b")),
    );
    let e = m.replace_dir(&other_clash, &trash, &keys).unwrap_err();
    assert!(e.to_string().contains("k_b") && e.to_string().contains("beta"));
    assert_eq!(m.info("alpha").unwrap().version, "2.0.0");

    // Normal install clashing with one enabled plugin or one disabled plugin suggests renaming.
    let copy_a = make(
        &src.path().join("n1"),
        "alpha-2",
        &manifest("A", "2.0", &block("k_a")),
    );
    let err_on = m.install_dir(&copy_a).unwrap_err().to_string();
    assert!(
        err_on.contains("rename") && err_on.contains("`alpha`") && err_on.contains("`k_a`"),
        "{err_on}"
    );

    let copy_b = make(
        &src.path().join("n2"),
        "beta-2",
        &manifest("B", "2.0", &block("k_b")),
    );
    let err_off = m.install_dir(&copy_b).unwrap_err().to_string();
    assert!(
        err_off.contains("rename") && err_off.contains("`beta`") && err_off.contains("`k_b`"),
        "{err_off}"
    );

    // Clash with two different plugins gives no single-plugin rename hint.
    let both = make(
        &src.path().join("n3"),
        "combo",
        &manifest(
            "Combo",
            "1.0",
            &format!("{}\n{}", block("k_a"), block("k_b")),
        ),
    );
    let err_both = m.install_dir(&both).unwrap_err().to_string();
    assert!(
        !err_both.contains("đổi tên") && !err_both.contains("rename"),
        "{err_both}"
    );
}

#[test]
fn pl28_07_invalid_new_version_leaves_old_plugin_untouched() {
    let (data, src, ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());
    let decls = "[[setting]]\nkey = \"k\"\nlabel = \"K\"\nkind = \"text\"\n";
    let v1 = make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &format!("{}\n{decls}", block("k_p"))),
    );
    m.install_dir(&v1).unwrap();
    let pdir = m.plugin_dir("p");
    save_value(
        &pdir,
        &m.info("p").unwrap().settings,
        "k",
        &json!("giữ"),
        None,
    )
    .unwrap();
    let before = tree(&pdir);

    let broken = make(&src.path().join("bad"), "p", "[[block]]\nkind =\n");
    assert!(m.preview_replace_dir(&broken).is_err());
    assert!(m.replace_dir(&broken, &trash, &keys).is_err());

    let missing = src.path().join("missing/p");
    fs::create_dir_all(&missing).unwrap();
    assert!(matches!(
        m.replace_dir(&missing, &trash, &keys),
        Err(InstallError::NoManifest(_))
    ));

    assert_eq!(tree(&pdir), before);
    assert!(trash.0.borrow().is_empty());
    assert!(registry::kinds(&ctx).contains(&"k_p".to_owned()));
    assert_eq!(
        load_values(&pdir, &m.info("p").unwrap().settings).get("k"),
        Some(&json!("giữ"))
    );
    assert!(tree(&data.path().join("plugins.tmp")).is_empty());
}

#[test]
fn pl28_08_locked_folder_or_remover_failure_keeps_old_plugin_and_settings() {
    struct FailRemover;
    impl Remover for FailRemover {
        fn remove(&self, _: &Path) -> io::Result<()> {
            Err(io::Error::other("trash full"))
        }
    }

    let (data, src, ctx, _regs, m) = setup();
    let keys = MemKeys::default();
    let decls = "[[setting]]\nkey = \"api\"\nlabel = \"API\"\nkind = \"secret\"\n\n[[setting]]\nkey = \"n\"\nlabel = \"N\"\nkind = \"text\"\n";
    let v1 = make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &format!("{}\n{decls}", block("k_p"))),
    );
    m.install_dir(&v1).unwrap();
    let pdir = m.plugin_dir("p");
    save_value(
        &pdir,
        &m.info("p").unwrap().settings,
        "n",
        &json!("old-v"),
        None,
    )
    .unwrap();
    keys.insert(&secret_name("p", "api"), "SECRET-KEEP");

    // (b) Remover fails after swap: must roll back cleanly before touching settings or secrets.
    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &block("k_p2")),
    );
    let err = m.replace_dir(&v2, &FailRemover, &keys).unwrap_err();
    assert!(err.to_string().contains("trash full"), "{err}");
    assert_eq!(m.info("p").unwrap().version, "1.0.0");
    assert!(registry::kinds(&ctx).contains(&"k_p".to_owned()));
    assert!(!registry::kinds(&ctx).contains(&"k_p2".to_owned()));
    assert_eq!(
        keys.get(&secret_name("p", "api")).as_deref(),
        Some("SECRET-KEEP")
    );
    assert_eq!(
        load_values(&pdir, &m.info("p").unwrap().settings).get("n"),
        Some(&json!("old-v"))
    );
    assert!(tree(&data.path().join("plugins.tmp")).is_empty());

    // (a) Open handle inside folder on Windows prevents renaming: old plugin intact.
    #[cfg(windows)]
    {
        let _hold = fs::File::open(pdir.join("plugin.toml")).unwrap();
        let trash = Trash::default();
        let res = m.replace_dir(&v2, &trash, &keys);
        drop(_hold);
        assert!(res.is_err(), "locked folder must fail cleanly");
        assert_eq!(m.info("p").unwrap().version, "1.0.0");
        assert!(registry::kinds(&ctx).contains(&"k_p".to_owned()));
        assert_eq!(
            keys.get(&secret_name("p", "api")).as_deref(),
            Some("SECRET-KEEP")
        );
        assert!(tree(&data.path().join("plugins.tmp")).is_empty());
    }
}

#[test]
fn pl28_09_broken_plugin_can_be_replaced_and_keeps_settings_and_disabled_state() {
    let (data, src, ctx, _regs, _m) = setup();
    let pdir = data.path().join("plugins/broken");
    fs::create_dir_all(&pdir).unwrap();
    fs::write(pdir.join("plugin.toml"), "[[block]]\nkind =\n").unwrap();
    fs::write(pdir.join("settings.json"), r#"{"ten":"giữ"}"#).unwrap();
    fs::write(
        data.path().join("plugins.json"),
        r#"{"disabled":["broken"]}"#,
    )
    .unwrap();

    let m = PluginManager::new(ctx.clone(), data.path());
    assert!(matches!(m.list()[0].status, Status::Error(_)));

    let fix = make(
        src.path(),
        "broken",
        &manifest(
            "Fixed",
            "1.0.0",
            &format!(
                "{}\n[[setting]]\nkey = \"ten\"\nlabel = \"Tên\"\nkind = \"text\"\n",
                block("k_fix")
            ),
        ),
    );
    let preview = m.preview_replace_dir(&fix).unwrap();
    assert_eq!(preview.old_version, None);
    assert!(preview.removed_blocks.is_empty());
    assert!(preview.settings.removed_secrets.is_empty());

    let (trash, keys) = (Trash::default(), MemKeys::default());
    let rep = m.replace_dir(&fix, &trash, &keys).unwrap();
    assert!(rep.replaced);
    assert_eq!(rep.old_version, None);
    assert_eq!(m.list()[0].status, Status::Disabled);
    assert!(!registry::kinds(&ctx).contains(&"k_fix".to_owned()));
    assert_eq!(
        load_values(&pdir, &m.info("broken").unwrap().settings).get("ten"),
        Some(&json!("giữ"))
    );
}

#[test]
fn pl28_10_setting_additions_removals_and_report_fields() {
    let (_data, src, _ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());
    let s1 = "[[setting]]\nkey = \"keep\"\nlabel = \"Keep\"\nkind = \"text\"\n\n[[setting]]\nkey = \"drop\"\nlabel = \"Drop\"\nkind = \"text\"\n";
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest(
            "P",
            "1.0.0",
            &format!("{}\n{}\n{s1}", block("k1"), tool("t1")),
        ),
    ))
    .unwrap();
    let pdir = m.plugin_dir("p");
    save_value(
        &pdir,
        &m.info("p").unwrap().settings,
        "keep",
        &json!("giá trị"),
        None,
    )
    .unwrap();
    save_value(
        &pdir,
        &m.info("p").unwrap().settings,
        "drop",
        &json!("cũ"),
        None,
    )
    .unwrap();

    let s2 = "[[setting]]\nkey = \"keep\"\nlabel = \"Keep\"\nkind = \"text\"\n\n[[setting]]\nkey = \"added\"\nlabel = \"Added\"\nkind = \"number\"\ndefault = 42\n";
    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &format!("{}\n{s2}", block("k2"))),
    );
    let rep = m.replace_dir(&v2, &trash, &keys).unwrap();
    assert_eq!(rep.info.id, "p");
    assert_eq!(rep.old_version.as_deref(), Some("1.0.0"));
    assert_eq!(rep.info.version, "2.0.0");
    assert!(!rep.info.commands.is_empty());
    assert_eq!(rep.removed_blocks, ["k1"]);
    assert_eq!(rep.removed_tools, ["t1"]);

    let vals = load_values(&pdir, &m.info("p").unwrap().settings);
    assert_eq!(vals.get("keep"), Some(&json!("giá trị")));
    assert_eq!(vals.get("added"), Some(&json!(42)));
    assert_eq!(vals.get("drop"), None);
}

#[test]
fn pl28_11_dropped_or_plain_converted_secrets_are_deleted_without_exposing_values() {
    let (_data, src, _ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());
    let s1 = "[[setting]]\nkey = \"s_drop\"\nlabel = \"S1\"\nkind = \"secret\"\n\n[[setting]]\nkey = \"s_plain\"\nlabel = \"S2\"\nkind = \"secret\"\n";
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &format!("{}\n{s1}", block("k1"))),
    ))
    .unwrap();
    keys.insert(&secret_name("p", "s_drop"), "SECRET-VAL-1");
    keys.insert(&secret_name("p", "s_plain"), "SECRET-VAL-2");

    let s2 =
        "[[setting]]\nkey = \"s_plain\"\nlabel = \"S2\"\nkind = \"text\"\ndefault = \"mac-dinh\"\n";
    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &format!("{}\n{s2}", block("k1"))),
    );
    let prev = m.preview_replace_dir(&v2).unwrap();
    assert_eq!(prev.settings.removed_secrets, ["s_drop", "s_plain"]);
    let rep = m.replace_dir(&v2, &trash, &keys).unwrap();
    assert_eq!(rep.settings.removed_secrets, ["s_drop", "s_plain"]);
    assert_eq!(keys.get(&secret_name("p", "s_drop")), None);
    assert_eq!(keys.get(&secret_name("p", "s_plain")), None);

    let disk = fs::read_to_string(m.plugin_dir("p").join("settings.json")).unwrap_or_default();
    assert!(!disk.contains("SECRET-VAL-1") && !disk.contains("SECRET-VAL-2"));
    assert!(!format!("{prev:?}{rep:?}").contains("SECRET-VAL"));
    assert_eq!(
        load_values(&m.plugin_dir("p"), &m.info("p").unwrap().settings).get("s_plain"),
        Some(&json!("mac-dinh"))
    );
}

#[test]
fn pl28_12_invalid_plain_settings_and_plain_to_secret_are_reset() {
    let (_data, src, _ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());
    let s1 = "[[setting]]\nkey = \"c\"\nlabel = \"C\"\nkind = \"choice\"\nchoices = [\"a\", \"b\"]\n\n[[setting]]\nkey = \"n\"\nlabel = \"N\"\nkind = \"number\"\nmin = 1\nmax = 100\n\n[[setting]]\nkey = \"t_to_n\"\nlabel = \"T\"\nkind = \"text\"\n\n[[setting]]\nkey = \"p_to_s\"\nlabel = \"P\"\nkind = \"text\"\n";
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &format!("{}\n{s1}", block("k1"))),
    ))
    .unwrap();
    let pdir = m.plugin_dir("p");
    let d1 = m.info("p").unwrap().settings;
    save_value(&pdir, &d1, "c", &json!("b"), None).unwrap();
    save_value(&pdir, &d1, "n", &json!(80), None).unwrap();
    save_value(&pdir, &d1, "t_to_n", &json!("chu"), None).unwrap();
    save_value(&pdir, &d1, "p_to_s", &json!("plain-old"), None).unwrap();

    let s2 = "[[setting]]\nkey = \"c\"\nlabel = \"C\"\nkind = \"choice\"\nchoices = [\"a\", \"z\"]\ndefault = \"a\"\n\n[[setting]]\nkey = \"n\"\nlabel = \"N\"\nkind = \"number\"\nmin = 1\nmax = 50\ndefault = 10\n\n[[setting]]\nkey = \"t_to_n\"\nlabel = \"T\"\nkind = \"number\"\ndefault = 5\n\n[[setting]]\nkey = \"p_to_s\"\nlabel = \"P\"\nkind = \"secret\"\n";
    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &format!("{}\n{s2}", block("k1"))),
    );
    let rep = m.replace_dir(&v2, &trash, &keys).unwrap();
    assert_eq!(rep.settings.reset_settings, ["c", "n", "p_to_s", "t_to_n"]);

    let vals = load_values(&pdir, &m.info("p").unwrap().settings);
    assert_eq!(vals.get("c"), Some(&json!("a")));
    assert_eq!(vals.get("n"), Some(&json!(10)));
    assert_eq!(vals.get("t_to_n"), Some(&json!(5)));
    assert_eq!(vals.get("p_to_s"), None);
    let raw = fs::read_to_string(pdir.join("settings.json")).unwrap();
    assert!(!raw.contains("plain-old"));
    assert_eq!(keys.get(&secret_name("p", "p_to_s")), None);
}

#[test]
fn pl28_13_dropped_block_kind_warns_keeps_workflow_file_and_fails_cleanly_at_runtime() {
    let (data, src, ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest(
            "P",
            "1.0.0",
            &format!("{}\n{}", block("k_old"), block("k_keep")),
        ),
    ))
    .unwrap();
    let wf = data.path().join("workflows/wf1");
    fs::create_dir_all(&wf).unwrap();
    let wf_json = json!({
        "schema_version": 1,
        "blocks": [
            {"id": "src", "kind": "manual_input", "outputs": [{"name": "text", "type": "json"}]},
            {"id": "b1", "kind": "k_old", "inputs": [{"name": "in", "type": "json"}], "outputs": []},
            {"id": "b2", "kind": "k_keep"}
        ],
        "wires": [{"from": "src.text", "to": "b1.in"}]
    })
    .to_string();
    fs::write(wf.join("workflow.json"), &wf_json).unwrap();

    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &block("k_keep")),
    );
    let prev = m.preview_replace_dir(&v2).unwrap();
    assert_eq!(prev.removed_blocks, ["k_old"]);
    assert_eq!(prev.removed_usage.blocks, 1);
    assert_eq!(prev.removed_usage.workflows, ["wf1"]);

    let host = Host::new(&wf, ctx);
    let job = host.trigger("src", Some("giữ"), &[]).unwrap().remove(0);

    let rep = m.replace_dir(&v2, &trash, &keys).unwrap();
    assert_eq!(rep.removed_usage.blocks, 1);
    assert_eq!(
        fs::read_to_string(wf.join("workflow.json")).unwrap(),
        wf_json
    );

    host.start().unwrap();
    rig::wait_until("b1 pauses on missing block type", || {
        ahw_core::snapshot::block(&wf, "b1").unwrap().state != BlockState::Running
    });
    host.stop().unwrap();
    assert!(matches!(
        ahw_core::snapshot::block(&wf, "b1").unwrap().state,
        BlockState::PausedError { .. }
    ));
    assert!(wf.join("runs").join(&job).is_dir());
}

#[test]
fn pl28_14_open_host_runs_new_command_immediately_without_reopening() {
    let (data, src, ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());
    let b1 = format!(
        "[[block]]\nkind = \"k_cmd\"\ncommand = [\"{}\", \"echo\"]\ninputs = [{{ name = \"in\", type = \"json\" }}]\noutputs = [{{ name = \"in\", type = \"json\" }}]\nconfig = {{ tag = \"v1\" }}\n",
        TEST_PLUGIN.replace('\\', "/")
    );
    m.install_dir(&make(src.path(), "p", &manifest("P", "1.0.0", &b1)))
        .unwrap();

    let wf = data.path().join("workflows/wf");
    fs::create_dir_all(&wf).unwrap();
    fs::write(
        wf.join("workflow.json"),
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "src", "kind": "manual_input", "outputs": [{"name": "text", "type": "json"}]},
                {"id": "b", "kind": "k_cmd", "config": {"tag": "kept"}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "request", "type": "json"}]}
            ],
            "wires": [{"from": "src.text", "to": "b.in"}]
        })
        .to_string(),
    )
    .unwrap();
    let host = Host::new(&wf, ctx);

    // Replace with a version that changes `outputs` port or behavior (`request` returns `config`).
    let b2 = format!(
        "[[block]]\nkind = \"k_cmd\"\ncommand = [\"{}\", \"request\"]\ninputs = [{{ name = \"in\", type = \"json\" }}]\noutputs = [{{ name = \"request\", type = \"json\" }}]\nconfig = {{ tag = \"v1\" }}\n",
        TEST_PLUGIN.replace('\\', "/")
    );
    let v2 = make(&src.path().join("v2"), "p", &manifest("P", "2.0.0", &b2));
    m.replace_dir(&v2, &trash, &keys).unwrap();

    let job = host.trigger("src", Some("x"), &[]).unwrap().remove(0);
    host.start().unwrap();
    rig::wait_until("b finishes with v2", || {
        wf.join(format!("workspaces/b/{job}/done.json")).exists()
    });
    host.stop().unwrap();
    let out: Value = serde_json::from_slice(
        &fs::read(wf.join(format!("workspaces/b/{job}/out/request/value.json"))).unwrap(),
    )
    .unwrap();
    assert_eq!(out["config"]["tag"], json!("kept"));
}

#[test]
fn pl28_15_running_workflow_or_live_listener_refuses_replace() {
    let (data, src, ctx, _regs, m) = setup();
    let _limits = plugin_limits::provide(&ctx);
    let (trash, keys) = (Trash::default(), MemKeys::default());
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &block("k_p")),
    ))
    .unwrap();
    let wf = data.path().join("workflows/wf_run");
    fs::create_dir_all(&wf).unwrap();
    fs::write(
        wf.join("workflow.json"),
        json!({ "schema_version": 1, "blocks": [{"id": "b", "kind": "k_p"}], "wires": [] })
            .to_string(),
    )
    .unwrap();
    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &block("k_p")),
    );

    // (a) Running Host holds EngineLock.
    let host = Host::new(&wf, ctx.clone());
    host.start().unwrap();
    let e = m.preview_replace_dir(&v2).unwrap_err();
    assert!(matches!(e, InstallError::Busy { .. }), "{e}");
    assert!(e.to_string().contains("wf_run"), "{e}");
    assert!(matches!(
        m.replace_dir(&v2, &trash, &keys),
        Err(InstallError::Busy { .. })
    ));
    host.stop().unwrap();

    // (b) Live listener recorded in PluginLimits.
    let limits = ctx.service::<PluginLimits>("plugin.limits").unwrap();
    limits.set_listening(&data.path().join("workflows/wf_listen"), "p", true);
    let e = m.preview_replace_dir(&v2).unwrap_err();
    assert!(e.to_string().contains("wf_listen"), "{e}");
    limits.set_listening(&data.path().join("workflows/wf_listen"), "p", false);

    assert!(m.replace_dir(&v2, &trash, &keys).is_ok());
}

#[test]
fn pl28_16_parked_job_survives_replace_and_resumes_on_new_version() {
    let (data, src, ctx, _regs, m) = setup();
    let _approval = registry::register_approval(&ctx).unwrap();
    let (trash, keys) = (Trash::default(), MemKeys::default());
    let b1 = format!(
        "[[block]]\nkind = \"k_after\"\ncommand = [\"{}\", \"echo\"]\ninputs = [{{ name = \"in\", type = \"json\" }}]\noutputs = [{{ name = \"in\", type = \"json\" }}]\n",
        TEST_PLUGIN.replace('\\', "/")
    );
    m.install_dir(&make(src.path(), "p", &manifest("P", "1.0.0", &b1)))
        .unwrap();

    let wf = data.path().join("workflows/wf");
    fs::create_dir_all(&wf).unwrap();
    fs::write(
        wf.join("workflow.json"),
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "src", "kind": "manual_input", "outputs": [{"name": "text", "type": "json"}]},
                {"id": "ap", "kind": "approval", "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "approved", "type": "json"}, {"name": "rejected", "type": "json"}]},
                {"id": "after", "kind": "k_after", "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "request", "type": "json"}]}
            ],
            "wires": [
                {"from": "src.text", "to": "ap.in"},
                {"from": "ap.approved", "to": "after.in"}
            ]
        })
        .to_string(),
    )
    .unwrap();

    let host = Host::new(&wf, ctx.clone());
    let job = host.trigger("src", Some("don-1"), &[]).unwrap().remove(0);
    host.start().unwrap();
    rig::wait_until("job waits at approval", || {
        !host.pending().unwrap().is_empty()
    });
    host.stop().unwrap();

    let b2 = format!(
        "[[block]]\nkind = \"k_after\"\ncommand = [\"{}\", \"request\"]\ninputs = [{{ name = \"in\", type = \"json\" }}]\noutputs = [{{ name = \"request\", type = \"json\" }}]\n",
        TEST_PLUGIN.replace('\\', "/")
    );
    let v2 = make(&src.path().join("v2"), "p", &manifest("P", "2.0.0", &b2));
    m.replace_dir(&v2, &trash, &keys).unwrap();

    host.start().unwrap();
    host.approve("ap", &job).unwrap();
    rig::wait_until("parked job finishes through v2", || {
        wf.join(format!("workspaces/after/{job}/done.json"))
            .exists()
    });
    host.stop().unwrap();
    assert!(
        wf.join(format!("workspaces/after/{job}/out/request/value.json"))
            .is_file()
    );
}

#[test]
fn pl28_17_replace_plugin_as_logs_success_and_failure_without_values() {
    let (data, src, ctx, _regs, m) = setup();
    let _log = actions::provide(&ctx, ActionLog::open(data.path()));
    let (trash, keys) = (Trash::default(), MemKeys::default());
    let decls = "[[setting]]\nkey = \"ten\"\nlabel = \"Tên\"\nkind = \"text\"\n\n[[setting]]\nkey = \"sec\"\nlabel = \"Sec\"\nkind = \"secret\"\n";
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &format!("{}\n{decls}", block("k_p"))),
    ))
    .unwrap();
    save_value(
        &m.plugin_dir("p"),
        &m.info("p").unwrap().settings,
        "ten",
        &json!("PRIVATE-SETTING-VAL"),
        None,
    )
    .unwrap();
    keys.insert(&secret_name("p", "sec"), "PRIVATE-SECRET-VAL");

    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &block("k_p")),
    );
    replace_plugin_as(&ctx, Actor::User, &m, &trash, &keys, &v2).unwrap();
    let bad = make(&src.path().join("bad"), "p", "[[block]]\nkind =\n");
    assert!(replace_plugin_as(&ctx, Actor::User, &m, &trash, &keys, &bad).is_err());

    let lines: Vec<Value> = fs::read_to_string(data.path().join("actions.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0]["command"], "replace_plugin");
    assert_eq!(lines[0]["ok"], true);
    assert_eq!(lines[0]["target"], "plugin/p");
    assert_eq!(lines[1]["command"], "replace_plugin");
    assert_eq!(lines[1]["ok"], false);
    assert_eq!(lines[1]["target"], "plugin/p");
    let log_text = fs::read_to_string(data.path().join("actions.jsonl")).unwrap();
    assert!(!log_text.contains("PRIVATE-SETTING-VAL"));
    assert!(!log_text.contains("PRIVATE-SECRET-VAL"));
}

#[test]
fn pl28_18_other_plugins_are_unaffected_by_replace() {
    let (_data, src, ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());
    let decl = "[[setting]]\nkey = \"v\"\nlabel = \"V\"\nkind = \"text\"\n";
    m.install_dir(&make(
        src.path(),
        "alpha",
        &manifest("Alpha", "1.0", &format!("{}\n{decl}", block("k_a"))),
    ))
    .unwrap();
    m.install_dir(&make(
        src.path(),
        "beta",
        &manifest("Beta", "1.0", &format!("{}\n{decl}", block("k_b"))),
    ))
    .unwrap();
    save_value(
        &m.plugin_dir("beta"),
        &m.info("beta").unwrap().settings,
        "v",
        &json!("beta-kept"),
        None,
    )
    .unwrap();
    keys.insert(&secret_name("beta", "sec"), "BETA-SEC");

    let a2 = make(
        &src.path().join("v2"),
        "alpha",
        &manifest("Alpha", "2.0", &block("k_a2")),
    );
    m.replace_dir(&a2, &trash, &keys).unwrap();

    assert_eq!(m.info("beta").unwrap().version, "1.0");
    assert!(registry::kinds(&ctx).contains(&"k_b".to_owned()));
    assert_eq!(
        load_values(&m.plugin_dir("beta"), &m.info("beta").unwrap().settings).get("v"),
        Some(&json!("beta-kept"))
    );
    assert_eq!(
        keys.get(&secret_name("beta", "sec")).as_deref(),
        Some("BETA-SEC")
    );
}

#[test]
fn pl28_19_preview_replace_is_read_only() {
    let (_data, src, _ctx, _regs, m) = setup();
    let s1 = "[[setting]]\nkey = \"n\"\nlabel = \"N\"\nkind = \"number\"\nmin = 1\nmax = 100\n\n[[setting]]\nkey = \"sec\"\nlabel = \"Sec\"\nkind = \"secret\"\n";
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest("P", "1.0", &format!("{}\n{s1}", block("k1"))),
    ))
    .unwrap();
    let pdir = m.plugin_dir("p");
    save_value(&pdir, &m.info("p").unwrap().settings, "n", &json!(99), None).unwrap();
    let keys = MemKeys::default();
    keys.insert(&secret_name("p", "sec"), "KEEP-ME");
    let before = fs::read_to_string(pdir.join("settings.json")).unwrap();

    let s2 = "[[setting]]\nkey = \"n\"\nlabel = \"N\"\nkind = \"number\"\nmin = 1\nmax = 10\ndefault = 5\n";
    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0", &format!("{}\n{s2}", block("k2"))),
    );
    for _ in 0..2 {
        let p = m.preview_replace_dir(&v2).unwrap();
        assert_eq!(p.settings.reset_settings, ["n"]);
        assert_eq!(p.settings.removed_secrets, ["sec"]);
    }
    assert_eq!(
        fs::read_to_string(pdir.join("settings.json")).unwrap(),
        before
    );
    assert_eq!(
        keys.get(&secret_name("p", "sec")).as_deref(),
        Some("KEEP-ME")
    );
}

#[test]
fn pl28_20_process_env_after_replace_reflects_new_declarations() {
    let (_data, src, ctx, _regs, m) = setup();
    let store = Arc::new(MemStore::default());
    let _secrets = secrets::provide(&ctx, store.clone());
    let keys = StoreKeys(Some(store.clone()));
    let trash = Trash::default();

    let s1 = "[[setting]]\nkey = \"drop\"\nlabel = \"D\"\nkind = \"text\"\n\n[[setting]]\nkey = \"n\"\nlabel = \"N\"\nkind = \"number\"\n\n[[setting]]\nkey = \"sec\"\nlabel = \"S\"\nkind = \"secret\"\n";
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest("P", "1.0", &format!("{}\n{s1}", block("k1"))),
    ))
    .unwrap();
    let pdir = m.plugin_dir("p");
    let d1 = m.info("p").unwrap().settings;
    save_value(&pdir, &d1, "drop", &json!("old"), None).unwrap();
    save_value(&pdir, &d1, "n", &json!(500), None).unwrap();
    store.set(&secret_name("p", "sec"), "MY-SEC").unwrap();

    let s2 = "[[setting]]\nkey = \"n\"\nlabel = \"N\"\nkind = \"number\"\nmin = 1\nmax = 10\ndefault = 3\n";
    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0", &format!("{}\n{s2}", block("k1"))),
    );
    m.replace_dir(&v2, &trash, &keys).unwrap();

    let env = m.process_env("p").unwrap();
    assert!(!env.vars.iter().any(|(k, _)| k == "AHW_SETTING_DROP"));
    assert!(!env.vars.iter().any(|(k, _)| k == "AHW_SETTING_SEC"));
    assert!(env.secrets.is_empty());
    assert!(
        env.vars
            .contains(&("AHW_SETTING_N".to_owned(), "3".to_owned()))
    );
}

#[test]
fn a1_reconcile_key_delete_error_keeps_plugin_and_retries_next_time() {
    use std::sync::atomic::{AtomicBool, Ordering};
    struct ToggleFailKeys {
        values: Mutex<HashMap<String, String>>,
        fail_delete: AtomicBool,
    }
    impl Keys for ToggleFailKeys {
        fn delete(&self, name: &str) -> io::Result<()> {
            if self.fail_delete.load(Ordering::SeqCst) && name.ends_with(":s_old") {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "keyring locked",
                ));
            }
            self.values.lock().unwrap().remove(name);
            Ok(())
        }
    }

    let (_data, src, ctx, _regs, m) = setup();
    let trash = Trash::default();
    let keys = ToggleFailKeys {
        values: Mutex::new(HashMap::from([
            (secret_name("p", "s_old"), "OLD-SECRET-VAL".to_owned()),
            (secret_name("p", "s_keep"), "KEEP-SECRET-VAL".to_owned()),
        ])),
        fail_delete: AtomicBool::new(true),
    };
    let s1 = "[[setting]]\nkey = \"s_old\"\nlabel = \"Old\"\nkind = \"secret\"\n\n[[setting]]\nkey = \"s_keep\"\nlabel = \"Keep\"\nkind = \"secret\"\n";
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &format!("{}\n{s1}", block("k_p"))),
    ))
    .unwrap();

    let s2 = "[[setting]]\nkey = \"s_keep\"\nlabel = \"Keep\"\nkind = \"secret\"\n";
    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &format!("{}\n{s2}", block("k_p_v2"))),
    );
    let rep = m.replace_dir(&v2, &trash, &keys).unwrap();
    // Plugin remains registered and listed on v2 despite delete failure.
    assert_eq!(m.info("p").unwrap().version, "2.0.0");
    let rows = m.list();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].status, Status::Enabled);
    assert_eq!(rows[0].version, "2.0.0");
    assert!(registry::kinds(&ctx).contains(&"k_p_v2".to_owned()));
    assert!(
        rep.warnings.iter().any(|w| w.contains("s_old")),
        "{:?}",
        rep.warnings
    );
    assert!(
        !rep.warnings.iter().any(|w| w.contains("OLD-SECRET-VAL")),
        "{:?}",
        rep.warnings
    );

    // Next replace with working key store finishes deleting the orphaned `s_old` key.
    keys.fail_delete.store(false, Ordering::SeqCst);
    let v3 = make(
        &src.path().join("v3"),
        "p",
        &manifest("P", "2.0.1", &format!("{}\n{s2}", block("k_p_v2"))),
    );
    let rep2 = m.replace_dir(&v3, &trash, &keys).unwrap();
    assert!(rep2.warnings.is_empty(), "{:?}", rep2.warnings);
    assert!(
        !keys
            .values
            .lock()
            .unwrap()
            .contains_key(&secret_name("p", "s_old"))
    );
    assert_eq!(
        keys.values
            .lock()
            .unwrap()
            .get(&secret_name("p", "s_keep"))
            .map(String::as_str),
        Some("KEEP-SECRET-VAL")
    );
}

#[cfg(windows)]
#[test]
fn a2_failed_restore_preserves_backup_and_names_path_in_error() {
    use std::process::{Child, Command, Stdio};

    struct LockingFailRemover {
        child: Mutex<Option<Child>>,
        seen_backup: Mutex<Option<PathBuf>>,
    }
    impl Remover for LockingFailRemover {
        fn remove(&self, path: &Path) -> io::Result<()> {
            *self.seen_backup.lock().unwrap() = Some(path.to_owned());
            let mut child = Command::new(TEST_PLUGIN)
                .arg("idle")
                .current_dir(path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?;
            std::thread::sleep(std::time::Duration::from_millis(50));
            assert!(child.try_wait()?.is_none(), "idle helper exited early");
            *self.child.lock().unwrap() = Some(child);
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "trash failed",
            ))
        }
    }

    let (_data, src, _ctx, _regs, m) = setup();
    let keys = MemKeys::default();
    let decls = "[[setting]]\nkey = \"ten\"\nlabel = \"Ten\"\nkind = \"text\"\n";
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &format!("{}\n{decls}", block("k_v1"))),
    ))
    .unwrap();
    save_value(
        &m.plugin_dir("p"),
        &m.info("p").unwrap().settings,
        "ten",
        &json!("cu"),
        None,
    )
    .unwrap();

    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &block("k_v2")),
    );
    let remover = LockingFailRemover {
        child: Mutex::new(None),
        seen_backup: Mutex::new(None),
    };
    let err = m.replace_dir(&v2, &remover, &keys).unwrap_err();
    let backup = remover.seen_backup.lock().unwrap().clone().unwrap();

    let msg = err.to_string();
    assert!(
        msg.contains(&backup.to_string_lossy().into_owned()),
        "error must name preserved backup path `{}`: {msg}",
        backup.display()
    );
    assert!(
        backup.join("plugin.toml").is_file()
            && fs::read_to_string(backup.join("plugin.toml"))
                .unwrap()
                .contains("1.0.0"),
        "old backup must not be deleted: {}",
        backup.display()
    );
    assert!(
        fs::read_to_string(backup.join("settings.json"))
            .unwrap()
            .contains("cu")
    );

    if let Some(mut c) = remover.child.lock().unwrap().take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

#[test]
fn b1_reload_recovers_backup_left_between_renames_and_other_replace_does_not_delete_it() {
    let (data, src, ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &block("k_p")),
    ))
    .unwrap();
    fs::write(
        data.path().join("plugins/p/settings.json"),
        r#"{"ten":"cu"}"#,
    )
    .unwrap();
    m.install_dir(&make(
        src.path(),
        "other",
        &manifest("Other", "1.0.0", &block("k_o")),
    ))
    .unwrap();

    // Simulate crash after moving `plugins/p` to backup before `tmp -> plugins/p`.
    let orphan_backup = data.path().join("plugins.tmp/p.backup/p");
    fs::create_dir_all(orphan_backup.parent().unwrap()).unwrap();
    fs::rename(data.path().join("plugins/p"), &orphan_backup).unwrap();

    // Replacing an unrelated plugin must NOT delete `p`'s backup.
    let other_v2 = make(
        &src.path().join("v2"),
        "other",
        &manifest("Other", "2.0.0", &block("k_o")),
    );
    m.replace_dir(&other_v2, &trash, &keys).unwrap();
    assert!(orphan_backup.join("plugin.toml").is_file());

    // Starting/reloading PluginManager recovers `p` before listing plugins.
    let ctx2 = Context::new();
    let _b2 = registry::register_builtins(&ctx2).unwrap();
    let m2 = PluginManager::new(ctx2, data.path());
    assert_eq!(m2.info("p").unwrap().version, "1.0.0");
    assert_eq!(
        fs::read_to_string(data.path().join("plugins/p/settings.json")).unwrap(),
        r#"{"ten":"cu"}"#
    );
    assert!(data.path().join("plugins.tmp").read_dir().ok().is_none());
    let _ = ctx;
}

#[test]
fn b2_concurrent_replace_of_another_plugin_does_not_wipe_active_backup() {
    struct ReplaceBetaThenFail {
        data_dir: PathBuf,
        src_beta: PathBuf,
        keys: MemKeys,
    }
    impl Remover for ReplaceBetaThenFail {
        fn remove(&self, _path: &Path) -> io::Result<()> {
            let ctx2 = Context::new();
            let _b = registry::register_builtins(&ctx2).unwrap();
            let m2 = PluginManager::new(ctx2, &self.data_dir);
            let trash2 = Trash::default();
            m2.replace_dir(&self.src_beta, &trash2, &self.keys)
                .map_err(io::Error::other)?;
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "alpha trash failed",
            ))
        }
    }

    let (data, src, _ctx, _regs, m) = setup();
    let keys = MemKeys::default();
    m.install_dir(&make(
        src.path(),
        "alpha",
        &manifest("Alpha", "1.0.0", &block("k_alpha")),
    ))
    .unwrap();
    m.install_dir(&make(
        src.path(),
        "beta",
        &manifest("Beta", "1.0.0", &block("k_beta")),
    ))
    .unwrap();

    let alpha_v2 = make(
        &src.path().join("v2"),
        "alpha",
        &manifest("Alpha", "2.0.0", &block("k_alpha")),
    );
    let beta_v2 = make(
        &src.path().join("v2b"),
        "beta",
        &manifest("Beta", "2.0.0", &block("k_beta")),
    );
    let remover = ReplaceBetaThenFail {
        data_dir: data.path().to_path_buf(),
        src_beta: beta_v2,
        keys: MemKeys::default(),
    };
    assert!(m.replace_dir(&alpha_v2, &remover, &keys).is_err());
    assert_eq!(m.info("alpha").unwrap().version, "1.0.0");
    assert!(
        fs::read_to_string(data.path().join("plugins/alpha/plugin.toml"))
            .unwrap()
            .contains("1.0.0")
    );
    assert!(
        fs::read_to_string(data.path().join("plugins/beta/plugin.toml"))
            .unwrap()
            .contains("2.0.0")
    );
}

#[test]
fn n1_remove_keeps_failed_secret_deletes_and_attempts_all_keys() {
    #[derive(Default)]
    struct FailOneKey {
        values: Mutex<HashMap<String, String>>,
        fail_key: Mutex<Option<String>>,
    }
    impl Keys for FailOneKey {
        fn delete(&self, name: &str) -> io::Result<()> {
            if self.fail_key.lock().unwrap().as_deref() == Some(name) {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "keyring locked",
                ));
            }
            self.values.lock().unwrap().remove(name);
            Ok(())
        }
    }

    let (data, src, _ctx, _regs, m) = setup();
    let trash = Trash::default();
    let keys = FailOneKey::default();
    keys.values
        .lock()
        .unwrap()
        .insert(secret_name("p", "k1"), "V1".into());
    keys.values
        .lock()
        .unwrap()
        .insert(secret_name("p", "k2"), "V2".into());
    *keys.fail_key.lock().unwrap() = Some(secret_name("p", "k1"));

    let s = "[[setting]]\nkey = \"k1\"\nlabel = \"K1\"\nkind = \"secret\"\n[[setting]]\nkey = \"k2\"\nlabel = \"K2\"\nkind = \"secret\"\n";
    let dir_v1 = make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &format!("{}\n{s}", block("k_p"))),
    );
    m.install_dir(&dir_v1).unwrap();

    // First remove fails on `k1`, yet still deletes `k2`, warns about `k1`, and keeps `k1` in `pending_secret_deletes`.
    let err = m.remove("p", &trash, &keys).unwrap_err();
    let err_msg = err.to_string();
    assert!(
        err_msg.contains("k1"),
        "expected warning naming k1: {err_msg}"
    );
    assert!(
        !err_msg.contains("V1"),
        "must never expose secret value: {err_msg}"
    );
    assert!(
        !keys
            .values
            .lock()
            .unwrap()
            .contains_key(&secret_name("p", "k2")),
        "k2 should still have been deleted despite k1 failure"
    );
    assert!(
        keys.values
            .lock()
            .unwrap()
            .contains_key(&secret_name("p", "k1"))
    );
    let state_text = fs::read_to_string(data.path().join("plugins.json")).unwrap();
    assert!(
        state_text.contains("k1") && !state_text.contains("k2"),
        "pending_secret_deletes must retain only k1: {state_text}"
    );

    // Next replace when keystore recovers deletes the pending `k1` and clears plugins.json.
    *keys.fail_key.lock().unwrap() = None;
    let dir_v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &block("k_p")),
    );
    let rep = m.replace_dir(&dir_v2, &trash, &keys).unwrap();
    assert!(rep.warnings.is_empty(), "{:?}", rep.warnings);
    assert!(
        !keys
            .values
            .lock()
            .unwrap()
            .contains_key(&secret_name("p", "k1")),
        "pending k1 must be deleted when keystore recovers"
    );
    let state_after = fs::read_to_string(data.path().join("plugins.json")).unwrap();
    assert!(
        !state_after.contains("k1"),
        "pending_secret_deletes must clear k1: {state_after}"
    );
}

#[cfg(windows)]
#[test]
fn n2_replace_refuses_fresh_install_when_backup_could_not_be_recovered() {
    use std::process::{Command, Stdio};

    let (data, src, _ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &block("k_p")),
    ))
    .unwrap();
    fs::write(
        data.path().join("plugins/p/settings.json"),
        r#"{"ten":"cu"}"#,
    )
    .unwrap();

    let backup = data.path().join("plugins.tmp/p.backup/p");
    fs::create_dir_all(backup.parent().unwrap()).unwrap();
    fs::rename(data.path().join("plugins/p"), &backup).unwrap();

    let mut locker = Command::new(TEST_PLUGIN)
        .arg("idle")
        .current_dir(&backup)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));

    let ctx2 = Context::new();
    let _b2 = registry::register_builtins(&ctx2).unwrap();
    let m2 = PluginManager::new(ctx2, data.path());
    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &block("k_p")),
    );
    let err = m2.replace_dir(&v2, &trash, &keys).unwrap_err();
    let _ = locker.kill();
    let _ = locker.wait();

    let msg = err.to_string();
    assert!(
        msg.contains("p.backup"),
        "expected unrecovered backup path in error: {msg}"
    );
    assert!(
        !data.path().join("plugins/p").exists(),
        "must not freshly install over unrecovered backup"
    );
}

#[cfg(windows)]
#[test]
fn n2_plain_install_refuses_when_backup_could_not_be_recovered() {
    use std::process::{Command, Stdio};

    let (data, src, _ctx, _regs, m) = setup();
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &block("k_p")),
    ))
    .unwrap();
    let backup = data.path().join("plugins.tmp/p.backup/p");
    fs::create_dir_all(backup.parent().unwrap()).unwrap();
    fs::rename(data.path().join("plugins/p"), &backup).unwrap();

    let mut locker = Command::new(TEST_PLUGIN)
        .arg("idle")
        .current_dir(&backup)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));

    let ctx2 = Context::new();
    let _b2 = registry::register_builtins(&ctx2).unwrap();
    let m2 = PluginManager::new(ctx2, data.path());
    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &block("k_p")),
    );
    let err = m2.install_dir(&v2).unwrap_err();
    let _ = locker.kill();
    let _ = locker.wait();

    let msg = err.to_string();
    assert!(msg.contains("p.backup"), "expected backup path: {msg}");
    assert!(
        !data.path().join("plugins/p").exists(),
        "plain install must not install as new over an unrecovered backup"
    );
}

#[test]
fn n2_plain_install_restores_leftover_backup_instead_of_installing_new() {
    let (data, src, _ctx, _regs, m) = setup();
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &block("k_p")),
    ))
    .unwrap();
    fs::write(
        data.path().join("plugins/p/settings.json"),
        r#"{"ten":"cu"}"#,
    )
    .unwrap();
    let backup = data.path().join("plugins.tmp/p.backup/p");
    fs::create_dir_all(backup.parent().unwrap()).unwrap();
    fs::rename(data.path().join("plugins/p"), &backup).unwrap();

    // `m` was loaded before the rename, so only install itself can recover.
    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &block("k_p")),
    );
    assert!(matches!(
        m.install_dir(&v2),
        Err(ahw_core::plugins::InstallError::Exists(_))
    ));
    assert_eq!(
        fs::read_to_string(data.path().join("plugins/p/settings.json")).unwrap(),
        r#"{"ten":"cu"}"#
    );
}

#[test]
fn b1_reload_recovers_legacy_old_and_picks_newest_backup_slot_numerically() {
    let (data, src, ctx, _regs, _m) = setup();
    let legacy = data.path().join("plugins.tmp/old/p");
    let v_old = make(
        &src.path().join("legacy"),
        "p",
        &manifest("P", "1.0.0", &block("k_legacy")),
    );
    fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    fs::rename(&v_old, &legacy).unwrap();

    let m_legacy = PluginManager::new(ctx, data.path());
    assert_eq!(m_legacy.info("p").unwrap().version, "1.0.0");

    // Slots are allocated `.backup`, `.backup.1`, ..., `.backup.2`, ..., `.backup.10`.
    // Recovery must pick the newest slot numerically (`.backup.10`), not `.backup` or `.backup.2`.
    let (data2, src2, ctx2, _regs2, _m2) = setup();
    for (slot_dir, ver, kind) in [
        ("q.backup", "1.0.0", "k_q0"),
        ("q.backup.2", "1.0.2", "k_q2"),
        ("q.backup.10", "1.0.10", "k_q10"),
    ] {
        let target = data2.path().join("plugins.tmp").join(slot_dir).join("q");
        let built = make(
            &src2.path().join(slot_dir),
            "q",
            &manifest("Q", ver, &block(kind)),
        );
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::rename(&built, &target).unwrap();
    }

    let m_slots = PluginManager::new(ctx2, data2.path());
    assert_eq!(m_slots.info("q").unwrap().version, "1.0.10");
}

#[test]
fn b1_replace_lock_lives_outside_plugins_tmp_and_is_not_unlinked_on_drop() {
    let (data, src, _ctx, _regs, m) = setup();
    let (trash, keys) = (Trash::default(), MemKeys::default());
    m.install_dir(&make(
        src.path(),
        "p",
        &manifest("P", "1.0.0", &block("k_p")),
    ))
    .unwrap();
    let v2 = make(
        &src.path().join("v2"),
        "p",
        &manifest("P", "2.0.0", &block("k_p")),
    );
    m.replace_dir(&v2, &trash, &keys).unwrap();

    assert!(
        !data.path().join("plugins.tmp").exists(),
        "plugins.tmp must be cleaned up"
    );
    assert!(
        data.path().join("plugin-replace-p.lock").is_file(),
        "replace lock file must stay in data_dir rather than being unlinked on drop"
    );
}
