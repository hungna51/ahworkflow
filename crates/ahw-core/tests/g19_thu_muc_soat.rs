//! Found while reviewing the folders of an order session, and the guard of `--nhan-don`
//! (G19-167 to G19-170).

use std::fs;
use std::path::{Path, PathBuf};

use ahw_core::claude::guard::{
    Folder, Guard, check, check_order, check_order_with, folder_refusal,
};
use serde_json::json;

fn plain_temp(dir: &tempfile::TempDir) -> PathBuf {
    let root = dir.path().canonicalize().unwrap();
    PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"))
}

fn s(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[test]
fn g19_167_taking_an_order_by_script_asks_and_an_order_session_is_refused() {
    let dirs = [PathBuf::from("C:/don")];
    let data = Path::new("C:/data");
    for text in [
        "python lamdon.py --nhan-don 7",
        "node nhan.js --nhan-don=7",
        "cmd /c \"python lamdon.py --nhan-don 7\"",
        "python lamdon.py --nhan-don 7 --thu && python lamdon.py --nhan-don 7",
    ] {
        for tool in ["Bash", "PowerShell"] {
            let input = json!({ "command": text });
            let got = check(tool, &input, &dirs[0], &dirs, data);
            assert!(matches!(got, Guard::Ask(_)), "{text}: {got:?}");
            let got = check_order(tool, &input, &dirs[0], &dirs, data);
            assert!(matches!(got, Guard::Deny(_)), "{text}: {got:?}");
        }
    }
    for text in [
        "python lamdon.py --nhan-don 7 --thu",
        "python lamdon.py --nhan-don 7 --dry-run",
    ] {
        let input = json!({ "command": text });
        for guard in [check, check_order] {
            assert_eq!(
                guard("PowerShell", &input, &dirs[0], &dirs, data),
                Guard::Pass,
                "{text}"
            );
        }
    }
}

#[test]
fn g19_168_a_wildcard_does_not_write_into_a_read_only_folder_under_a_writable_one() {
    let dir = tempfile::tempdir().unwrap();
    let root = plain_temp(&dir);
    let (data, rw) = (root.join("data"), root.join("tool"));
    let work = data.join("don/teams/x/7");
    for p in [&work, &rw.join("kept"), &rw.join("out")] {
        fs::create_dir_all(p).unwrap();
    }
    let list = [
        Folder {
            path: rw.clone(),
            write: true,
        },
        Folder {
            path: rw.join("kept"),
            write: false,
        },
    ];
    let dirs = [work.clone()];
    let got = |text: String| {
        let input = json!({ "command": text });
        check_order_with("Bash", &input, &work, &dirs, &data, &list)
    };
    let rw = s(&rw);
    for text in [
        format!("touch {rw}/*/a"),
        format!("cp x {rw}/k?pt/a"),
        format!("d=kept; touch {rw}/$d/a"),
        format!("touch {rw}/out/.*/a"),
    ] {
        let answer = got(text.clone());
        assert!(matches!(answer, Guard::Ask(_)), "{text}: {answer:?}");
    }
    assert_eq!(got(format!("cp x {rw}/out/*.dxf")), Guard::Pass);
    assert_eq!(got(format!("touch {}/*.txt", s(&work))), Guard::Pass);
}

#[test]
fn g19_169_a_network_folder_is_refused_in_any_case() {
    let data = Path::new("C:/data");
    for path in [
        r"\\?\unc\server\share",
        r"\\?\Unc\server\share",
        r"\\.\UNC\server\share",
        "//?/unc/server/share",
    ] {
        assert_eq!(
            folder_refusal(Path::new(path), data),
            Some("thư mục trên mạng không dùng được"),
            "{path}"
        );
    }
}

#[test]
fn g19_170_more_sign_in_stores_are_not_taken() {
    let dir = tempfile::tempdir().unwrap();
    let root = plain_temp(&dir);
    let data = root.join("data");
    let mut bad = vec![root.join("p/.codex"), root.join("p/.gemini")];
    for p in &bad {
        fs::create_dir_all(p).unwrap();
    }
    // Only those that are on this machine can be asked about.
    for (var, names) in [
        ("LOCALAPPDATA", &["Packages", "CocCoc", "Vivaldi"][..]),
        ("APPDATA", &["Opera Software"][..]),
    ] {
        if let Some(root) = std::env::var_os(var) {
            let root = PathBuf::from(root);
            bad.extend(names.iter().map(|n| root.join(n)).filter(|p| p.is_dir()));
        }
    }
    for path in &bad {
        assert!(folder_refusal(path, &data).is_some(), "{path:?}");
    }
}

#[test]
fn g19_171_a_quoted_path_with_a_space_is_read_whole_in_a_write() {
    let dir = tempfile::tempdir().unwrap();
    let root = plain_temp(&dir);
    let (data, rw, beside) = (root.join("data"), root.join("tool"), root.join("tool old"));
    let work = data.join("don/teams/x/7");
    for p in [&work, &rw, &beside] {
        fs::create_dir_all(p).unwrap();
    }
    let list = [Folder {
        path: rw.clone(),
        write: true,
    }];
    let dirs = [work.clone()];
    let got = |text: String| {
        let input = json!({ "command": text });
        check_order_with("Bash", &input, &work, &dirs, &data, &list)
    };
    for text in [
        format!("touch \"{}/a\"", s(&beside)),
        format!("cp x '{}/a'", s(&beside)),
    ] {
        let answer = got(text.clone());
        assert!(matches!(answer, Guard::Ask(_)), "{text}: {answer:?}");
    }
    assert_eq!(got(format!("touch \"{}/a\"", s(&rw))), Guard::Pass);
}
