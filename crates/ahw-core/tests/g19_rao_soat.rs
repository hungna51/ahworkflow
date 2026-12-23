//! The check script of a skill that stands in a read only folder (G19-180 to G19-182).

use std::fs;
use std::path::PathBuf;

use ahw_core::claude::guard::{Folder, Guard, check_order_with};
use serde_json::json;

struct Rig {
    _dir: tempfile::TempDir,
    data: PathBuf,
    work: PathBuf,
    root: String,
    list: Vec<Folder>,
}

impl Rig {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let root = PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"));
        // Real working folders have spaces in their names.
        let root = root.join("My Work");
        let data = root.join("data");
        let work = data.join("don/teams/x/7");
        for name in ["tool", "my skills/dir.py", "other"] {
            fs::create_dir_all(root.join(name)).unwrap();
        }
        fs::create_dir_all(&work).unwrap();
        for file in [
            "my skills/check.py",
            "my skills/ahw_teams.py",
            "my skills/a.txt",
            "tool/own.py",
            "other/x.py",
        ] {
            fs::write(root.join(file), "").unwrap();
        }
        let folder = |name: &str, write| Folder {
            path: root.join(name),
            write,
        };
        Self {
            list: vec![folder("tool", true), folder("my skills", false)],
            root: root.to_string_lossy().replace('\\', "/"),
            data,
            work,
            _dir: dir,
        }
    }

    fn guard(&self, tool: &str, text: &str) -> Guard {
        let text = text.replace("@/", &format!("{}/", self.root));
        let dirs = [self.work.clone()];
        let input = json!({ "command": text });
        check_order_with(tool, &input, &self.work, &dirs, &self.data, &self.list)
    }

    fn all(&self, want: fn(&Guard) -> bool, commands: &[&str]) {
        let mut wrong = Vec::new();
        for tool in ["Bash", "PowerShell"] {
            for c in commands {
                let got = self.guard(tool, c);
                if !want(&got) {
                    wrong.push(format!("{tool} {c}: {got:?}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}

const RUN: &str = "python -I \"@/my skills/check.py\"";

#[test]
fn g19_180_a_script_of_a_read_only_folder_runs_on_the_files_of_the_session() {
    let r = Rig::new();
    let commands = [
        RUN.to_owned(),
        "py -I \"@/my skills/check.py\" goi.json --strict".to_owned(),
        format!("{RUN} \"@/tool/a b.dxf\" --out=\"@/tool/kq\""),
        format!("{RUN} goi/a.json application/json 2>&1"),
        format!("{RUN} goi.json > ket-qua.txt"),
        format!("{RUN} goi.json | head -5"),
        format!("{RUN} a.json; {RUN} b.json"),
    ];
    let commands: Vec<&str> = commands.iter().map(String::as_str).collect();
    r.all(|g| *g == Guard::Pass, &commands);
}

#[test]
fn g19_181_any_other_shape_still_asks() {
    let r = Rig::new();
    let commands = [
        // Not the program, not the flags.
        "python \"@/my skills/check.py\"",
        "python -i \"@/my skills/check.py\"",
        "python -I -X utf8 \"@/my skills/check.py\"",
        "python -X utf8 -I \"@/my skills/check.py\"",
        "python -I -m check \"@/my skills/check.py\"",
        "python -I -c \"@/my skills/check.py\"",
        "python3 -I \"@/my skills/check.py\"",
        "@/tool/python.exe -I \"@/my skills/check.py\"",
        "node \"@/my skills/check.py\"",
        "cmd /c python -I \"@/my skills/check.py\"",
        // Not a real script of the folder.
        "python -I \"@/my skills/missing.py\"",
        "python -I \"@/my skills/dir.py\"",
        "python -I \"@/my skills/a.txt\"",
        "python -I \"@/my skills/../other/x.py\"",
        "python -I \"@/other/x.py\"",
        // Another path outside what may be written.
        "python -I \"@/my skills/check.py\" \"@/other/a\"",
        "python -I \"@/my skills/check.py\" \"@/my skills/a.txt\"",
        "python -I \"@/my skills/check.py\" --out=\"@/my skills/b\"",
        "python -I \"@/my skills/check.py\" -o@/other/a",
        "python -I \"@/my skills/check.py\" ../../../../../other/a",
        "python -I \"@/my skills/check.py\" > \"@/my skills/a.txt\"",
        "python -I \"@/my skills/check.py\" >> \"@/other/a\"",
        // Chaining that asks on its own.
        "python -I \"@/my skills/check.py\" && rm a",
        "cp x \"@/my skills/check.py\" && python -I \"@/my skills/check.py\"",
        "python -I \"@/my skills/check.py\" | tee \"@/my skills/a.txt\"",
        "python -I \"@/my skills/check.py\"; python \"@/my skills/check.py\"",
        "python -I \"@/my skills/check.py\" $x",
        "python -I \"@/my skills/check.py\" $(echo a)",
    ];
    r.all(|g| matches!(g, Guard::Ask(_)), &commands);
}

#[test]
fn g19_182_the_refusals_come_before_the_script_of_a_read_only_folder() {
    let r = Rig::new();
    let commands = [
        "python -I \"@/my skills/ahw_teams.py\" gui-tin x.json",
        "python -I \"@/my skills/ahw_teams.py\" gui-tin x.json --dry-run",
        "python -I \"@/my skills/check.py\" gui-tin x.json",
        "python -I \"@/my skills/check.py\" --nhan-don 7",
        "python -I \"@/my skills/check.py\" https://graph.microsoft.com/v1.0/me",
        "python -I \"@/my skills/check.py\" outbox.json > outbox.json",
    ];
    r.all(|g| matches!(g, Guard::Deny(_)), &commands);
    r.all(
        |g| *g == Guard::Pass,
        &["python -I \"@/my skills/ahw_teams.py\" gui-tin x.json --thu"],
    );
}
