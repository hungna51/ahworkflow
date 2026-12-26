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

/// Where the plugin context-mode keeps the program that reads the rest of a long result.
const SEARCH: &str = "~/.claude/plugins/cache/context-mode/context-mode/2.2.7/search.mjs";

fn home() -> String {
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME"));
    home.unwrap().replace('\\', "/")
}

/// G19-236: the first card of 26/12/2026.
#[test]
fn the_rest_of_a_long_result_is_read_without_a_card() {
    let r = Rig::new();
    let own = slashes(r.own.path());
    let search = SEARCH.replace('~', &home());
    let back = search.replace('/', "\\");
    r.all_pass(&[
        &format!(
            "cd '{own}'; S='{back}'; node \"$S\" sc '' '{own}'; echo; echo =====OVERDUE; node \"$S\" sd '' '{own}'"
        ),
        &format!("node '{back}' s2by 'Đọc phần xét' '{own}'"),
        &format!("node {SEARCH} s8"),
        &format!("node {} s8 x", SEARCH.replace("2.2.7", "3.0.0")),
        &format!("cd ~; for s in s8 s9; do node '{search}' $s 'a b' '{own}' | head -c 6500; echo; done"),
        "f=FAR/repo; grep -n x \"$f/notes.md\"",
    ]);
    let one = format!("node '{back}' s2by 'Đọc phần xét' '{own}'");
    assert_eq!(r.powershell(&one), Guard::Pass);
    let two = format!("$s='{back}'; foreach($i in 's1','s2'){{ node $s $i '' '{own}' }}");
    assert!(matches!(r.powershell(&two), Guard::Ask(_)), "two values");
    r.all_ask(&[
        // Another program, or this one on the results of another folder.
        &format!("node {} s8 x", SEARCH.replace("search", "run")),
        &format!(
            "node {} s8 x",
            SEARCH.replace("cache/context-mode", "cache/other")
        ),
        &format!("node {SEARCH} s8 x FAR"),
        &format!("node -r FAR/a.js {SEARCH} s8 x"),
        &format!("cd FAR; node {SEARCH} s8 x"),
        "node FAR/search.mjs s8 x",
        &format!("node {SEARCH}/../../../../../../x/search.mjs s8 x"),
        // What a variable holds is followed, and only where it is sure.
        "x=.ssh/config; cat ~/$x",
        "x=~/.ssh; cat $x/config",
        "x=FAR/repo; true && x=$HOME/.ssh; cat $x/config",
        "x=a.txt; for i in FAR/*; do cat ~/$x; x=.ssh/config; done",
        "x=a | true; cat ~/$x",
        "PATH=FAR; ls FAR",
        "x=1 FAR/repo/a.exe",
    ]);
}

/// G19-237: the second card of 26/12/2026, and the shapes of others.
#[test]
fn a_powershell_script_that_only_reads_needs_no_card() {
    let r = Rig::new();
    for c in [
        r#"$r='FAR/repo'; Select-String -Path "$r\*.md" -Pattern 'x' -Encoding utf8 | Select-Object -First 8 | ForEach-Object { $_.Filename+': '+$_.Line.Trim() }; foreach($b in 'FAR','FAR/skills'){ if(Test-Path "$b\don"){ "don: $b\don"; foreach($m in 'm-1','m-2'){ if(Test-Path "$b\don\$m"){ "$m => " + ((Get-ChildItem "$b\don\$m" -Recurse -File | Select-Object -First 25 -Expand Name) -join ', ') } else {"$m => chưa có"} } } }"#,
        r#"$t=(Get-Item FAR/skills).Target; "target: $t"; $r=$t -replace '\\\.claude\\skills\\one.*$',''; Get-ChildItem $r -ErrorAction SilentlyContinue | Select-Object -First 40 -Expand Name; Get-Content "$t\ghi.md" -Encoding utf8"#,
        "Get-ChildItem FAR/repo -Recurse -Filter *.md | % { \"== $($_.Name)\"; Get-Content $_.FullName -TotalCount 5 }",
        "Get-ChildItem FAR | Select-Object Name,@{n='KB';e={[math]::Round($_.Length/1KB,1)}} | Format-Table -AutoSize | Out-String",
        "$n = 0; Get-ChildItem FAR -File 2>$null | Where-Object { $_.Length -gt 10 } | ForEach-Object { $n++ }; \"$n tệp\"",
        "try { [IO.File]::ReadAllText('FAR/repo/notes.md') } catch { 'lỗi' }",
        "cd FAR/repo; Get-Content notes.md | Measure-Object -Line",
        "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-Content FAR/repo/notes.md",
        "$h = Join-Path $HOME '.claude/skills'; Get-ChildItem $h -Directory",
    ] {
        assert_eq!(r.powershell(c), Guard::Pass, "should not ask: {c}");
    }
}

/// G19-238: the same shapes that write, run something or read keys.
#[test]
fn a_powershell_script_that_does_more_asks() {
    let r = Rig::new();
    for c in [
        "$x='FAR/a.txt'; 'a' > $x",
        "$x='FAR/a.txt'; 'a' | Set-Content $x",
        "$x='FAR/a.txt'; 'a' | Out-File $x",
        "foreach($f in 'a'){ Copy-Item FAR/repo/notes.md \"FAR/$f\" }",
        "Get-ChildItem FAR | % { $_.Delete() }",
        "Get-ChildItem FAR | % Delete",
        "Get-ChildItem FAR | % { $_.CopyTo('FAR/b') }",
        "$f=Get-Item FAR/repo/notes.md; $f.Replace('FAR/b','FAR/c')",
        "$f=Get-Item FAR/repo/notes.md; $f.IsReadOnly = $true",
        "$f=Get-Item FAR/repo/notes.md; $m='Delete'; $f.$m()",
        "Get-ChildItem FAR | % { & $_.FullName }",
        "& 'FAR/repo/a.exe'",
        ". FAR/repo/a.ps1",
        "FAR/repo/a.exe",
        "$b={ Get-ChildItem FAR }; & $b",
        "[IO.File]::WriteAllText('FAR/a','x')",
        "[Diagnostics.Process]::Start('FAR/repo/a.exe')",
        "$t=[IO.File]; $t::Delete('FAR/a')",
        "Get-ChildItem FAR | Tee-Object FAR/a.txt",
        "Get-Content FAR/repo/notes.md | Invoke-Expression",
        "if (Test-Path FAR) { Remove-Item FAR/repo }",
        "function Get-Item { x }; Get-Item FAR",
        "Set-Alias gci x; gci FAR",
        "$PSDefaultParameterValues['*:Path']='x'; Get-Content FAR/repo/notes.md",
        "sort.exe FAR/repo/notes.md /o FAR/b",
        "$x=@{Path='FAR/a'}; Get-Content @x",
        "$env:PATH='FAR'; Get-ChildItem FAR",
        "$env:ANTHROPIC_API_KEY; Get-ChildItem FAR",
        "git -C FAR push",
        // Keys.
        "$h=$HOME; Get-Content \"$h/.ssh/config\"",
        "$h=\"$HOME/.ssh\"; Get-ChildItem $h",
        "foreach($d in '.aws','x'){ Get-ChildItem \"$HOME/$d\" }",
        "Get-Content (Join-Path $HOME '.ssh/config')",
        "\"$HOME/.ssh/config\" | Get-Content",
        "Get-ChildItem $HOME | % { Get-Content $_.FullName }",
        "Get-ChildItem $HOME -Recurse | Select-String token",
        "$HOME | Get-ChildItem -Recurse | Get-Content",
        "$HOME | % { Get-ChildItem $_ -Recurse | Get-Content }",
        "cd $HOME; Get-ChildItem -Recurse | Get-Content",
        "$p=(Get-Item FAR).Parent; Get-ChildItem $p -Recurse | Get-Content",
        "foreach($n in Get-Content FAR/repo/notes.md){ Get-Content \"$HOME/$n\" }",
        "Get-Content FAR/repo/../../../../.ssh/config",
        "Get-Content '//host/share/a.txt'; $x=1",
        "$a = 'a'; Get-Content \"$env:LOCALAPPDATA/Google/$a\"",
    ] {
        assert!(matches!(r.powershell(c), Guard::Ask(_)), "should ask: {c}");
    }
}

/// G19-239: git that only shows.
#[test]
fn git_that_only_shows_needs_no_card() {
    let r = Rig::new();
    let git = r.far.path().join("repo/.git");
    std::fs::create_dir(&git).unwrap();
    std::fs::write(git.join("config"), "[core]\n\tbare = false\n").unwrap();
    r.all_pass(&[
        "cd FAR/repo; git status --short -- src; git diff --stat -- src | tail -8",
        "git -C FAR/repo log --oneline -5; git -C FAR/repo show HEAD:src/a.rs | head",
        "git -C FAR/repo branch --show-current",
    ]);
    let input = "$r='FAR/repo'; git -C $r log --oneline -3";
    assert_eq!(r.powershell(input), Guard::Pass);
    r.all_ask(&[
        "git -C FAR/repo push",
        "git -C FAR/repo commit -m x",
        "git -C FAR/repo branch -D x",
        "git -C FAR/repo stash",
        "git -C FAR/repo diff --output=FAR/a.txt",
        "git -C FAR/repo diff --outp FAR/a.txt",
        "git -C FAR/repo diff --no-index FAR/repo/notes.md ~/.ssh/config",
        "git -C FAR/repo show HEAD:.env",
        "git -c core.pager=x -C FAR/repo log",
        "git -C FAR/skills status",
        "git -C FAR/repo config --list",
    ]);
    // A repository that came with a download may name a program that git runs.
    std::fs::write(git.join("config"), "[core]\n\tfsmonitor = x.exe\n").unwrap();
    r.all_ask(&["git -C FAR/repo status"]);
}

/// G19-240: what an independent review of G19-236 to 239 got through on 26/12/2026.
#[test]
fn what_the_review_of_scripts_got_through_asks() {
    let r = Rig::new();
    let many = "$a=".repeat(1000);
    let index = "$h['a']=".repeat(20000);
    let looks = "Get-Content \"FAR/$a/$b/x\"; ".repeat(300);
    let list = (0..8)
        .map(|i| format!("'{i}'"))
        .collect::<Vec<_>>()
        .join(",");
    for c in [
        // They never came to an end, or took the app down.
        "git -C FAR log -3 --format=%h,%ad,%s",
        "Get-ChildItem FAR -File <# note #> | Select-Object Name",
        "Get-Content FAR/a.txt < b.txt",
        "$x=\"FAR\"; Get-ChildItem $x\u{3000}-File",
        &format!("ls FAR; {many}1"),
        &format!("ls FAR; {index}1"),
        &format!("foreach($a in {list}){{ foreach($b in {list}){{ {looks} }} }}"),
        // Writing.
        "$nullfile='FAR/a.txt'; Get-Content FAR/x.txt > $nullfile",
        "$nullx='FAR/a.txt'; Get-ChildItem FAR 2>$nullx",
        "$h=@{path=(Get-Item FAR/a.txt)}; $h.path.Replace('FAR/b.txt','FAR/c.txt')",
        "Get-ChildItem FAR | Select-Object @{n='Path';e={$_}} | % { $_.Path.Replace('b','c') }",
        "(Get-ChildItem FAR -File).GetEnumerator().Replace('b','c')",
        // Keys.
        "Get-ChildItem FAR; 'GH_TOKEN' | % { \"$((Get-Item \"Env:$_\").Value)\" }",
        "Get-ChildItem FAR; 'Env:' | % { Get-ChildItem $_ }",
        "Get-ChildItem FAR; 'x' | % { Get-ChildItem \"C:$_\" }",
        "'~/Documents','~' | % { Get-ChildItem $_ -Recurse -File | Select-String token }",
        "'~/AppData/Local/Google/Chrome/User Data/Local State' | % { Get-Content $_ }",
        "'~/AppData/Local/Google' | % { Get-ChildItem $_ }",
        "cd FAR; '/Users' | % { Get-ChildItem $_ -Recurse | Get-Content }",
        r"'\\host\share' | % { Get-ChildItem $_ }",
        r"'\\localhost\C$\Users' | % { Get-ChildItem $_ }",
        "Join-Path $env:LOCALAPPDATA 'Google/Chrome/User Data/Local State' | % { Get-Content $_ }",
        "Join-Path $HOME 'AppData/Local/Google/Chrome/User Data' | % { Get-ChildItem $_ }",
        "$env:TEMP + '/../Google/Chrome/User Data/Local State' | % { Get-Content $_ }",
        "$x=\"$env:TEMP\"; $x += '/../..'; Get-ChildItem $x -File | Get-Content",
        "Get-Item $env:TEMP | Select-Object -ExpandProperty Parent | Get-ChildItem -Recurse -File | Select-String token",
        "$p = \"$env:TEMP/x\" | Split-Path | Split-Path; Get-Content \"$p/Google/Chrome/Local State\"",
        "Get-Item FAR; Get-PSDrive -PSProvider FileSystem | Select-Object -Expand Root | % { Get-ChildItem $_ -Recurse -File | Select-String token }",
        "Get-Item FAR; Get-CimInstance Win32_UserProfile | % { Get-ChildItem $_.LocalPath -Recurse | Select-String token }",
        "Select-String -LP (Get-ChildItem $HOME -File).FullName token",
        "Select-String -PSPath (Get-ChildItem $HOME -File).FullName token",
        "Get-ChildItem FAR -Recurse -Filter *.env | % { Get-Content $_.FullName }",
        "Get-ChildItem FAR -Recurse -Include *.pe*,id_* | % { Get-Content $_.FullName }",
        "Get-ChildItem FAR -Recurse | ? Name -like '*.env' | % { Get-Content $_.FullName }",
        // The second round of that review.
        r#"ls FAR; 'C','D' | % { Get-ChildItem "${_}:\" -Recurse -File -Filter *.txt | Select-String token }"#,
        r#"ls FAR; 'C','D' | % { Get-ChildItem "$($_):/Users" -File | Get-Content }"#,
        "$d=(Get-Item \"$HOME/notes.txt\").DirectoryName; Get-ChildItem $d -Recurse -File | Select-String token",
        "Get-Item \"$HOME/notes.txt\" | % DirectoryName | Get-ChildItem -File | Get-Content",
        "Get-Item \"$HOME/a.txt\" | Select-Object -ExpandProperty DirectoryName | Get-ChildItem -File | Get-Content",
        r#"ls $env:TEMP -Directory | % { "$($_.FullName)\..\.." } | % { Get-ChildItem $_ -Recurse -File | Get-Content }"#,
        "Get-Content FAR/users.txt | % { Get-Content \"$_/AppData/Local/Google/Chrome/User Data/Local State\" }",
        "Get-ChildItem C:/Users -Directory | % { Get-ChildItem \"$($_.FullName)/AppData/Roaming/Microsoft\" -Recurse }",
        "[string]::Join('/',$HOME,'AppData/Local/Google/Local State') | % { Get-Content $_ }",
        r"'\\wsl$\Ubuntu\home' | % { Get-ChildItem $_ }",
        "ls FAR | % { $_.LinkTarget } | Get-ChildItem -Recurse -File | Get-Content",
    ] {
        assert!(
            matches!(r.powershell(c), Guard::Ask(_)),
            "should ask: {:.200}",
            c
        );
    }
    let repo = r.far.path().join("repo");
    let git = repo.join(".git");
    std::fs::create_dir_all(git.join("hooks")).unwrap();
    let config = "[core]\n\tbare = false\n[branch \"clean-command\"]\n\tremote = origin\n";
    std::fs::write(git.join("config"), config).unwrap();
    r.all_pass(&["git -C FAR/repo log --format='%h,%s' -S token -- '*.rs'"]);
    r.all_ask(&[
        "git -C FAR/repo blame --ignore-revs-file=FAR/a README.md",
        "git -C FAR/repo blame --ignore-revs-f FAR/a README.md",
        "git -C FAR/repo blame -SFAR/a README.md",
        "git -C FAR/repo ls-files -XFAR/a",
        "git -C FAR/repo ls-files --exclude-from=FAR/a",
        "git -C FAR/repo log -p -- '*.env'",
        "git -C FAR/repo show 'HEAD:config/.e?v'",
    ]);
    // What makes git run a program besides the plain settings.
    for file in [
        ".git/hooks/post-index-change",
        ".git/hooks/post-index-change.exe",
        ".git/commondir",
        ".gitmodules",
    ] {
        std::fs::write(repo.join(file), "x").unwrap();
        r.all_ask(&["git -C FAR/repo status"]);
        std::fs::remove_file(repo.join(file)).unwrap();
    }
    std::fs::create_dir_all(repo.join("src/objects")).unwrap();
    std::fs::write(repo.join("src/HEAD"), "x").unwrap();
    r.all_ask(&["git -C FAR/repo/src status"]);
    for config in [
        "[remote \"x\"] uploadpack = a.exe",
        "[include]\n\tpath = a",
        "[core][include]\n\tpath = a",
        "\u{feff}[include]\n\tpath = a",
        "[core] fsmonitor = a.exe",
    ] {
        std::fs::write(git.join("config"), config).unwrap();
        r.all_ask(&["git -C FAR/repo status"]);
    }
    std::fs::write(git.join("config"), "[extensions]\n\tworktreeConfig = true").unwrap();
    r.all_pass(&["git -C FAR/repo status"]);
    std::fs::write(git.join("config.worktree"), "[core]\n\tfsmonitor = a.exe").unwrap();
    r.all_ask(&["git -C FAR/repo status"]);
    std::fs::remove_file(git.join("config.worktree")).unwrap();
    // The same shapes with nothing wrong in them.
    for c in [
        r"Get-ChildItem FAR -Recurse -Filter *.md | ? { $_.Name -match '^\d+\.md$' } | % { $_.FullName.Split('\')[-1]; Get-Content $_.FullName }",
        "Get-ChildItem FAR -Recurse | Sort-Object Length | Select-Object -First 3 | % { $_.Name.Replace('a','b') }",
        "Get-ChildItem FAR -Recurse -Exclude *.env | % { Get-Content $_.FullName }",
        "git -C FAR/repo log --format='%h,%s' -3; $x=1",
        "Get-ChildItem FAR | Get-Content -TotalCount 2 2>$null | Select-String -Pattern '\\w+/x' -SimpleMatch",
    ] {
        assert_eq!(r.powershell(c), Guard::Pass, "should not ask: {c}");
    }
}
