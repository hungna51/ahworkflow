//! A command that may write and names a quoted path with spaces (G19-176 to G19-178).

use std::fs;
use std::path::{Path, PathBuf};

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
    /// `tool` and `my files (x86)` are read and write, `my skills` is read only, `tool old a`
    /// is not listed.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let root = PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"));
        // Real working folders have spaces in their names.
        let root = root.join("My Work");
        let data = root.join("data");
        let work = data.join("don/teams/x/7");
        for name in ["tool", "tool old", "my files (x86)", "my skills"] {
            fs::create_dir_all(root.join(name)).unwrap();
        }
        fs::create_dir_all(&work).unwrap();
        let folder = |name: &str, write| Folder {
            path: root.join(name),
            write,
        };
        Self {
            list: vec![
                folder("tool", true),
                folder("my files (x86)", true),
                folder("my skills", false),
            ],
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

    fn all(&self, tool: &str, pass: bool, commands: &[&str]) {
        let wrong: Vec<String> = (commands.iter())
            .filter_map(|c| {
                let got = self.guard(tool, c);
                let ok = if pass {
                    got == Guard::Pass
                } else {
                    matches!(got, Guard::Ask(_))
                };
                (!ok).then(|| format!("{tool} {c}: {got:?}"))
            })
            .collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}

#[test]
fn g19_176_a_quoted_spaced_path_inside_a_granted_folder_passes() {
    let r = Rig::new();
    let both = [
        "touch \"@/my files (x86)/a.txt\"",
        "cp a.txt '@/my files (x86)/sub dir/a.txt'",
        "python \"@/my files (x86)/ve.py\" --out=\"@/my files (x86)/out dir\"",
        "mkdir \"@/tool/new dir\" && touch \"@/tool/new dir/a\"",
    ];
    r.all("Bash", true, &both[..]);
    r.all("PowerShell", true, &both[..3]);
    r.all(
        "PowerShell",
        true,
        &[
            "Set-Content -Path:\"@/my files (x86)/a.txt\" -Value x",
            "Copy-Item a.txt,'@/my files (x86)/a b' '@/tool/c d'",
        ],
    );
}

#[test]
fn g19_177_a_spaced_path_beside_a_granted_folder_still_asks() {
    let r = Rig::new();
    let both = [
        "touch \"@/tool old/a\"",
        "cp x '@/tool old/a'",
        "cp x \"@/my skills/a b\"",
        "cp x \"@/tool/../tool old/a b\"",
        "cp \"@/tool/a b\" \"@/tool old/a b\"",
        "rm \"@/tool/a b\"",
        "cp x \"../../../../../tool old/a b\"",
    ];
    r.all("Bash", false, &both);
    r.all("PowerShell", false, &both);
}

#[test]
fn g19_178_a_split_that_is_not_certain_asks_as_before() {
    let r = Rig::new();
    let both = [
        // Odd and nested quotes.
        "touch \"@/tool/a b",
        "touch \"@/tool/a b\" 'x",
        "touch \"@/tool/it's here/a\"",
        "touch '@/tool/say \"a\"/b c'",
        "touch '@/tool/a b''c'",
        "touch \"@/tool/a b\"c",
        // Curly quotes.
        "touch \u{201c}@/tool/a b\u{201d}",
        "touch \"@/tool/a b\" \u{2019}",
        // Variables, escapes and sub-commands.
        "touch \"@/tool/$x y\"",
        "touch '@/tool/$x y'",
        "touch \"@/tool/a b\" $(echo c)",
        "touch \"@/tool/a b\" `echo c`",
        "touch \"@/tool/a b\" (echo c)",
        "touch \"@/tool/a b\\\"\" \"c d\"",
        "touch \"@/tool/%X% y/a\"",
        // Another shell reads the quoted text again.
        "cmd /c \"@/tool/a b\"",
        "cmd /c \"type x > @/tool old/a\"",
        "bash -c \"@/tool/a b\"",
        "powershell -Command \"@/tool/a b\"",
        "python -c \"@/tool/a b\"",
        // A second path inside one quoted word.
        "touch \"@/tool/a /etc/b\"",
    ];
    r.all("Bash", false, &both);
    r.all("PowerShell", false, &both);
    r.all(
        "Bash",
        false,
        &["touch $'@/tool/a b'", "touch @/tool/a\\ b"],
    );
    r.all("PowerShell", false, &["touch \"@/tool/a`\"b c\""]);
}

#[test]
fn g19_179_with_no_folder_a_spaced_path_is_as_before() {
    let r = Rig::new();
    let dirs = [r.work.clone()];
    let work = r.work.to_string_lossy().replace('\\', "/");
    let text = format!("touch \"{work}/a b\" \"{}/tool/a b\"", r.root);
    let input = json!({ "command": text });
    let got = check_order_with("Bash", &input, &r.work, &dirs, Path::new("C:/data"), &[]);
    assert!(matches!(got, Guard::Ask(_)), "{got:?}");
}
