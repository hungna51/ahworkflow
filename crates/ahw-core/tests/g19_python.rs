//! What lets an unattended order session finish (G19-191 to G19-201): a Python that runs, a
//! work card that does not wait for ever, and a few more commands that only read. Claude Code
//! is a fake; nothing leaves the machine.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::confirm::{Confirmer, Decision, ORDER_WORK_WAIT};
use ahw_core::assistant::session::SessionEvent as E;
use ahw_core::claude::guard::{Folder, Guard, check_order_python, check_order_with};
use ahw_core::claude::{Cli, Engine, Mode, OrderSession, Pipe, python};
use serde_json::{Value, json};

use crate::agent_rig;
use crate::fake_model;
use crate::tool_rig;
use agent_rig::{Chat, chat};
use fake_model::FakeModel;
use tool_rig::rig;

static NO: AtomicBool = AtomicBool::new(false);

/// An empty file standing for a program, in a new folder `name` of `root`.
fn program(root: &Path, name: &str, file: &str) -> PathBuf {
    let dir = root.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(file);
    std::fs::write(&path, "").unwrap();
    path
}

fn path_of(entries: &[&Path]) -> std::ffi::OsString {
    std::env::join_paths(entries).unwrap()
}

#[test]
fn g19_191_the_first_python_of_path_that_runs_is_taken() {
    let root = tempfile::tempdir().unwrap();
    // A stub of the Store: found on PATH, but it does not run.
    let stub = program(root.path(), "stub", "python.exe");
    let launcher = program(root.path(), "launcher", "py.exe");
    let real = program(root.path(), "real", "python.exe");
    let third = program(root.path(), "third", "python3.exe");
    let asked = Mutex::new(Vec::new());
    let probe = |exe: &Path| {
        asked.lock().unwrap().push(exe.to_owned());
        (exe == launcher).then(|| real.clone())
    };
    let path = path_of(&[
        stub.parent().unwrap(),
        launcher.parent().unwrap(),
        third.parent().unwrap(),
    ]);
    assert_eq!(python::find(&path, &[], &probe), Some(real.clone()));
    assert_eq!(*asked.lock().unwrap(), [stub, launcher]);
    assert_eq!(python::find(&path, &[], &|_| None), None);
}

#[test]
fn g19_192_no_python_of_a_folder_the_session_writes_is_run_or_taken() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    let tools = root.path().join("tools");
    let planted = program(&data, "order", "python.exe");
    let in_tools = program(&tools, "venv", "python.exe");
    let outside = program(root.path(), "outside", "py.exe");
    let asked = Mutex::new(Vec::new());
    let probe = |exe: &Path| {
        asked.lock().unwrap().push(exe.to_owned());
        // The launcher hands over to an interpreter the session could have written.
        Some(in_tools.clone())
    };
    let path = path_of(&[
        Path::new(""),
        Path::new("."),
        Path::new("relative"),
        planted.parent().unwrap(),
        in_tools.parent().unwrap(),
        outside.parent().unwrap(),
    ]);
    let got = python::find(&path, &[data, tools], &probe);
    assert_eq!(got, None);
    assert_eq!(*asked.lock().unwrap(), [outside]);
}

#[test]
fn g19_193_a_file_that_is_no_python_does_not_count() {
    let root = tempfile::tempdir().unwrap();
    let broken = program(root.path(), "broken", "python.exe");
    let started = Instant::now();
    assert_eq!(python::probe(&broken, Duration::from_secs(5)), None);
    assert!(started.elapsed() < Duration::from_secs(20));
}

/// A guard call of an order session with a read only and a read and write folder.
struct Order {
    root: tempfile::TempDir,
    folders: Vec<Folder>,
}

impl Order {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        for dir in ["don", "data", "skill", "tool"] {
            std::fs::create_dir_all(root.path().join(dir)).unwrap();
        }
        std::fs::write(root.path().join("skill/ve.py"), "").unwrap();
        let folders = vec![
            Folder {
                path: root.path().join("skill"),
                write: false,
            },
            Folder {
                path: root.path().join("tool"),
                write: true,
            },
        ];
        Self { root, folders }
    }

    fn at(&self, name: &str) -> String {
        (self.root.path().join(name))
            .to_string_lossy()
            .replace('\\', "/")
    }

    fn guard(&self, tool: &str, command: &str, python: Option<&Path>) -> Guard {
        let dirs = [self.root.path().join("don")];
        check_order_python(
            tool,
            &json!({ "command": command }),
            &dirs[0],
            &dirs,
            &self.root.path().join("data"),
            &self.folders,
            python,
        )
    }
}

/// The interpreter a probe found, in a folder with a space, outside every folder.
fn found() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let exe = program(dir.path(), "Python 3", "python.exe");
    (dir, exe)
}

#[cfg(windows)]
#[test]
fn g19_194_the_found_python_by_its_full_path_is_judged_as_python() {
    let order = Order::new();
    let (_keep, exe) = found();
    let back = exe.to_string_lossy().into_owned();
    let forward = back.replace('\\', "/");
    let script = order.at("skill/ve.py");
    let out = order.at("don/a.dxf");
    for args in [
        "x.py".to_owned(),
        format!("-I \"{script}\" -o \"{out}\""),
        "-c \"print(1)\"".to_owned(),
        "-m json.tool x.json".to_owned(),
        "--version".to_owned(),
        "x_teams.py send 1".to_owned(),
        "x_teams.py send 1 --thu".to_owned(),
        "gui.py --gui-chuoi-don".to_owned(),
        "gui.py --gui-chuoi-don --thu".to_owned(),
        "gui.py --nhan-don --dry-run".to_owned(),
        "tool.py gui-tin x".to_owned(),
        "-c \"import smtplib\"".to_owned(),
        "-c \"import requests\"".to_owned(),
        "-m x_teams chat send hi".to_owned(),
    ] {
        for (tool, call) in [
            ("PowerShell", format!("& \"{back}\" {args}")),
            ("PowerShell", format!("& '{forward}' {args}")),
            (
                "PowerShell",
                format!("cd \"{}\"; & \"{back}\" {args}", order.at("don")),
            ),
            ("Bash", format!("\"{forward}\" {args}")),
            ("Bash", format!("echo a && \"{forward}\" {args}")),
        ] {
            let plain = call
                .replace(&format!("& \"{back}\""), "python")
                .replace(&format!("& '{forward}'"), "python")
                .replace(&format!("\"{forward}\""), "python");
            assert_eq!(
                order.guard(tool, &call, Some(&exe)),
                order.guard(tool, &plain, Some(&exe)),
                "{tool}: {call}"
            );
        }
    }
    // And it is plain `python` that is judged: these are not all the same answer.
    let run = |args: &str| order.guard("PowerShell", &format!("& \"{back}\" {args}"), Some(&exe));
    assert_eq!(run(&format!("-I \"{script}\"")), Guard::Pass);
    assert!(matches!(run("gui.py --gui-chuoi-don"), Guard::Deny(_)));
}

#[cfg(windows)]
#[test]
fn g19_195_another_path_to_python_and_the_path_as_a_target_still_ask() {
    let order = Order::new();
    let (keep, exe) = found();
    let back = exe.to_string_lossy().into_owned();
    let forward = back.replace('\\', "/");
    let other = program(keep.path(), "Other", "python.exe")
        .to_string_lossy()
        .into_owned();
    let asks = |tool: &str, call: &str| {
        let got = order.guard(tool, call, Some(&exe));
        assert!(matches!(got, Guard::Ask(_)), "{tool}: {call}: {got:?}");
    };
    asks("PowerShell", &format!("& \"{other}\" x.py"));
    asks("Bash", &format!("\"{}\" x.py", other.replace('\\', "/")));
    // The program is what runs, not what is written to, removed or passed on.
    asks("PowerShell", &format!("Copy-Item a.exe \"{back}\""));
    asks("PowerShell", &format!("Copy-Item a.exe `\n \"{back}\""));
    asks(
        "PowerShell",
        &format!("Set-Content -Path a,\n{back} -Value x"),
    );
    asks("PowerShell", &format!("& \"{back}\"x x.py"));
    asks("Bash", &format!("cp a.exe \\\n\"{forward}\""));
    asks("Bash", &format!("rm \"{forward}\""));
    asks("Bash", &format!("echo \"a; {forward}\" > \"{forward}\""));
    // Without a probe nothing changes.
    let got = order.guard("Bash", &format!("\"{forward}\" x.py"), None);
    assert!(matches!(got, Guard::Ask(_)), "{got:?}");
}

#[test]
fn g19_197_commands_that_only_look_a_program_up_do_not_ask() {
    let order = Order::new();
    let dirs = [order.root.path().join("don")];
    let guard = |tool: &str, command: &str| {
        check_order_with(
            tool,
            &json!({ "command": command }),
            &dirs[0],
            &dirs,
            &order.root.path().join("data"),
            &order.folders,
        )
    };
    // Each beside a read of the read only folder, so that the whole line must be read only.
    let read = format!("ls \"{}\"", order.at("skill"));
    let skill = order.at("skill");
    for command in [
        "where python".to_owned(),
        "where.exe python py".to_owned(),
        format!("where /r \"{skill}\" ve.py"),
        "command -v python".to_owned(),
        "py -0p".to_owned(),
        "python --version".to_owned(),
    ] {
        for tool in ["Bash", "PowerShell"] {
            if tool == "PowerShell" && command.starts_with("command") {
                continue;
            }
            let line = format!("{command}; {read}");
            assert_eq!(guard(tool, &line), Guard::Pass, "{tool}: {line}");
        }
    }
    assert_eq!(guard("Bash", &format!("which python; {read}")), Guard::Pass);
    let line = format!("Get-Command python; {read}");
    assert_eq!(guard("PowerShell", &line), Guard::Pass);
    // Not these forms: they run something, or look outside.
    for command in [
        "command python".to_owned(),
        "command -p python".to_owned(),
        "py -0p x.py".to_owned(),
        "py x.py".to_owned(),
        "python --version x.py".to_owned(),
        "python x.py".to_owned(),
        format!("where /r \"{}\" x", order.at("data")),
        format!("where /r \"{}\" x", order.at("away")),
        "which -a ../x".to_owned(),
    ] {
        let line = format!("{command}; {read}");
        let got = guard("Bash", &line);
        assert!(matches!(got, Guard::Ask(_)), "{line}: {got:?}");
    }
}

struct FakeCli {
    requests: Vec<Value>,
    seen: Arc<Mutex<Seen>>,
}

#[derive(Default)]
struct Seen {
    args: Vec<Vec<String>>,
    env: Vec<(String, String)>,
    lines: Vec<Value>,
}

struct FakePipe {
    requests: Vec<Value>,
    seen: Arc<Mutex<Seen>>,
    out: VecDeque<String>,
}

impl Cli for FakeCli {
    fn open(&self, args: &[String], _: &Path) -> Result<Box<dyn Pipe>, String> {
        self.seen.lock().unwrap().args.push(args.to_vec());
        Ok(Box::new(FakePipe {
            requests: self.requests.clone(),
            seen: Arc::clone(&self.seen),
            out: VecDeque::new(),
        }))
    }

    fn open_with_env(
        &self,
        args: &[String],
        cwd: &Path,
        env: &[(String, String)],
    ) -> Result<Box<dyn Pipe>, String> {
        self.seen.lock().unwrap().env = env.to_vec();
        self.open(args, cwd)
    }
}

impl Pipe for FakePipe {
    fn send(&mut self, line: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        self.seen.lock().unwrap().lines.push(v.clone());
        if v["request"]["subtype"] == "initialize" {
            self.out.push_back(
                json!({"type": "control_response", "response":
                    {"subtype": "success", "request_id": "init", "response": {}}})
                .to_string(),
            );
        }
        if v["type"] == "user" {
            self.out.extend(self.requests.iter().map(Value::to_string));
            self.out.push_back(
                json!({"type": "result", "is_error": false, "session_id": "s", "result": "ok"})
                    .to_string(),
            );
        }
        Ok(())
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        let line = self.out.pop_front();
        if line.is_none() {
            std::thread::sleep(wait.min(Duration::from_millis(10)));
        }
        Ok(line)
    }
}

/// One turn: what Claude Code was started with and told, and the chat.
struct Turn {
    seen: Seen,
    events: Vec<E>,
}

impl Turn {
    /// What the app answered to request `id`.
    fn answer(&self, id: &str) -> Value {
        (self.seen.lines.iter())
            .find(|v| v["response"]["request_id"] == id)
            .map(|v| v["response"]["response"].clone())
            .unwrap_or_else(|| panic!("no answer to {id}: {:?}", self.seen.lines))
    }

    fn system(&self) -> String {
        let args = &self.seen.args[0];
        let at = args
            .iter()
            .position(|a| a == "--append-system-prompt")
            .unwrap();
        args[at + 1].clone()
    }

    fn states(&self) -> Vec<String> {
        (self.events.iter())
            .filter_map(|e| match e {
                E::Confirm { state, .. } => Some(state.clone()),
                _ => None,
            })
            .collect()
    }
}

struct Setup {
    order: bool,
    requests: Vec<Value>,
    python: Option<Option<PathBuf>>,
    work_wait: Duration,
    confirmer: Arc<Confirmer>,
}

impl Setup {
    fn new(requests: Vec<Value>) -> Self {
        Self {
            order: true,
            requests,
            python: None,
            work_wait: Duration::from_millis(200),
            confirmer: Arc::new(Confirmer::default()),
        }
    }

    fn run(self) -> Turn {
        let r = rig();
        let folder = tempfile::tempdir().unwrap();
        let model = FakeModel::from_value(json!({"steps": [{"text": "unused"}]}));
        let Chat { agent, log } = chat(&r, &model, 100_000, AssistantSettings::default());
        let seen: Arc<Mutex<Seen>> = Arc::default();
        let mut agent = agent
            .with_confirmer(self.confirmer)
            .with_questions()
            .with_work_wait(self.work_wait)
            .with_claude(Engine {
                cli: Arc::new(FakeCli {
                    requests: self.requests,
                    seen: Arc::clone(&seen),
                }),
                model: None,
                effort: None,
                mode: Mode::Auto,
                dirs: vec![folder.path().to_owned()],
            });
        if self.order {
            agent = agent.with_order(OrderSession {
                env: vec![("AHW_X".into(), "1".into())],
                tools: Vec::new(),
                call: Arc::new(|_, _| Ok(json!({}))),
            });
        }
        if let Some(python) = self.python {
            agent = agent.with_python(python);
        }
        agent.run_turn("làm đơn", None, &NO).unwrap();
        let events = log.events().unwrap().into_iter().map(|l| l.event).collect();
        let seen = std::mem::take(&mut *seen.lock().unwrap());
        Turn { seen, events }
    }
}

fn ask_permission(id: &str, command: &str) -> Value {
    json!({"type": "control_request", "request_id": id, "request": {
        "subtype": "can_use_tool", "tool_name": "Bash", "tool_use_id": id,
        "input": {"command": command}}})
}

#[test]
fn g19_196_the_session_runs_the_python_that_was_found() {
    let (_keep, exe) = found();
    let dir = exe.parent().unwrap().to_string_lossy().into_owned();
    let mut setup = Setup::new(vec![ask_permission("p1", "rm a")]);
    setup.python = Some(Some(exe.clone()));
    let turn = setup.run();
    let env = &turn.seen.env;
    assert!(env.contains(&("AHW_X".into(), "1".into())), "{env:?}");
    let path = &env.iter().find(|(k, _)| k == "PATH").unwrap().1;
    let first = std::env::split_paths(path).next().unwrap();
    assert_eq!(first, exe.parent().unwrap(), "{path}");
    let ours = std::env::var_os("PATH").unwrap();
    assert!(path.len() > ours.len(), "the rest of PATH stays: {path}");
    let system = turn.system();
    assert!(system.contains("python -I"), "{system}");
    assert!(system.contains(&dir), "{system}");
    assert!(!system.contains('\n'), "{system}");

    let mut none = Setup::new(vec![]);
    none.python = Some(None);
    let turn = none.run();
    assert!(!turn.seen.env.iter().any(|(k, _)| k == "PATH"));
    let system = turn.system();
    assert!(system.contains("không có Python chạy được"), "{system}");
    assert!(!system.contains("python -I"), "{system}");
}

#[test]
fn g19_198_a_work_card_nobody_answers_is_refused_and_says_why() {
    let turn = Setup::new(vec![
        ask_permission("p1", "rm a"),
        // The tool itself asks for this one: the guard has nothing to say.
        ask_permission("p2", "make"),
    ])
    .run();
    let first = turn.answer("p1");
    assert_eq!(first["behavior"], "deny", "{first}");
    let said = first["message"].as_str().unwrap();
    for part in [
        "Lệnh xóa",
        "tự từ chối",
        "thư mục đang làm",
        "python -I",
        "Read",
        "Write",
        "không gọi lại",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    let second = turn.answer("p2");
    assert_eq!(second["behavior"], "deny");
    assert!(second["message"].as_str().unwrap().contains("tự từ chối"));
    assert_eq!(turn.states(), ["asked", "timeout", "asked", "timeout"]);
}

/// Presses `decision` on the card `id` as soon as it shows.
fn press(confirmer: &Arc<Confirmer>, id: &'static str, after: Duration, decision: Decision) {
    let confirmer = Arc::clone(confirmer);
    std::thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(20);
        while confirmer.pending().is_empty() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(after);
        confirmer.decide(id, decision);
    });
}

#[test]
fn g19_199_a_refusal_of_a_person_carries_the_reason_of_the_guard() {
    let mut setup = Setup::new(vec![ask_permission("p1", "rm a")]);
    setup.work_wait = ORDER_WORK_WAIT;
    press(&setup.confirmer, "p1", Duration::ZERO, Decision::Deny);
    let turn = setup.run();
    let said = turn.answer("p1")["message"].as_str().unwrap().to_owned();
    assert!(said.contains("người dùng không cho phép"), "{said}");
    assert!(said.contains("Lệnh xóa"), "{said}");
    assert!(!said.contains("tự từ chối"), "{said}");
    assert_eq!(turn.states(), ["asked", "denied"]);
}

#[test]
fn g19_200_the_main_panel_waits_and_refuses_as_before() {
    let mut late = Setup::new(vec![ask_permission("p1", "rm a")]);
    late.order = false;
    let wait = Duration::from_millis(600);
    press(
        &late.confirmer,
        "p1",
        wait,
        Decision::Allow { secret: None },
    );
    let turn = late.run();
    assert_eq!(turn.answer("p1")["behavior"], "allow");

    let mut no = Setup::new(vec![ask_permission("p1", "rm a")]);
    no.order = false;
    press(&no.confirmer, "p1", Duration::ZERO, Decision::Deny);
    let turn = no.run();
    assert_eq!(turn.answer("p1")["message"], "người dùng không cho phép");
}

#[test]
fn g19_201_a_work_card_of_an_order_waits_three_minutes() {
    assert_eq!(ORDER_WORK_WAIT, Duration::from_secs(3 * 60));
}

#[test]
fn g19_205_a_where_with_other_switches_is_judged_as_before() {
    let order = Order::new();
    let dirs = [order.root.path().join("don")];
    let command = "where /q python";
    let got = check_order_with(
        "PowerShell",
        &json!({ "command": command }),
        &dirs[0],
        &dirs,
        &order.root.path().join("data"),
        &order.folders,
    );
    assert_eq!(got, Guard::Pass, "{command}");
}

#[test]
fn g19_206_an_empty_folder_in_the_list_keeps_nothing_out() {
    let root = tempfile::tempdir().unwrap();
    let real = program(root.path(), "real", "python.exe");
    let path = path_of(&[real.parent().unwrap()]);
    let found = python::find(&path, &[PathBuf::new()], &|_| Some(real.clone()));
    assert_eq!(found, Some(real));
}

#[test]
fn g19_209_an_order_session_is_told_to_write_paths_in_the_command() {
    let (_keep, exe) = found();
    let mut setup = Setup::new(vec![ask_permission("p1", "rm a")]);
    setup.python = Some(Some(exe));
    let turn = setup.run();
    let system = turn.system();
    for part in ["đường dẫn đầy đủ", "$p", "python -I"] {
        assert!(system.contains(part), "{part}: {system}");
    }
    assert!(!system.contains('\n'), "{system}");
    let answer = turn.answer("p1");
    let said = answer["message"].as_str().unwrap();
    assert!(said.contains("không dùng biến"), "{said}");
}

#[test]
fn g19_234_the_session_is_told_how_to_send_a_question() {
    let told = Setup::new(vec![]).run().system();
    assert!(told.contains("mcp__ahw__gui_cau_hoi"), "{told}");
}

#[test]
fn g32_06_the_session_is_told_when_to_say_that_it_cannot() {
    let told = Setup::new(vec![]).run().system();
    for part in [
        "mcp__ahw__bao_khong_lam_duoc",
        "thiếu tệp cần để làm",
        "hết hạn mức",
    ] {
        assert!(told.contains(part), "{part}: {told}");
    }
}
