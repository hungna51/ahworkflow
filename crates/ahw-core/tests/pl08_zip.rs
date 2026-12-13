//! G5b P3: install a plugin from a zip (PL-08).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use ahw_core::context::Context;
use ahw_core::plugins::{InstallError, MAX_ZIP_ENTRIES, PluginManager};
use ahw_core::registry;
use zip::write::SimpleFileOptions;

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{block, tree};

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

fn setup() -> (tempfile::TempDir, tempfile::TempDir, Context, PluginManager) {
    let data = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let ctx = Context::new();
    let m = PluginManager::new(ctx.clone(), data.path());
    (data, work, ctx, m)
}

#[test]
fn pl08_a_valid_zip_unpacks_at_the_root_or_in_one_folder_and_registers() {
    let (data, work, ctx, m) = setup();
    let toml = block("k_zip");
    let z = zip_of(
        work.path(),
        "Zip Mot.zip",
        &[("plugin.toml", toml.as_bytes()), ("sub/run.py", b"x")],
    );
    assert_eq!(m.install_zip(&z).unwrap(), "zip-mot");
    assert!(data.path().join("plugins/zip-mot/sub/run.py").is_file());
    assert!(registry::kinds(&ctx).contains(&"k_zip".to_owned()));

    let toml2 = block("k_zip2");
    let z = zip_of(
        work.path(),
        "hai.zip",
        &[("hai/plugin.toml", toml2.as_bytes()), ("hai/run.py", b"x")],
    );
    assert_eq!(m.install_zip(&z).unwrap(), "hai");
    assert!(data.path().join("plugins/hai/plugin.toml").is_file());
    assert!(registry::kinds(&ctx).contains(&"k_zip2".to_owned()));
    assert!(tree(&data.path().join("plugins.tmp")).is_empty());
}

#[test]
fn pl08_a_path_out_of_the_folder_is_refused_and_nothing_is_written() {
    let (data, work, _ctx, m) = setup();
    let toml = block("k_evil");
    for evil in ["../x.txt", "a/../../x.txt", "/abs.txt"] {
        let z = zip_of(
            work.path(),
            "evil.zip",
            &[("plugin.toml", toml.as_bytes()), (evil, b"boom")],
        );
        let e = m.install_zip(&z).unwrap_err();
        assert!(matches!(e, InstallError::Zip(_)), "{evil}: {e}");
        assert!(!data.path().join("x.txt").exists() && !work.path().join("x.txt").exists());
        assert!(!Path::new("/abs.txt").exists());
    }
    assert!(tree(&data.path().join("plugins")).is_empty());
    assert!(tree(&data.path().join("plugins.tmp")).is_empty());
}

#[test]
fn pl08_too_many_entries_or_too_many_bytes_are_refused() {
    let (data, work, _ctx, m) = setup();
    let toml = block("k_big");
    let mut files: Vec<(String, Vec<u8>)> = (0..=MAX_ZIP_ENTRIES)
        .map(|i| (format!("f{i}.txt"), vec![]))
        .collect();
    files.push(("plugin.toml".into(), toml.clone().into_bytes()));
    let refs: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    let z = zip_of(work.path(), "many.zip", &refs);
    let e = m.install_zip(&z).unwrap_err().to_string();
    assert!(e.contains("entries"), "{e}");

    // 51 MB of zeros packs to a few kilobytes but unpacks past the limit.
    let zeros = vec![0u8; 51 << 20];
    let z = zip_of(
        work.path(),
        "huge.zip",
        &[("plugin.toml", toml.as_bytes()), ("data.bin", &zeros)],
    );
    assert!(fs::metadata(&z).unwrap().len() < 1 << 20);
    let e = m.install_zip(&z).unwrap_err().to_string();
    assert!(e.contains("MB"), "{e}");
    assert!(tree(&data.path().join("plugins")).is_empty());
    assert!(tree(&data.path().join("plugins.tmp")).is_empty());
}

#[test]
fn pl08_a_zip_without_plugin_toml_says_so() {
    let (_data, work, _ctx, m) = setup();
    let z = zip_of(work.path(), "none.zip", &[("readme.txt", b"hi")]);
    assert!(matches!(
        m.install_zip(&z),
        Err(InstallError::NoManifest(_))
    ));
    let z = zip_of(work.path(), "deep.zip", &[("a/b/plugin.toml", b"x")]);
    assert!(matches!(
        m.install_zip(&z),
        Err(InstallError::NoManifest(_))
    ));
    let not_zip = work.path().join("fake.zip");
    fs::write(&not_zip, "plain text").unwrap();
    assert!(matches!(m.install_zip(&not_zip), Err(InstallError::Zip(_))));
}
