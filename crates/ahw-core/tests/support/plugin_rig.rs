//! Shared by the plugin install and removal tests.

use std::fs;
use std::path::Path;

pub fn block(kind: &str) -> String {
    format!("[[block]]\nkind = \"{kind}\"\ncommand = [\"x\"]\n")
}

pub fn tool(name: &str) -> String {
    format!("[[tool]]\nname = \"{name}\"\ndescription = \"d\"\ncommand = [\"x\"]\n")
}

/// A plugin folder `name` under `parent` holding `plugin.toml` and a script.
pub fn make(parent: &Path, name: &str, toml: &str) -> std::path::PathBuf {
    let d = parent.join(name);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("plugin.toml"), toml).unwrap();
    fs::write(d.join("run.py"), "print('{}')").unwrap();
    d
}

/// Files and folders under `dir`, sorted, as paths relative to it.
pub fn tree(dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            out.push(
                p.strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
            if p.is_dir() {
                walk(&p, base, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}
