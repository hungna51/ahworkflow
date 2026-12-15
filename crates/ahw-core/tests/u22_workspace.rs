//! G6 U-22: one version number, written once, in `[workspace.package]`.

use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn read_toml(p: PathBuf) -> toml::Table {
    fs::read_to_string(&p)
        .unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        .parse()
        .unwrap()
}

#[test]
fn u22_workspace_version_is_semver() {
    let t = read_toml(root().join("Cargo.toml"));
    let v = t["workspace"]["package"]["version"].as_str().unwrap();
    semver::Version::parse(v).unwrap_or_else(|e| panic!("{v:?}: {e}"));
}

#[test]
fn u22_both_crates_share_it_and_none_hard_codes_a_number() {
    for krate in ["ahw-core", "ahw-app"] {
        let t = read_toml(root().join("crates").join(krate).join("Cargo.toml"));
        let version = &t["package"]["version"];
        assert_eq!(
            version.get("workspace").and_then(|w| w.as_bool()),
            Some(true),
            "{krate} must use version.workspace = true, found {version}"
        );
    }
}
