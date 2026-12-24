//! The ways a command names the profile folder (G19-183 to G19-186). The guard reads that
//! folder from the environment, so each run is a new process of this test with its own.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ahw_core::claude::guard::{Folder, Guard, check_order, check_order_with};
use serde_json::json;

const ROOT: &str = "G19_RAO_ROOT";

struct Rig {
    home: PathBuf,
    data: PathBuf,
    work: PathBuf,
    list: Vec<Folder>,
    wrong: Vec<String>,
}

impl Rig {
    fn guard(&self, tool: &str, text: &str, list: &[Folder]) -> Guard {
        let dirs = [self.work.clone()];
        let input = json!({ "command": text });
        check_order_with(tool, &input, &self.work, &dirs, &self.data, list)
    }

    fn all(&mut self, tool: &str, want: &str, commands: &[&str]) {
        for c in commands {
            let got = self.guard(tool, c, &self.list);
            let ok = match want {
                "pass" => got == Guard::Pass,
                "ask" => matches!(got, Guard::Ask(_)),
                _ => matches!(got, Guard::Deny(_)),
            };
            if !ok {
                let home = self.home.display();
                self.wrong.push(format!("{home}: {tool} {c}: {got:?}"));
            }
        }
    }
}

fn rules(root: &Path) {
    let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap());
    let spaced = home.to_string_lossy().contains(' ');
    let data = root.join("data");
    let work = data.join("don/teams/x/7");
    fs::create_dir_all(&work).unwrap();
    for name in [
        "tool",
        ".claude/skills",
        ".claude/projects",
        ".ssh",
        ".config",
    ] {
        fs::create_dir_all(home.join(name)).unwrap();
    }
    fs::write(home.join(".claude/skills/check.py"), "").unwrap();
    let folder = |name: &str, write| Folder {
        path: home.join(name),
        write,
    };
    let mut r = Rig {
        list: vec![folder("tool", true), folder(".claude/skills", false)],
        home,
        data,
        work,
        wrong: Vec::new(),
    };

    // G19-183: written out as the shell writes it out.
    r.all(
        "Bash",
        "pass",
        &[
            "cat ~/.claude/skills/a.md",
            "cat \"$HOME/.claude/skills/a.md\"",
            "touch ~/tool/a",
            "cp a \"$HOME/tool/a b\"",
            "python -I ~/.claude/skills/check.py ~/tool/x",
        ],
    );
    r.all(
        "PowerShell",
        "pass",
        &[
            "Get-Content $env:USERPROFILE\\.claude\\skills\\a.md",
            "Get-Content \"$env:USERPROFILE/.claude/skills/a.md\"",
            "Get-Content $HOME\\.claude\\skills\\a.md",
            "Get-Content ~\\.claude\\skills\\a.md",
            "Set-Content $home/tool/a x",
            "python -I \"$env:userprofile/.claude/skills/check.py\" $HOME\\tool\\x",
        ],
    );
    // Bash splits an unquoted variable at its spaces.
    let unquoted = ["cat $HOME/.claude/skills/a.md", "touch $HOME/tool/a"];
    r.all("Bash", if spaced { "ask" } else { "pass" }, &unquoted);

    // G19-184: not that folder, not expanded by that shell, or closed.
    r.all(
        "Bash",
        "ask",
        &[
            "cat '$HOME/tool/a'",
            "cat \"~/tool/a\"",
            "cat ~other/tool/a",
            "cat $env:USERPROFILE/tool/a",
            "cat %USERPROFILE%/tool/a",
            "cat \"$USERPROFILE/tool/a\"",
            "cat $HOMEDRIVE/tool/a",
            "cat \"$OTHER/tool/a\"",
            "cat \"${HOME}/tool/a\"",
            "HOME=/x; cat \"$HOME/tool/a\"",
            "export HOME=/x && cat ~/tool/a",
            "bash -c \"cat ~/tool/a\"",
            "cat ~/.ssh/id",
            "cat ~/.config/x",
            "cat ~/.claude/settings.json",
            "cat ~/.claude/projects/x",
            "cat ~/tool/../.ssh/id",
            "cat ~/notes.txt",
            "touch ~/.claude/skills/a.md",
            "cp ~/tool/a ~/b",
        ],
    );
    r.all(
        "PowerShell",
        "ask",
        &[
            "Get-Content '$HOME/tool/a'",
            "Get-Content '~/tool/a'",
            "Get-Content %USERPROFILE%\\tool\\a",
            "Get-Content $env:APPDATA\\x",
            "Get-Content $env:HOME/tool/a",
            "Get-Content $HOME.Parent",
            "Get-Content $($HOME)/tool/a",
            "$env:USERPROFILE = 'C:/x'; Get-Content $env:USERPROFILE/tool/a",
            "Set-Item env:USERPROFILE C:/x; Get-Content ~/tool/a",
            "cmd /c type \"%USERPROFILE%\\tool\\a\"",
            "Get-Content $env:USERPROFILE\\.ssh\\id",
            "Get-Content ~\\.claude\\settings.json",
        ],
    );

    // G19-185: a refusal still sees the program behind the folder.
    r.all(
        "PowerShell",
        "deny",
        &[
            "& $HOME/tool/ohta-teams chat send hi",
            "& $env:USERPROFILE\\tool\\ohta-teams chat send hi",
            "python ~/tool/ahw_teams.py gui-tin x.json --dry-run",
        ],
    );

    // G19-186: with no folder in the list nothing is written out.
    for (tool, text) in [
        ("Bash", "cat ~/tool/a"),
        ("PowerShell", "Get-Content $HOME\\tool\\a"),
    ] {
        let got = r.guard(tool, text, &[]);
        let dirs = [r.work.clone()];
        let input = json!({ "command": text });
        assert_eq!(got, check_order(tool, &input, &r.work, &dirs, &r.data));
        assert!(matches!(got, Guard::Ask(_)), "{text}: {got:?}");
    }
    assert!(r.wrong.is_empty(), "{}", r.wrong.join("\n"));
}

#[test]
fn g19_183_the_profile_folder_is_written_out_before_a_path_is_judged() {
    if let Some(root) = std::env::var_os(ROOT) {
        rules(Path::new(&root));
        return;
    }
    for name in ["home", "ho ten"] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let root = PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"));
        let home = root.join(name);
        fs::create_dir_all(&home).unwrap();
        let out = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "g19_rao_ho_so::g19_183_the_profile_folder_is_written_out_before_a_path_is_judged",
                "--nocapture",
            ])
            .env(ROOT, &root)
            .env("USERPROFILE", &home)
            .env("HOME", &home)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
