//! Fewer cards, second round (G19-218 to G19-226). Decision of the product owner, 24/12/2026:
//! code given to `python -c` in an order session is asked about only when it deletes or names a
//! path outside every folder the session was given; a session that moves into a read only folder
//! and only reads there is not asked.

use std::fs;
use std::path::PathBuf;

use ahw_core::claude::guard::{Folder, Guard, check_order_with};
use serde_json::{Value, json};

struct Rig {
    _dir: tempfile::TempDir,
    data: PathBuf,
    work: PathBuf,
    list: Vec<Folder>,
    ro: String,
    rw: String,
    root: String,
}

impl Rig {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let root = PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"));
        let make = |name: &str| {
            let p = root.join(name);
            fs::create_dir_all(&p).unwrap();
            p
        };
        let ro = make("kho chung - x/cong cu");
        let rw = make("kho chung - x/don");
        make("kho chung - x/cong cu/thu_vien");
        make("kho chung - x/don/1/ai");
        make("kho chung - x/cong cu/TeamsTool.Plugin/Core");
        fs::write(ro.join("kiem.py"), "").unwrap();
        let spell = |p: &PathBuf| p.to_string_lossy().replace('/', "\\");
        Self {
            data: make("data"),
            work: make("data/don/teams/x/7"),
            list: vec![
                Folder {
                    path: ro.clone(),
                    write: false,
                },
                Folder {
                    path: rw.clone(),
                    write: true,
                },
            ],
            ro: spell(&ro),
            rw: spell(&rw),
            root: spell(&root),
            _dir: dir,
        }
    }

    fn tool(&self, tool: &str, input: Value) -> Guard {
        let dirs = [self.work.clone()];
        check_order_with(tool, &input, &self.work, &dirs, &self.data, &self.list)
    }

    fn guard(&self, tool: &str, command: &str) -> Guard {
        self.tool(tool, json!({ "command": command }))
    }

    fn passes(&self, tool: &str, command: &str) {
        assert_eq!(self.guard(tool, command), Guard::Pass, "{tool}: {command}");
    }

    fn asks(&self, tool: &str, command: &str) {
        let got = self.guard(tool, command);
        assert!(matches!(got, Guard::Ask(_)), "{tool}: {command}: {got:?}");
    }

    fn denied(&self, tool: &str, command: &str) {
        let got = self.guard(tool, command);
        assert!(matches!(got, Guard::Deny(_)), "{tool}: {command}: {got:?}");
    }

    fn code(&self, code: &str) -> String {
        format!("python -I -X utf8 -c \"{code}\"")
    }
}

const TOOLS: [&str; 2] = ["Bash", "PowerShell"];

#[test]
fn g19_218_python_reads_and_writes_without_asking() {
    let r = Rig::new();
    let (ro, rw) = (&r.ro, &r.rw);
    for code in [
        format!("s=open(r'{ro}\\a.py',encoding='utf-8').read().split('\\n'); print(s[:3])"),
        format!("open(r'{ro}\\a.py','w').write('x')"),
        format!(
            "p=r'{rw}\\1\\ai'+chr(92); e='''x'''; print(e.replace(chr(10),' '), b'a'.decode())"
        ),
        "home=1; parent=2; a=[1]; a.remove(1); remove=a; print(f'{home}/{parent}')".to_owned(),
        format!("import glob; glob.glob(r'{rw}\\*.dxf'); 'a/b'.split('/'); '\\\\P'"),
    ] {
        for tool in TOOLS {
            r.passes(tool, &r.code(&code));
        }
    }
    let print = r.code(&format!("print(open(r'{rw}\\a',encoding='utf-8').read())"));
    r.passes("Bash", &format!("PYTHONIOENCODING=utf-8 {print} | head -5"));
    r.passes("Bash", &format!("cd \"{ro}\" && {print} 2>&1"));
    r.passes(
        "PowerShell",
        &format!("$env:PYTHONIOENCODING='utf-8'; {print} | Select-Object -First 3"),
    );
}

#[test]
fn g19_219_deleting_still_asks() {
    let r = Rig::new();
    let a = format!(r"r'{}\a'", r.rw);
    for code in [
        format!("import os; os.remove({a})"),
        format!("import os as o; o.unlink({a})"),
        format!("from os import remove; remove({a})"),
        format!("from os import *; remove({a})"),
        format!("import os; f=os.remove; f({a})"),
        format!("import shutil; shutil.rmtree({a})"),
        format!("from pathlib import Path; Path({a}).rmdir()"),
        format!("from send2trash import send2trash; send2trash({a})"),
        format!("import win32file; win32file.DeleteFile({a})"),
        format!("import os; getattr(os,'remove')({a})"),
        format!("__import__('os').remove({a})"),
        "exec('import os; os.remove(1)')".to_owned(),
        format!("print(f'{{os.remove({a})}}')"),
        "import subprocess; subprocess.run(['cmd','/c','del','a'])".to_owned(),
        "import os; os.system('rm -rf a')".to_owned(),
    ] {
        for tool in TOOLS {
            r.asks(tool, &r.code(&code));
        }
    }
    let rw = &r.rw;
    r.asks("Bash", &format!("rm \"{rw}\\a\""));
    r.asks("PowerShell", &format!("Remove-Item \"{rw}\\a\""));
}

#[test]
fn g19_220_a_path_outside_still_asks() {
    let r = Rig::new();
    let (root, rw) = (&r.root, &r.rw);
    for code in [
        format!("open(r'{root}\\other\\a','w')"),
        format!("open(r'{root}\\kho chung - x\\don cu\\a')"),
        format!("open(r'{rw}\\..\\..\\other\\a')"),
        "open(r'..\\..\\a','w')".to_owned(),
        "open('C:/Windows/a','w')".to_owned(),
        "open(r'\\\\server\\share\\a')".to_owned(),
        "open('/etc/passwd')".to_owned(),
        "import os; open(os.path.expanduser('~/a'),'w')".to_owned(),
        "import os; open(os.path.join(os.path.expanduser('x'),'.ssh','id'))".to_owned(),
        "s='see C:\\\\Windows\\\\a'; print(s)".to_owned(),
        format!("open(r'''{root}\\other\\a''')"),
        // The profile of the user, asked from the system.
        "from pathlib import Path; print(list(Path.home().iterdir()))".to_owned(),
        "from pathlib import Path; f=Path.home; print(f())".to_owned(),
        "import os; open(os.environ['USERPROFILE']+'/a')".to_owned(),
        "import os; open(os.getenv('AppData')+'/a')".to_owned(),
        "import os; open(os.path.expandvars('%LOCALAPPDATA%/a'))".to_owned(),
    ] {
        r.asks("Bash", &r.code(&code));
    }
    let outside = format!("{root}\\other\\a");
    r.asks("Bash", &format!("cat \"{outside}\""));
    r.asks("PowerShell", &format!("Set-Content \"{outside}\" x"));
    for tool in ["Read", "Write"] {
        let got = r.tool(tool, json!({ "file_path": outside }));
        assert!(matches!(got, Guard::Ask(_)), "{tool}: {got:?}");
    }
}

#[test]
fn g19_221_the_refusals_still_come_first() {
    let r = Rig::new();
    let (ro, rw) = (&r.ro, &r.rw);
    for code in [
        "import urllib.request".to_owned(),
        "import requests; requests.post('x')".to_owned(),
        "import teams_plugin".to_owned(),
        "import os; os.system('teams-plugin tool gui-tin')".to_owned(),
        "import os; os.system('ahw run x')".to_owned(),
        format!("import sys; sys.path.insert(0,r'{ro}\\teams-plugin')"),
        format!("open(r'{rw}\\outbox.json','w')"),
    ] {
        r.denied("Bash", &r.code(&code));
    }
    for command in [
        format!("& \"{ro}\\teams-plugin.exe\" tool gui-tin"),
        "ahw run x".to_owned(),
        "irm https://example.invalid -Method Post".to_owned(),
        "cli-anything-ohta-teams send".to_owned(),
    ] {
        r.denied("PowerShell", &command);
    }
    // A folder name is not the plugin, and a name in a text is not AHWorkflow.
    let read = r.code(&format!(
        "open(r'{ro}\\TeamsTool.Plugin\\Core\\a.cs'); open(r'{ro}\\ToolTeams\\plugin\\a')"
    ));
    let note = r.code("a='PO (AHW 24/12/2026): ok'; print(a)");
    for tool in TOOLS {
        r.passes(tool, &read);
        r.passes(tool, &note);
    }
}

#[test]
fn g19_222_reading_after_cd_into_a_given_folder_does_not_ask() {
    let r = Rig::new();
    let (ro, rw) = (&r.ro, &r.rw);
    for command in [
        format!("cd \"{ro}\" && cat SKILL.md"),
        format!("cd \"{ro}\" && ls; grep -n -i \"a\\|b\" SKILL.md | head -20"),
        format!("cd \"{ro}\" 2>/dev/null; wc -c a.md b.md; ls thu_vien | head -60"),
        format!("cd \"{ro}\" && grep -n \"be_x\\|\\\"canh\\\"\\|'canh'\" ve.py | head -30"),
        format!("ls \"{ro}\\thu_vien\\\"{{tam_be,tam_don}}"),
    ] {
        r.passes("Bash", &command);
    }
    for command in [
        format!(
            "Get-Content \"{rw}\\a.csv\" -Encoding oem | Select-Object -First 15 | ForEach-Object {{ $_ }}"
        ),
        format!("(Get-Content \"{rw}\\a.md\" | Measure-Object -Line).Lines"),
    ] {
        r.passes("PowerShell", &command);
    }
    r.asks("Bash", &format!("cd \"{}\" && ls", r.root));
}

#[test]
fn g19_223_writing_into_a_read_only_folder_by_shell_or_tool_still_asks() {
    let r = Rig::new();
    let ro = &r.ro;
    for command in [
        format!("cd \"{ro}\" && echo x > a"),
        format!("cd \"{ro}\" && cp b a"),
        format!("cd \"{ro}\" && touch a"),
        format!("cd \"{ro}\" && ls > a"),
        format!("cd \"{ro}\"; sed -i 's/a/b/' a.py"),
        format!("cd \"{ro}\"; rm a"),
        format!("cd \"{ro}\"; mkdir a"),
        format!("cd \"{ro}\"; ls | xargs touch"),
        format!("cd \"{ro}\"; cd sub; touch a"),
        format!("cd \"{ro}\"; (touch a)"),
        format!("echo x > \"{ro}\\a\""),
    ] {
        r.asks("Bash", &command);
    }
    for command in [
        format!("cd \"{ro}\"; Set-Content a x"),
        format!("Set-Content \"{ro}\\a\" x"),
        format!("Get-Content \"{ro}\\a\" | ForEach-Object {{ Remove-Item $_ }}"),
    ] {
        r.asks("PowerShell", &command);
    }
    for tool in ["Write", "Edit"] {
        let got = r.tool(tool, json!({ "file_path": format!("{ro}\\a") }));
        assert!(matches!(got, Guard::Ask(_)), "{tool}: {got:?}");
    }
}

#[test]
fn g19_224_editing_and_running_in_a_writable_folder_does_not_ask() {
    let r = Rig::new();
    let (ro, rw) = (&r.ro, &r.rw);
    let script = "'s|^A = 2 \\* math.pi \\* 7 / 360.0.*|A = 625.92  # (x)|'";
    r.passes(
        "Bash",
        &format!("cd \"{rw}\\1\\ai\" && sed -i {script} b.py && python -I -X utf8 b.py"),
    );
    // A sed that writes another file, runs a program, or edits a read only one.
    for command in [
        format!("cd \"{rw}\" && sed -i 's/a/b/w {ro}/x' b.py"),
        format!("cd \"{rw}\" && sed -i {script} \"{ro}\\b.py\""),
        format!("cd \"{rw}\" && sed -i '1e touch /etc/x' b.py"),
    ] {
        r.asks("Bash", &command);
    }
}

#[test]
fn g19_225_a_script_is_found_after_its_path_is_shortened() {
    let r = Rig::new();
    let (ro, rw) = (&r.ro, &r.rw);
    let script = format!("{ro}\\thu_vien\\..\\kiem.py");
    let code = r.code("print(1)");
    r.passes(
        "PowerShell",
        &format!("python -I \"{script}\" \"{rw}\\1\" 2>&1 | Select-Object -First 30; {code}"),
    );
    r.asks(
        "PowerShell",
        &format!("python -I \"{script}\" \"{ro}\\a\"; {code}"),
    );
}

#[test]
fn g19_226_a_here_string_written_to_a_writable_file_does_not_ask() {
    let r = Rig::new();
    let (ro, rw) = (&r.ro, &r.rw);
    let body = "@'\n# x (y) `z` C:\\other\n'@";
    r.passes(
        "PowerShell",
        &format!("Add-Content -Encoding utf8 \"{rw}\\a.md\" {body}"),
    );
    r.asks("PowerShell", &format!("Add-Content \"{ro}\\a.md\" {body}"));
    r.asks("Bash", "cat > /tmp/x.py <<'E'\nprint(1)\nE");
}

#[test]
fn g19_227_the_gaps_the_review_found_stay_closed() {
    let r = Rig::new();
    let (ro, rw, root) = (&r.ro, &r.rw, &r.root);
    let outside = root.replace('\\', "/");
    // `ls` judges each path it is given.
    for command in [
        format!("ls {rw}/1 C:/Windows/System32"),
        format!("ls \"{ro}\\thu_vien\" {outside}/other"),
        format!("ls {rw}/1 /c/Windows"),
        format!("ls {rw}/1 {outside}/data/assistant"),
    ] {
        r.asks("Bash", &command);
    }
    let file = format!(r"r'{ro}\kiem.py'");
    let to = format!(r"r'{rw}\kiem.py'");
    for code in [
        // Moving a file out of a read only folder removes it there.
        format!("import shutil; shutil.move({file}, {to})"),
        format!("import os; os.replace({file}, {to})"),
        format!("import os; os.rename({file}, {to})"),
        format!("from pathlib import Path; Path({file}).rename({to})"),
        format!("from pathlib import Path; Path({file}).replace({to})"),
        format!("from os import (\n    remove,\n)\nremove({file})"),
        format!("import os; o = os; o.remove({file})"),
        "open('/Windows','w')".to_owned(),
    ] {
        r.asks("Bash", &r.code(&code));
    }
    // A name `home` of the drawing, and a variable that is no folder, are no path.
    r.passes(
        "Bash",
        &r.code("import os; home=1; print(home, os.environ.get('LANG'))"),
    );
    // Inside the folders to write, moving stays free, and a name of a PDF is no path.
    r.passes(
        "Bash",
        &r.code(&format!(
            "import os; os.replace({to}, r'{rw}\\b'); k='/Type'"
        )),
    );
    for code in [
        "import os; getattr(os,'system')('ahw run x')",
        "import sys; sys.argv=['lamdon.py','--gui-chuoi-don','7']; import lamdon; lamdon.main()",
    ] {
        r.denied("Bash", &r.code(code));
    }
    r.asks(
        "PowerShell",
        &format!("Set-Content -Value x -Path @'\n{root}\\other\\a\n'@"),
    );
}
