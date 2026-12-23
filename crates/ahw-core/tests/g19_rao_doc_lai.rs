//! Words another program reads again, and a wildcard that climbs (G19-187, G19-188).

use std::fs;
use std::path::PathBuf;

use ahw_core::claude::guard::{Folder, Guard, check_order_with};
use serde_json::json;

#[test]
fn g19_187_a_quoted_word_read_again_is_not_judged_as_one_path() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let root = PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\")).join("My Work");
    let data = root.join("data");
    let work = data.join("don/teams/x/7");
    for p in [&work, &root.join("tool"), &root.join("my skills")] {
        fs::create_dir_all(p).unwrap();
    }
    fs::write(root.join("my skills/check.py"), "").unwrap();
    let list = [("tool", true), ("my skills", false)].map(|(name, write)| Folder {
        path: root.join(name),
        write,
    });
    let root = root.to_string_lossy().replace('\\', "/");
    let dirs = [work.clone()];
    for text in [
        "trap \"@/tool/a b\" EXIT",
        "watch \"@/tool/a b\"",
        "cp x \"@/tool/a ../../b\"",
        "cp x \"@/tool/a ~/b\"",
        "python -I \"@/my skills/check.py\" .*",
    ] {
        let text = text.replace("@/", &format!("{root}/"));
        let input = json!({ "command": text });
        let got = check_order_with("Bash", &input, &work, &dirs, &data, &list);
        assert!(matches!(got, Guard::Ask(_)), "{text}: {got:?}");
    }
}
