//! `sed -n '<lines>p'` only reads (G19-207, G19-208): an order session may look at a few lines
//! of a file of a read only folder without a card. Every other form of sed asks as before.

use std::fs;
use std::path::{Path, PathBuf};

use ahw_core::claude::guard::{Folder, Guard, check_order_with};
use serde_json::json;

struct Rig {
    _dir: tempfile::TempDir,
    data: PathBuf,
    work: PathBuf,
    ro: PathBuf,
    other: PathBuf,
}

impl Rig {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        // Without the `\\?\` of Windows, as a folder dialog gives it.
        let root = PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"));
        let make = |name: &str| {
            let p = root.join(name);
            fs::create_dir_all(&p).unwrap();
            p
        };
        Self {
            data: make("data"),
            work: make("data/don/teams/x/7"),
            ro: make("my skills"),
            other: make("other"),
            _dir: dir,
        }
    }

    fn guard(&self, tool: &str, command: &str) -> Guard {
        let list = [Folder {
            path: self.ro.clone(),
            write: false,
        }];
        let dirs = [self.work.clone()];
        let input = json!({ "command": command });
        check_order_with(tool, &input, &self.work, &dirs, &self.data, &list)
    }
}

/// A path as Git Bash takes it in double quotes.
fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[test]
fn g19_207_printing_lines_with_sed_reads_and_does_not_ask() {
    let r = Rig::new();
    let file = format!("\"{}/x.py\"", slashed(&r.ro));
    for command in [
        format!("sed -n '55,190p' {file}"),
        format!("sed -n 55,190p {file}"),
        format!("sed -n \"7p\" {file}"),
        format!("sed -n 7p {file} {file}"),
        format!("cat {file} | sed -n 1,5p"),
    ] {
        assert_eq!(r.guard("Bash", &command), Guard::Pass, "{command}");
    }
}

#[test]
fn g19_208_every_other_sed_asks_as_before() {
    let r = Rig::new();
    let file = format!("\"{}/x.py\"", slashed(&r.ro));
    let outside = format!("\"{}/x.py\"", slashed(&r.other));
    for command in [
        format!("sed -i 1p {file}"),
        format!("sed -n -i 1p {file}"),
        format!("sed -n 1p -i {file}"),
        format!("sed -n 1p {file} -i"),
        format!("sed -n 1p {file} --in-place"),
        format!("sed -n -e 1p {file}"),
        format!("sed -n -f script.sed {file}"),
        format!("sed -n -s 1p {file}"),
        format!("sed 1p {file}"),
        format!("sed -n 'w {file}' {file}"),
        format!("sed -n '1w out.txt' {file}"),
        format!("sed -n 1e {file}"),
        format!("sed -n 's/a/b/w out' {file}"),
        format!("sed -n 's/a/b/p' {file}"),
        format!("sed -n '$p' {file}"),
        format!("sed -n $p {file}"),
        format!("sed -n '1p;2p' {file}"),
        format!("sed -n '1,p' {file}"),
        format!("sed -n ',5p' {file}"),
        format!("sed -n '1,2,3p' {file}"),
        format!("sed -n p {file}"),
        format!("sed -n 1p {file} *"),
        format!("sed -n 1p {outside}"),
        format!("sed -n 1p {file} > \"{}/y\"", slashed(&r.ro)),
    ] {
        let got = r.guard("Bash", &command);
        assert!(!matches!(got, Guard::Pass), "{command}: {got:?}");
    }
}
