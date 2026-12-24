//! Fewer permission cards in an order session (G19-210 to G19-215): code after `python -c` and
//! variables set in the command are judged by the paths they really name, and each statement of
//! a command by its own rules. Everything that asked for a reason other than a cut path still
//! asks.

use std::fs;
use std::path::PathBuf;

use ahw_core::claude::guard::{Folder, Guard, check_order_with};
use serde_json::json;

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
        make("kho chung - x/don/1/ai");
        make("kho chung - x/don cu");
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

    fn guard(&self, tool: &str, command: &str) -> Guard {
        let dirs = [self.work.clone()];
        let input = json!({ "command": command });
        check_order_with(tool, &input, &self.work, &dirs, &self.data, &self.list)
    }

    fn passes(&self, tool: &str, command: &str) {
        assert_eq!(self.guard(tool, command), Guard::Pass, "{tool}: {command}");
    }

    fn asks(&self, tool: &str, command: &str) {
        let got = self.guard(tool, command);
        assert!(matches!(got, Guard::Ask(_)), "{tool}: {command}: {got:?}");
    }
}

/// A path as this shell is usually given it.
fn posix(path: &str) -> String {
    let p = path.replace('\\', "/");
    match p.as_bytes().get(1) {
        Some(b':') => format!("/{}{}", p[..1].to_lowercase(), &p[2..]),
        _ => p,
    }
}

const TOOLS: [&str; 2] = ["Bash", "PowerShell"];

#[test]
fn g19_210_code_after_c_names_paths_with_spaces() {
    let r = Rig::new();
    let file = format!(r"{}\1\ai\chi_tiet.json", r.rw);
    for path in [
        file.clone(),
        file.replace('\\', "/"),
        file.replace('\\', r"\\"),
    ] {
        let code = format!(
            "\nimport json\nd=json.load(open(r'{path}',encoding='utf-8'))\n\
             for k in ['a','b']:\n    print(k, json.dumps(d[k])[:800])\n"
        );
        for tool in TOOLS {
            r.passes(tool, &format!("python -I -X utf8 -c \"{code}\""));
        }
    }
    let code = format!("import fitz; d=fitz.open(r'{file}'); print(len(d), 10/2, '\\n')");
    r.passes("Bash", &format!("python -I -c \"{code}\" 2>&1 | head -80"));
    r.passes(
        "Bash",
        &format!(
            "ls \"{}\\1\\ai\" | head -50; python -I -X utf8 -c \"print(open(r'{file}').read())\"",
            r.rw
        ),
    );
}

#[test]
fn g19_211_each_statement_is_judged_by_its_own_rules() {
    let r = Rig::new();
    let ai = format!(r"{}\1\ai", r.rw);
    r.passes(
        "Bash",
        &format!(
            "cd \"{}\"; python -I -c \"d=open('goc/1.pdf'); n=['%d.png'%(i+1) for i in range(3)]\"; \
             ls; for i in 1 2 3; do head -c 1500 t_$i.txt; done",
            posix(&ai)
        ),
    );
    r.passes(
        "Bash",
        &format!(
            "grep -i \"SUS304\" \"{ro}/data/catalog.csv\" | head -12; python -I -c \"print(1)\"; \
             grep -o '\"M\": \"[^\"]*\"\\|\"Z\": \"[^\"]*\"' \"{rw}/2/ai/chi_tiet.json\" 2>/dev/null \
             | sort | uniq -c",
            ro = r.ro.replace('\\', "/"),
            rw = r.rw.replace('\\', "/"),
        ),
    );
}

#[test]
fn g19_212_a_variable_set_once_to_a_path_is_read_as_that_path() {
    let r = Rig::new();
    let ai = format!(r"{}\1\ai", r.rw);
    r.passes(
        "PowerShell",
        &format!("$b=\"{ai}\"; python -I \"$b\\_crop.py\" $b 7 0.55 200 a.png"),
    );
    let ai = ai.replace('\\', "/");
    r.passes(
        "Bash",
        &format!("b=\"{ai}\"; python -I \"$b/_crop.py\" \"$b\" 7"),
    );
    let ro = &r.ro;
    let out = format!(r"{}\other", r.root);
    for command in [
        format!("$b=\"{ro}\"; python -I \"$b\\_crop.py\" $b"),
        format!("$b=\"{out}\"; python -I x.py $b"),
        // Set twice, by another command, or to something that is not a plain path.
        format!("$b=\"{ai}\"; $b=\"{out}\"; python -I x.py $b"),
        format!("$b=\"{ai}\"; Set-Variable b C:\\x; python -I x.py $b"),
        format!("$b=\"{ai}\" + \"\\..\\..\"; python -I x.py $b"),
        "$b=(Get-Item .).Parent; python -I x.py $b\\a".to_owned(),
        format!("python -I x.py $b; $b=\"{ai}\""),
        format!("$b=\"{ai}\"; python -I x.py $c\\a"),
    ] {
        r.asks("PowerShell", &command);
    }
    // Bash splits an unquoted value at its spaces.
    r.asks("Bash", &format!("b=\"{ai}\"; touch $b"));
}

#[test]
fn g19_213_code_that_may_reach_outside_still_asks() {
    let r = Rig::new();
    let (rw, ro, root) = (&r.rw, &r.ro, &r.root);
    let ok = format!(r"{rw}\a.txt");
    for code in [
        format!("open(r'{ro}\\a.txt').read()"),
        format!("open(r'{root}\\other\\a.txt','w')"),
        // A folder that only starts with the name of a chosen one.
        format!("open(r'{rw} cu\\a.txt','w')"),
        format!("open(r'{ok}'); open(r'C:\\Windows\\a','w')"),
        format!("open(r'{rw}' + r'\\..\\..\\a','w')"),
        format!("open(r'{rw}' + '/../a','w')"),
        format!("import os; open(os.path.join(r'{rw}', '..', '..', 'a'),'w')"),
        format!("import os; open(os.path.join(r'{ok}', r'C:\\Windows\\a'),'w')"),
        format!("import os; open(os.path.dirname(r'{rw}')+'x','w')"),
        format!("from pathlib import Path; open(Path(r'{rw}').parent/'a','w')"),
        format!("open(r'{ok}'[:3]+'Windows/a','w')"),
        format!("open(r'{ok}'.replace('don','x'),'w')"),
        format!("p=r'{ok}'; open('C:' '/a','w')"),
        format!("open('''{ok}''','w'); open(r'{ok}')"),
        format!("open(r'{ok}'); open('C:\\x57indows\\x5ca','w')"),
        format!("open(r'{ok}'); open('\\u002fa','w')"),
        format!("open(r'{ok}'); open(chr(67)+':/a','w')"),
        format!("import os; open(os.environ['TEMP']+'a','w'); open(r'{ok}')"),
        format!("import os; open(os.path.expanduser('~'),'w'); open(r'{ok}')"),
        format!("x='{ok}'; open(f'{{x}}/../../a','w')"),
        format!("open(r'{rw}\\..\\..\\a','w')"),
        // Deleting and running other programs.
        format!("import os; os.remove(r'{ok}')"),
        format!("import shutil; shutil.rmtree(r'{rw}\\1')"),
        format!("import os; os.system('x'); open(r'{ok}')"),
        format!("import subprocess; subprocess.run(['x', r'{ok}'])"),
        format!("exec(open(r'{ok}').read())"),
    ] {
        r.asks("Bash", &format!("python -I -c \"{code}\""));
    }
}

#[test]
fn g19_214_the_other_rules_still_speak() {
    let r = Rig::new();
    let (rw, ro) = (&r.rw, &r.ro);
    let ok = format!("python -I -c \"open(r'{rw}\\a')\"");
    for command in [
        format!("{ok}; rm \"{rw}\\a\""),
        format!("{ok}; echo x > \"{ro}\\a\""),
        format!("{ok}; touch \"{}/other/a\"", r.root),
        format!("cd \"{ro}\"; python -I -c \"open('a','w')\""),
        format!("for f in \"{ro}\"/*; do touch \"$f\"; done"),
        format!("ls \"{ro}\" |\nxargs touch"),
    ] {
        r.asks("Bash", &command);
    }
    let denied = r.guard(
        "PowerShell",
        &format!("$b=\"{rw}\"; {ok}; teams-plugin tool gui-tin $b"),
    );
    assert!(matches!(denied, Guard::Deny(_)), "{denied:?}");
}

#[test]
fn g19_215_a_teams_program_of_a_read_only_folder_may_work_on_this_machine() {
    let r = Rig::new();
    let bin = format!(r"{}\_apps\bin", r.ro);
    fs::create_dir_all(&bin).unwrap();
    let cli = format!(r"{bin}\cli-anything-ohta-teams.exe");
    let other = format!(r"{bin}\other.exe");
    fs::write(&cli, "").unwrap();
    fs::write(&other, "").unwrap();
    let (rw, ro) = (&r.rw, &r.ro);
    let job = format!(r"{rw}\1\job");
    for command in [
        format!("\"{cli}\" lamdon redraw \"{job}\""),
        format!("\"{cli}\" lamdon render \"{job}\" 2>&1"),
    ] {
        r.passes("Bash", &format!("{command} | head -20"));
        r.passes(
            "PowerShell",
            &format!("& {command} | Select-Object -First 20"),
        );
        r.passes("Bash", &format!("{command}; python -I -c \"print(1)\""));
    }
    for command in [
        // Another program of that folder, and a path that is not one to write.
        format!("\"{other}\" lamdon redraw \"{job}\""),
        format!("\"{cli}\" lamdon redraw \"{ro}\\a\""),
        format!("\"{cli}\" lamdon redraw \"{}\\other\\a\"", r.root),
        format!("\"{cli}\" lamdon redraw \"{job}\" --out={ro}\\a"),
        format!("\"{cli}\" lamdon redraw \"{job}\"; \"{other}\""),
        format!("\"{cli}\" lamdon redraw \"{job}\" > \"{ro}\\a\""),
        // A program the session could have written itself is judged as any other.
        format!("\"{rw} cu\\cli-anything-ohta-teams.exe\" lamdon redraw \"{job}\""),
    ] {
        r.asks("Bash", &command);
        r.asks("PowerShell", &format!("& {command}"));
    }
    // What the rules of an order session refuse stays refused.
    let send = format!("& \"{cli}\" lamdon send-done \"{job}\"");
    let got = r.guard("PowerShell", &send);
    assert!(matches!(got, Guard::Deny(_)), "{got:?}");
}

#[test]
fn g19_216_code_does_not_reach_a_read_only_folder_under_a_writable_one() {
    let mut r = Rig::new();
    let under = format!(r"{}\mau", r.rw);
    fs::create_dir_all(&under).unwrap();
    r.list.push(Folder {
        path: PathBuf::from(&under),
        write: false,
    });
    let rw = &r.rw;
    for code in [
        format!("import os; open(os.path.join(r'{rw}','mau','a'),'w')"),
        format!("import shutil; shutil.copytree('src', r'{rw}', dirs_exist_ok=True)"),
        format!("from pathlib import Path; (Path(r'{rw}')/'mau'/'a').write_text('x')"),
        format!("import zipfile; zipfile.ZipFile('a.zip').extractall(r'{rw}')"),
    ] {
        r.asks("Bash", &format!("python -I -c \"{code}\""));
    }
    r.passes(
        "Bash",
        &format!("python -I -c \"open(r'{rw}\\1\\ai\\a','w')\""),
    );
}

#[test]
fn g19_217_other_ways_to_delete_or_leave_the_folder_still_ask() {
    let r = Rig::new();
    let rw = &r.rw;
    let a = format!(r"{rw}\a.txt");
    for code in [
        format!("import asyncio; asyncio.create_subprocess_shell('del a'); open(r'{a}')"),
        format!("import os; os.execv('x', ['x']); open(r'{a}')"),
        format!("from send2trash import send2trash; send2trash(r'{a}')"),
        format!("import win32file; win32file.DeleteFile(r'{a}')"),
        format!("from pathlib import Path; Path(r'{a}').replace(r'{rw}\\b.txt')"),
        format!(
            "import tempfile,os; open(os.path.join(tempfile.gettempdir(),'a'),'w'); open(r'{a}')"
        ),
        format!("import os; open(os.path.join(os.path.split(r'{rw}')[0],'a'),'w')"),
        format!(
            "from pathlib import Path; Path(r'{rw}').with_name('cong cu').joinpath('a').write_text('x')"
        ),
        format!("open(r'{a}','r+').truncate(0)"),
    ] {
        r.asks("Bash", &format!("python -I -c \"{code}\""));
    }
}
