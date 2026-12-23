//! Ways around the two new allowances found by review (G19-189, G19-190).

use std::fs;
use std::path::PathBuf;

use ahw_core::claude::guard::{Folder, Guard, check_order_with};
use serde_json::json;

fn asks(commands: &[&str]) {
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
    let wrong: Vec<String> = (commands.iter())
        .filter_map(|c| {
            let text = c.replace("@/", &format!("{root}/"));
            let input = json!({ "command": text });
            let got = check_order_with("Bash", &input, &work, &dirs, &data, &list);
            (!matches!(got, Guard::Ask(_))).then(|| format!("{c}: {got:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A `=` inside the path leaves only its end for the word by word rules.
#[test]
fn g19_189_a_path_holding_an_equals_sign_is_judged_whole() {
    asks(&[
        "python -I \"@/my skills/check.py\" --out=/outside/a=b",
        "python -I \"@/my skills/check.py\" /outside/a=b",
        "py -I \"@/my skills/check.py\" --out=../../../../../other/x=1",
        "py -I \"@/my skills/check.py\" name=/outside/a",
    ]);
}

#[test]
fn g19_190_a_shell_behind_another_word_still_reads_its_words_again() {
    asks(&[
        "X=1 bash -c \"touch a/b c/../../x\"",
        "! sh -c \"touch a/b c/../../x\"",
        "winpty bash -c \"touch a/b c/../../x\"",
        "MSYS_NO_PATHCONV=1 cmd //c \"copy y a/b c/../../x\"",
    ]);
}
