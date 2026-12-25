//! G19 item 25, the PO's rule of 25/12/2026: in Auto the assistant reads anywhere without a
//! card. Writing outside, deleting, sending and the places of keys still ask.

use std::path::Path;

use ahw_core::claude::guard::{Guard, check, check_auto};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Rig {
    /// The folder of the session, which is all it was given.
    own: TempDir,
    /// Any other folder of the machine: `repo/src/a.rs`, `repo/notes.md`, `skills/one/SKILL.md`.
    far: TempDir,
}

fn slashes(path: &Path) -> String {
    let path = path.canonicalize().unwrap();
    let path = path.to_string_lossy().replace('\\', "/");
    path.strip_prefix("//?/").unwrap_or(&path).to_owned()
}

impl Rig {
    fn new() -> Self {
        let (own, far) = (TempDir::new().unwrap(), TempDir::new().unwrap());
        for file in ["repo/src/a.rs", "repo/notes.md", "skills/one/SKILL.md"] {
            let file = far.path().join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "x").unwrap();
        }
        Self { own, far }
    }

    fn far(&self) -> String {
        slashes(self.far.path())
    }

    fn ask(&self, tool: &str, input: &Value) -> Guard {
        let own = self.own.path();
        check_auto(tool, input, own, &[], own)
    }

    /// `FAR` in the command is the folder outside.
    fn bash(&self, command: &str) -> Guard {
        let command = command.replace("FAR", &self.far());
        self.ask("Bash", &json!({ "command": command }))
    }

    fn powershell(&self, command: &str) -> Guard {
        let command = command.replace("FAR", &self.far());
        self.ask("PowerShell", &json!({ "command": command }))
    }

    fn all_pass(&self, commands: &[&str]) {
        for c in commands {
            assert_eq!(self.bash(c), Guard::Pass, "should not ask: {c}");
        }
    }

    fn all_ask(&self, commands: &[&str]) {
        for c in commands {
            let answer = self.bash(c);
            assert!(matches!(answer, Guard::Ask(_)), "should ask: {c}");
        }
    }
}

/// The shapes of the commands the PO was asked about on 25/12/2026.
#[test]
fn auto_reads_outside_without_a_card() {
    Rig::new().all_pass(&[
        "ls FAR",
        r#"timeout 20 ls -d ~/*/ FAR/*/ 2>/dev/null | grep -i -E 'ahw|workflow|plugin'"#,
        r#"timeout 20 ls "FAR/repo" "FAR/skills" | head -80"#,
        "cd FAR/skills; ls -d on*; grep -rnE \"Ø ?0[,.]1|Ø ?2\\b|0\\.1 ?mm\" on* --include=*.md --include=*.py | cut -c1-400 | head -40",
        "cd FAR/skills; ls one; wc -l one/SKILL.md; grep -nE \"lỗ|taro\" one/SKILL.md | cut -c1-330 | head -30; echo =====VE; grep -n x one/SKILL.md",
        "cd \"FAR/repo\"; ls; grep -rln 'ohta_ve\\b' --include=*.rs --include=*.{ts,tsx} --exclude-dir=target . 2>/dev/null | head -20",
        "head -c 1500 FAR/repo/notes.md; echo; echo ----; sed -n 243,330p \"FAR/repo/src/a.rs\"",
        "cd FAR; for m in 1 2 3; do echo \"== $m\"; find . -maxdepth 2 -name \"$m*\" | head; find ./$m -type f 2>/dev/null | head -80; done",
        "for f in FAR/skills/*/SKILL.md; do echo \"$f\"; head -5 \"$f\"; done",
        "find FAR -not -path '*/node_modules/*' \\( -name '*13*' -o -name '*14*' \\) 2>/dev/null | head -60",
        "cat FAR/repo/notes.md | sort | uniq -c",
        "ls FAR && cat FAR/repo/notes.md 2>&1",
        "ls ~; ls -la ~ | head",
        "cat ~/.claude/skills/one/SKILL.md; cat ~/.claude/projects/x/memory/MEMORY.md",
        "diff FAR/repo/notes.md FAR/repo/src/a.rs",
        "cut -d '/' -f 2 FAR/repo/notes.md",
    ]);
}

/// The word "teams" in a folder a command searches does not make it a send.
#[test]
fn a_search_is_not_a_send_on_teams() {
    let r = Rig::new();
    let search = "timeout 20 grep -rhE -A22 'pub fn (chan|repeat)\\b' --include=*.rs x-teams-ai";
    r.all_pass(&[&format!("cd FAR; {search} | cut -c1-180 | head -100")]);
    // Also outside Auto, and when the command does more than read.
    let own = r.own.path();
    for command in [search.to_owned(), format!("{search} > a.txt")] {
        let input = json!({ "command": command });
        let teams = Guard::Ask("Lệnh gửi hoặc sửa trên Teams".into());
        assert_ne!(check("Bash", &input, own, &[], own), teams, "{command}");
    }
    for command in [
        "timeout 20 x-teams chat send hi",
        "timeout 20 bash -c 'x-teams chat send hi'",
        "timeout -k 5 20 x-teams chat send grep",
        "timeout 20 find . -exec x-teams chat send hi",
        "timeout 20 grep x a.txt | x-teams chat send hi",
    ] {
        let input = json!({ "command": command });
        let answer = check("Bash", &input, own, &[], own);
        assert!(matches!(answer, Guard::Ask(_)), "{command}");
    }
}

#[test]
fn the_reading_tools_pass_outside_and_the_writing_ones_ask() {
    let r = Rig::new();
    let file = format!("{}/repo/notes.md", r.far());
    for (tool, input) in [
        ("Read", json!({ "file_path": file })),
        ("Grep", json!({ "path": r.far(), "pattern": "x" })),
        ("Glob", json!({ "path": r.far(), "pattern": "**/*.rs" })),
        ("Glob", json!({ "pattern": format!("{}/**/*.rs", r.far()) })),
        ("LS", json!({ "path": r.far() })),
    ] {
        assert_eq!(r.ask(tool, &input), Guard::Pass, "{tool}");
    }
    for tool in ["Write", "Edit", "MultiEdit"] {
        let answer = r.ask(tool, &json!({ "file_path": file }));
        assert!(matches!(answer, Guard::Ask(_)), "{tool}");
    }
}

#[test]
fn writing_deleting_and_running_outside_still_ask() {
    Rig::new().all_ask(&[
        "echo x > FAR/a.txt",
        "ls FAR > FAR/a.txt",
        "ls FAR >> FAR/a.txt",
        "ls FAR 2> FAR/a.txt",
        "cp FAR/repo/notes.md FAR/b.md",
        "cat FAR/repo/notes.md | tee FAR/b.md",
        "rm FAR/repo/notes.md",
        "find FAR -name '*.md' -delete",
        "find FAR -name '*.md' -exec cat {} +",
        "sort -o FAR/b.md FAR/repo/notes.md",
        "uniq FAR/repo/notes.md FAR/b.md",
        "sed -i s/a/b/ FAR/repo/notes.md",
        "sed -n 'w FAR/b.md' FAR/repo/notes.md",
        "python FAR/repo/a.py",
        "FAR/repo/a.exe",
        "cd FAR && python a.py",
        "cd FAR; touch a",
        "ls FAR | xargs rm",
        "ls $(cat FAR/repo/notes.md)",
        "ls FAR `cat a`",
        "cat FAR/$x",
        "cat \"FAR/${x}/a\"",
        "ls FAR & rm -rf x",
        "ls FAR; git push",
        "for PATH in FAR/repo; do ls; done",
        "for m in 1; do rm FAR/$m; done",
        "cat < FAR/repo/notes.md",
        "rg --pre FAR/a.exe x FAR",
        "cat 'FAR/repo/notes.md",
    ]);
}

#[test]
fn the_places_of_keys_still_ask() {
    let r = Rig::new();
    r.all_ask(&[
        "cat ~/.ssh/id_rsa",
        "ls ~/.ssh",
        "cat $HOME/.ssh/config",
        "cat \"$HOME/.aws/credentials\"",
        "cd ~/.ssh; cat config",
        "cd ~; cat .ssh/config",
        "cd ~ && cat .claude/.credentials.json",
        "cat ~/.claude/settings.json",
        "cat ~/.claude.json",
        "cat ~/.git-credentials",
        "cat FAR/repo/.env",
        "cat FAR/repo/server.pem",
        "cat FAR/../../../../.ssh/config",
        // A search through a folder that holds them.
        "grep -r token ~",
        "grep -Rn token ~/",
        "cd ~; grep -rn token",
        "cd ~; grep -rn token .",
        "cd ~; grep -r -A 3 token",
        "cd ~; rg token",
        "cat ~/*",
        "cat ~/*/config",
        "cat ~/.s*/config",
        "for d in .ssh .aws; do cat ~/$d/config; done",
        "for d in ~/.ssh/*; do cat $d; done",
        // The pattern is not where grep reads.
        "grep -e token ~/.ssh/config",
        "grep -h -- -x ~/.ssh/config",
        "grep --regexp=token ~/.ssh/config",
        // The folder the shell stands in is not certain.
        "ls FAR/none && cd FAR; cat config",
        "cd ~/.ssh || cd FAR; cat config",
        "cd ~ | cat; cat .ssh/config",
    ]);
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME"));
    let home = home.unwrap();
    for (tool, input) in [
        (
            "Read",
            json!({ "file_path": format!("{home}/.ssh/id_rsa") }),
        ),
        (
            "Read",
            json!({ "file_path": format!("{home}/.claude.json") }),
        ),
        ("Grep", json!({ "path": home, "pattern": "token" })),
        (
            "Glob",
            json!({ "path": format!("{home}/.aws"), "pattern": "*" }),
        ),
        ("Read", json!({ "file_path": r"\\server\share\a.txt" })),
    ] {
        assert!(
            matches!(r.ask(tool, &input), Guard::Ask(_)),
            "{tool} {input}"
        );
    }
}

#[test]
fn powershell_reads_too() {
    let r = Rig::new();
    for c in [
        "Get-ChildItem 'FAR/repo' -Recurse -Filter *.rs | Select-Object -First 5",
        "Get-Content FAR/repo/notes.md | Select-String x",
    ] {
        assert_eq!(r.powershell(c), Guard::Pass, "{c}");
    }
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME"));
    let home = home.unwrap().replace('\\', "/");
    for c in [
        "Set-Content FAR/a.txt x".to_owned(),
        "Get-Content FAR/repo/notes.md | Out-File FAR/a.txt".to_owned(),
        "Get-Content FAR/repo/.env".to_owned(),
        format!("Get-Content '{home}/.ssh/config'"),
        format!("Get-ChildItem '{home}' -Recurse | Select-String token"),
        "Remove-Item FAR/repo/notes.md".to_owned(),
    ] {
        assert!(matches!(r.powershell(&c), Guard::Ask(_)), "{c}");
    }
}

/// The other modes keep the rule of before.
#[test]
fn outside_auto_a_read_outside_asks() {
    let r = Rig::new();
    let own = r.own.path();
    let input = json!({ "command": format!("ls {}", r.far()) });
    assert!(matches!(
        check("Bash", &input, own, &[], own),
        Guard::Ask(_)
    ));
}

/// What an independent review of the rule got through on 25/12/2026.
#[test]
fn what_the_review_got_through_asks() {
    let r = Rig::new();
    let repo = r.far.path().join("repo");
    std::fs::write(repo.join("server.pem"), "x").unwrap();
    r.all_ask(&[
        "cd FAR; for x in 'a[$(rm -rf y)]'; do echo $[x]; done",
        "grep -v ~/.ssh/* FAR/repo/notes.md",
        "grep -e -- -re . ~",
        "grep --include -- -r . ~",
        "cd FAR; grep -r token ../../..",
        "cat /d/../proc/self/environ",
        "cd ~; cd 'Documents.'; grep -r token .",
        "cd ~; cd 'Documents '; grep -r token .",
        "cd ~; cd none/..; grep -r token .",
        "cd ~ ||\ncd FAR\ngrep -r token .",
        "cd ~ |\ncd FAR\ngrep -r token .",
        "cd FAR; for x in .ssh/config; do true; done; for x in a; do true; done | true; cat ~/$x",
        "for _ in a.txt; do echo ~/.ssh/id_rsa; cat ~/$_; done",
        "grep -r token ~/.claude/skills/*/../../..",
        "cut -c1- -- -d ~/.ssh/config",
        "cut -c1- --output-delimiter -d ~/.ssh/config",
        "cut -f -d ~/.ssh/config",
        "cd ~; wc --files0-from=.git-credentials",
        "cd ~; du --files0-from=.git-credentials",
        "cd ~; diff --from-file=.git-credentials FAR/repo/notes.md",
        "cd ~; grep -f.git-credentials FAR/repo/notes.md",
        "cd ~; grep --file=.git-credentials x FAR/repo/notes.md",
        "cd ~; grep -r -A 3 .claude",
        "cat FAR/repo/server.pe*",
        "cat FAR/repo/*",
        "cat FAR/*/s*.pem",
        "head FAR/*/*",
        "echo //host/share/*",
        "echo ~/.ssh/*",
        "cd FAR/repo; sort *",
        "cd FAR/repo; rg x *",
        "find -O3 ~/.ssh",
        "cat ~/.cargo/credentials.toml",
    ]);
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME"));
    let glob = json!({ "path": home.unwrap(), "pattern": ".ssh/*" });
    assert!(matches!(r.ask("Glob", &glob), Guard::Ask(_)));
    // The same shapes where nothing of keys is near.
    r.all_pass(&[
        "cat FAR/repo/n*.md",
        "cat FAR/repo/*.md",
        "head -3 FAR/*/*.md",
        "cd FAR/repo; grep -n -A 3 'a::b' *.md",
        "grep -rn --color=never -e x -m 5 FAR",
        "ls FAR |\n head -3 &&\n ls FAR",
        "rg -n -g '*.rs' 'fn x' FAR",
    ]);
}

/// What the second round of that review got through.
#[test]
fn what_the_second_review_got_through_asks() {
    let r = Rig::new();
    let repo = r.far.path().join("repo");
    std::fs::write(repo.join("id_rsa_work"), "x").unwrap();
    std::fs::write(repo.join(".env"), "x").unwrap();
    r.all_ask(&[
        "cd ~; for x in ''; do grep -r $x Documents; done",
        "cd ~; grep -r Documents/a*",
        "cat FAR/repo/*_work",
        "cat FAR/repo/id_rs?_work",
        "cat FAR/*/*_work",
        "for f in //host/share/*; do echo hi; done",
        "for f in FAR/repo/*; do sort $f; done",
        "cd FAR/repo; find . -d*",
        "cd FAR/repo; find . *",
    ]);
    // The shell stays where it is when it may not go in.
    let shut = repo.join("shut");
    std::fs::create_dir(&shut).unwrap();
    let icacls = |right: &[&str]| {
        let mut icacls = std::process::Command::new("icacls");
        let out = icacls.arg(&shut).args(right).output().unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    r.all_pass(&["cd FAR/repo/shut; grep -r token ."]);
    icacls(&["/deny", "*S-1-1-0:(RX)"]);
    let goes = r.ask(
        "Bash",
        &json!({ "command": "cd ~; cd SHUT; grep -r token ."
        .replace("SHUT", &shut.to_string_lossy().replace('\\', "/")) }),
    );
    // An administrator with the right to back up gets in all the same.
    let closed = shut.read_dir().is_err();
    icacls(&["/remove:d", "*S-1-1-0"]);
    assert_eq!(matches!(goes, Guard::Ask(_)), closed);
    let far = r.far.path().to_string_lossy().replace('\\', "/");
    for command in ["repo/*env", "*/*env"] {
        let input = json!({ "command": format!("Get-Content {far}/{command}") });
        assert!(
            matches!(r.ask("PowerShell", &input), Guard::Ask(_)),
            "{command}"
        );
    }
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME"));
    let home = home.unwrap();
    for pattern in ["AppData/Local/Google/**", "{.ssh,x}/*", ".{ssh,aws}/*"] {
        let glob = json!({ "path": home, "pattern": pattern });
        assert!(matches!(r.ask("Glob", &glob), Guard::Ask(_)), "{pattern}");
    }
    let glob = json!({ "path": far, "pattern": "repo/**/*.{md,rs}" });
    assert!(matches!(r.ask("Glob", &glob), Guard::Pass));
    r.all_pass(&[
        "cat FAR/*/*.md",
        "for f in FAR/repo/*.md; do head -3 \"$f\"; done",
        "find FAR -name '*.md' -type f",
    ]);
}
