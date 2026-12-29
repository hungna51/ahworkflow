//! Process blocks (plan.md section 5): the `process` runner, which speaks
//! the plugin protocol to a child process, and the `plugin.toml` loader,
//! which registers each declared block type with that same runner.

use std::ffi::OsStr;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::ai::tool::ToolDef;
use crate::context::{Context, Registration};
use crate::plugin_settings::{PluginEnv, ProcessEnv};
use crate::registry::{self, BlockType, DuplicateKind, Port, RunInput};

/// Default `timeout_s` of a process block (spec A5: 10 minutes).
pub const DEFAULT_TIMEOUT_S: u64 = 600;

/// Process blocks running now: their workspace and the flag that kills them.
static LIVE: Mutex<Vec<(PathBuf, Arc<AtomicBool>)>> = Mutex::new(Vec::new());

/// Takes its entry out of `LIVE` when the process block ends.
pub(crate) struct Live(Arc<AtomicBool>);

impl Live {
    pub(crate) fn register(workspace: &Path) -> Self {
        let kill = Arc::new(AtomicBool::new(false));
        let mut live = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
        live.push((workspace.to_owned(), Arc::clone(&kill)));
        Self(kill)
    }

    /// Whether [`kill_under`] was called for this workspace.
    pub(crate) fn killed(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let mut live = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
        live.retain(|(_, kill)| !Arc::ptr_eq(kill, &self.0));
    }
}

/// Kills every process block now running under `dir` (a workflow folder); each
/// ends with an error. A block that starts afterwards is not touched, so call
/// again until the blocks are gone.
pub fn kill_under(dir: &Path) {
    let live = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
    for (workspace, kill) in live.iter() {
        if workspace.starts_with(dir) {
            kill.store(true, Ordering::Relaxed);
        }
    }
}

/// Runs `config.command` in the job workspace: `{ "job", "inputs" }` on
/// stdin, `{ "outputs" }` expected on stdout. A non-zero exit, a reply that
/// is not that json, or running past `config.timeout_s` is a block error,
/// and the error carries the child's stderr.
pub fn run_process(input: &RunInput) -> Result<Map<String, Value>, String> {
    run_process_with(input, &ProcessEnv::default())
}

/// [`run_process`] with a plugin's settings in the child's environment; each secret of
/// `settings` reads `***` in the streams, so in the logs, the outputs and the error.
pub(crate) fn run_process_with(
    input: &RunInput,
    settings: &ProcessEnv,
) -> Result<Map<String, Value>, String> {
    run_process_keys(input, settings, &[], false)
}

/// [`run_process_with`] for a plugin block that declares config: the values of `keys`
/// go to the child as `config`, beside `job` and `inputs` (G7 item 37). No key
/// declared: the request is what it always was.
fn run_process_keys(
    input: &RunInput,
    settings: &ProcessEnv,
    keys: &[String],
    may_wait: bool,
) -> Result<Map<String, Value>, String> {
    let command: Vec<&str> = match input.config.get("command") {
        Some(Value::String(s)) => vec![s.as_str()],
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    };
    if command.is_empty() {
        return Err("process needs a `command` config (string or array of strings)".to_owned());
    }
    let command = command
        .iter()
        .map(|c| expand(c, input.inputs))
        .collect::<Result<Vec<_>, _>>()?;
    let (program, args) = command.split_first().expect("checked non-empty");
    let mut envs = settings.vars.clone();
    if let Some(Value::Object(env)) = input.config.get("env") {
        for (k, v) in env {
            let v = v
                .as_str()
                .ok_or_else(|| format!("`env.{k}` must be a string"))?;
            envs.push((k.clone(), expand(v, input.inputs)?));
        }
    }
    let timeout_s = input
        .config
        .get("timeout_s")
        .and_then(Value::as_f64)
        .unwrap_or(DEFAULT_TIMEOUT_S as f64);
    let timeout = Duration::try_from_secs_f64(timeout_s)
        .map_err(|_| format!("bad `timeout_s` {timeout_s}"))?;

    let started = Instant::now();
    let mut request = json!({ "job": input.job, "inputs": input.inputs });
    if !keys.is_empty() {
        let config: Map<String, Value> = keys
            .iter()
            .filter_map(|k| Some((k.clone(), input.config.get(k)?.clone())))
            .collect();
        request["config"] = Value::Object(config);
    }
    let request = request.to_string();
    let (status, stdout, stderr) =
        run_child(program, args, envs, input.workspace, request, timeout)?;
    let hide = |text: String| {
        settings
            .secrets
            .iter()
            .fold(text, |t, s| crate::ai::provider::redact(&t, s))
    };
    let (stdout, stderr) = (hide(stdout), hide(stderr));
    let (exit_code, mut outcome) = match &status {
        Ok(s) => (s.code(), if s.success() { "ok" } else { "exit" }),
        Err(m) if m.starts_with("timed out") => (None, "timeout"),
        Err(m) if m.starts_with("stopped") => (None, "cancelled"),
        Err(_) => (None, "error"),
    };
    let with_stderr = |msg: String| match stderr.trim() {
        "" => msg,
        err => format!("{msg}\nstderr:\n{err}"),
    };
    let result = status.map_err(with_stderr).and_then(|status| {
        if !status.success() {
            // Many tools say why on stdout, as `{"error": ...}`.
            let said = serde_json::from_str::<Value>(&stdout).ok();
            let said = said
                .as_ref()
                .and_then(|v| (v["error"].as_str()).or_else(|| v["outputs"]["error"].as_str()));
            let why = said.map_or(String::new(), |why| format!(": {why}"));
            return Err(with_stderr(format!(
                "`{program}` exited with {status}{why}"
            )));
        }
        match serde_json::from_str::<Value>(&stdout) {
            Ok(Value::Object(mut reply)) => match reply.remove("outputs") {
                Some(Value::Object(outputs)) => Ok(outputs),
                _ => Err(with_stderr(format!(
                    "`{program}` reply has no `outputs` object: {stdout}"
                ))),
            },
            _ => Err(with_stderr(format!(
                "`{program}` stdout is not a json object: {stdout}"
            ))),
        }
    });
    if outcome == "ok" && result.is_err() {
        outcome = "bad_output";
    }
    // A block of a listening plugin asks to wait with exit code 75 and `{ "wait", "reason" }`
    // on stdout (G7 item 18); anything else about that exit is an ordinary failure.
    let wait = (may_wait && exit_code == Some(WAIT_EXIT))
        .then(|| serde_json::from_str::<Value>(&stdout).ok())
        .flatten()
        .filter(|ask| ask["wait"].as_str().is_some_and(|k| !k.is_empty()));
    if wait.is_some() {
        outcome = "wait";
    }
    let report = RunReport {
        wait: wait.as_ref(),
        command: &command,
        exit_code,
        duration_ms: started.elapsed().as_millis() as u64,
        outcome,
        stdout: &stdout,
        stderr: &stderr,
    };
    report.write(input.workspace);
    result
}

/// Runs `program` in `workspace` with `stdin` fed and both streams read. A
/// cancel of `workspace` ([`kill_under`]) or running past `timeout` kills it and
/// its tree; that is the `Err` of the status. The outer `Err` is a failed start.
#[allow(clippy::type_complexity)]
/// A plugin program is a console program and AHW has no console: without this flag Windows
/// opens an empty console window for every run.
pub(crate) fn hidden(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

pub(crate) fn run_child<K: AsRef<OsStr>, V: AsRef<OsStr>>(
    program: &str,
    args: &[String],
    envs: impl IntoIterator<Item = (K, V)>,
    workspace: &Path,
    stdin: String,
    timeout: Duration,
) -> Result<(Result<ExitStatus, String>, String, String), String> {
    let mut child = hidden(program)
        .args(args)
        .envs(envs)
        .current_dir(workspace)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start `{program}`: {e}"))?;
    bind_to_job(&child);
    let live = Live::register(workspace);
    let mut pipe = child.stdin.take().expect("stdin is piped");
    // Fed on a thread so a child that never reads stdin cannot block us.
    thread::spawn(move || pipe.write_all(stdin.as_bytes()));
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let status = wait(&mut child, timeout, &live.0);
    Ok((status, join(stdout), join(stderr)))
}

/// Exit code by which a block of a listening plugin asks to wait (`EX_TEMPFAIL`).
const WAIT_EXIT: i32 = 75;

/// File the engine reads after a run to log it; one attempt, overwritten.
pub const REPORT_FILE: &str = "run.json";
/// Per stream, the most that goes into the job log; the full text is in `run.log`.
const LOG_LIMIT: usize = 1 << 20;

/// What one run of a process block did (spec G3, A4 and A6).
struct RunReport<'a> {
    command: &'a [String],
    exit_code: Option<i32>,
    duration_ms: u64,
    outcome: &'a str,
    stdout: &'a str,
    stderr: &'a str,
    /// The block asked to wait: its `{ "wait", "reason" }`.
    wait: Option<&'a Value>,
}

impl RunReport<'_> {
    /// Appends the full streams to `run.log` and leaves `run.json` for the
    /// engine. Best effort: a workspace that cannot be written to must not
    /// turn a good run into a failure.
    fn write(&self, workspace: &Path) {
        let log = format!(
            "$ {}\n[{}] exit {:?} in {} ms\n--- stdout ---\n{}\n--- stderr ---\n{}\n\n",
            self.command.join(" "),
            self.outcome,
            self.exit_code,
            self.duration_ms,
            self.stdout,
            self.stderr,
        );
        if let Ok(mut f) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(workspace.join("run.log"))
        {
            let _ = f.write_all(log.as_bytes());
        }
        let (stdout, cut_out) = cut(self.stdout);
        let (stderr, cut_err) = cut(self.stderr);
        let json = json!({
            "command": self.command, "exit_code": self.exit_code,
            "duration_ms": self.duration_ms, "outcome": self.outcome,
            "stdout": stdout, "stderr": stderr, "truncated": cut_out || cut_err,
            "wait": self.wait,
        });
        let _ = fs::write(workspace.join(REPORT_FILE), json.to_string());
    }
}

/// `text` as it goes into the job log: kept whole up to 1 MB, else its first and
/// last half with a marker between; the flag says it was cut.
fn cut(text: &str) -> (String, bool) {
    if text.len() <= LOG_LIMIT {
        return (text.to_owned(), false);
    }
    let mut head = LOG_LIMIT / 2;
    while !text.is_char_boundary(head) {
        head -= 1;
    }
    let mut tail = text.len() - LOG_LIMIT / 2;
    while !text.is_char_boundary(tail) {
        tail += 1;
    }
    let skipped = tail - head;
    (
        format!(
            "{}\n... {skipped} bytes cut, see run.log ...\n{}",
            &text[..head],
            &text[tail..]
        ),
        true,
    )
}

/// Replaces each `{{in.<port>[.<path>]}}` in `text` with that value of the job
/// inputs: a string as it is, anything else as compact json. A path step is an
/// object key or an array index; on a file port a number picks the n-th file
/// (by name, from 0) of its folder. A name that does not resolve is an error,
/// so a typo never runs the tool. The result is one argument, never a shell line.
pub fn expand(text: &str, inputs: &Map<String, Value>) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            return Err(format!("unclosed `{{{{` in `{text}`"));
        };
        let name = after[..end].trim();
        let path = name
            .strip_prefix("in.")
            .ok_or_else(|| format!("unknown variable `{name}` (use `in.<port>`)"))?;
        let mut steps = path.split('.');
        let port = steps.next().unwrap_or_default();
        let mut value = inputs
            .get(port)
            .cloned()
            .ok_or_else(|| format!("unknown variable `{name}`: no input port `{port}`"))?;
        for step in steps {
            value = match &value {
                Value::Object(m) => m.get(step).cloned(),
                Value::Array(a) => step.parse::<usize>().ok().and_then(|i| a.get(i).cloned()),
                Value::String(dir) if Path::new(dir).is_dir() => nth_file(Path::new(dir), step),
                _ => None,
            }
            .ok_or_else(|| format!("unknown variable `{name}`: nothing at `{step}`"))?;
        }
        match value {
            Value::String(s) => out.push_str(&s),
            other => out.push_str(&other.to_string()),
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The `n`-th file (by name, from 0) directly inside `dir`, as a path string.
fn nth_file(dir: &Path, n: &str) -> Option<Value> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    let path = files.get(n.parse::<usize>().ok()?)?;
    Some(Value::String(path.to_string_lossy().into_owned()))
}

/// Puts `child` in one Job Object shared by the whole process. The job kills
/// everything in it when its last handle closes, which also happens when this
/// process is killed, so a force-killed app leaves no tool behind. Helpers the
/// tool starts later join the job. `shortcut:` a helper started in the instant
/// between spawn and this call stays outside; a failure here is ignored and
/// leaves only the `taskkill` below.
#[cfg(windows)]
pub(crate) fn bind_to_job(child: &Child) {
    use std::os::windows::io::AsRawHandle;
    use std::sync::OnceLock;
    static JOB: OnceLock<Option<win32job::Job>> = OnceLock::new();
    let job = JOB.get_or_init(|| {
        let job = win32job::Job::create().ok()?;
        let mut info = job.query_extended_limit_info().ok()?;
        info.limit_kill_on_job_close();
        job.set_extended_limit_info(&info).ok()?;
        Some(job)
    });
    if let Some(job) = job {
        let _ = job.assign_process(child.as_raw_handle() as isize);
    }
}

#[cfg(not(windows))]
pub(crate) fn bind_to_job(_: &Child) {}

/// Ends `child` and the helpers it started on a cancel or timeout. On Windows
/// `taskkill /T` walks the tree from the live parent. `shortcut:` a helper
/// whose parent already exited is not reached, and one left after a normal
/// exit keeps the pipes open.
pub(crate) fn kill_tree(child: &mut Child) {
    #[cfg(windows)]
    let _ = hidden("taskkill")
        .args(["/T", "/F", "/PID", &child.id().to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
    let _ = child.wait();
}

/// Waits for `child`, killing it (and its `tree`) once `timeout` has passed or `kill` is set.
pub(crate) fn wait(
    child: &mut Child,
    timeout: Duration,
    kill: &AtomicBool,
) -> Result<std::process::ExitStatus, String> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if kill.load(Ordering::Relaxed) => {
                kill_tree(child);
                return Err("stopped by the host".to_owned());
            }
            Ok(None) if start.elapsed() >= timeout => {
                kill_tree(child);
                return Err(format!("timed out after {}s", timeout.as_secs_f64()));
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(format!("cannot wait for the process: {e}")),
        }
    }
}

pub(crate) fn drain(pipe: Option<impl Read + Send + 'static>) -> JoinHandle<String> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = pipe {
            let _ = p.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).into_owned()
    })
}

pub(crate) fn join(h: JoinHandle<String>) -> String {
    h.join().unwrap_or_default()
}

#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: {source}")]
    Toml {
        path: PathBuf,
        source: toml::de::Error,
    },
    #[error(transparent)]
    Duplicate(#[from] DuplicateKind),
    /// A `[[tool]]` the registry refused (G4).
    #[error("{0}")]
    Tool(String),
    /// A manifest that parses but cannot be used (a `[[setting]]` or `[[tab]]` mistake).
    #[error("{path}: {message}")]
    Invalid { path: PathBuf, message: String },
}

/// What a plugin declares besides its blocks and tools.
#[derive(Debug, Clone, PartialEq)]
pub struct PluginInfo {
    /// The folder name under `plugins/`.
    pub id: String,
    /// `[plugin].title`, or the folder name when there is none.
    pub title: String,
    pub version: String,
    pub description: String,
    /// Kinds of the `[[block]]` tables and names of the `[[tool]]` tables.
    pub blocks: Vec<String>,
    pub tools: Vec<String>,
    pub settings: Vec<SettingDecl>,
    pub setting_groups: Vec<SettingGroup>,
    pub tabs: Vec<TabDecl>,
    /// Actions the plugin adds to the Files dock right-click menu.
    pub file_menus: Vec<FileMenuDecl>,
    /// Where lessons may be written (G31).
    pub lessons: Vec<LessonDecl>,
    /// Every program the plugin can run, as declared (before a relative one is looked up).
    pub commands: Vec<PluginCommand>,
    /// `[listen].command` as declared: the program kept running while a workflow that
    /// uses the plugin runs (G7).
    pub listen: Option<Vec<String>>,
}

/// What a plugin declares about one of its block types beyond the type itself (G7).
/// Kept beside the `BlockType`, under `plugin.block:<kind>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginBlock {
    /// The plugin's folder name.
    pub plugin: String,
    /// The plugin's listener makes this block's jobs.
    pub source: bool,
    /// A job waits here until the plugin's listener resumes it.
    pub wait: bool,
    /// The `config` keys the plugin declared, sorted.
    pub keys: Vec<String>,
}

/// A plugin's `[listen]`: the command to keep running, resolved.
pub struct Listen {
    pub command: Vec<String>,
    /// The plugin folder, the listener's working directory.
    pub dir: PathBuf,
    /// The plugin's settings, read each time the listener starts; `None` when it declares none.
    pub settings: Option<Arc<PluginEnv>>,
}

/// What a listening plugin declared about its block type `kind`; `None` for a built-in type
/// and for a block of a plugin without `[listen]`.
pub fn block_meta(ctx: &Context, kind: &str) -> Option<Arc<PluginBlock>> {
    ctx.service(&format!("plugin.block:{kind}"))
}

/// The `[listen]` of the enabled plugin `id`, if it has one.
pub fn listen_of(ctx: &Context, id: &str) -> Option<Arc<Listen>> {
    ctx.service(&format!("plugin.listen:{id}"))
}

/// Config keys a plugin may not declare: the engine and the block runner own them.
const RESERVED_CONFIG: [&str; 6] = [
    "command",
    "timeout_s",
    "env",
    "retry",
    "concurrency",
    "max_in_flight",
];

/// One `command` of a `[[block]]`, `[[tool]]` or `[[tab]]`, so an install can show what will run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginCommand {
    /// `block`, `tool`, `tab` or `listen`.
    pub of: &'static str,
    /// The block kind, tool name or tab name.
    pub name: String,
    /// Program and arguments, as written.
    pub line: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingKind {
    Text,
    Number,
    Bool,
    Choice,
    Dir,
    Secret,
}

/// One `[[setting]]`: a value the user sets for the plugin.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SettingDecl {
    pub key: String,
    pub label: String,
    pub kind: SettingKind,
    #[serde(default)]
    pub default: Option<Value>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub view: SettingView,
}

/// How the settings page draws a setting (G29). It never changes what is stored: the kind does
/// that, so an app that does not know a key here still reads and keeps the value.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SettingView {
    /// The part of the page it is in: the title of a `[[setting_group]]`, or a new part.
    pub group: String,
    /// A heading inside that part.
    pub sub: String,
    /// The box takes a line of its own.
    pub wide: bool,
    /// What an empty box shows.
    pub hint: String,
    /// A `text` that holds a number.
    pub number: bool,
    /// A `text` that holds the path of a file: a button picks it.
    pub file: bool,
    /// A `text` that takes one of these: `[value, what it says]`. An empty value is the first.
    pub options: Vec<(String, String)>,
    /// A `text` drawn as a switch: its value when on, and when off.
    pub switch: Option<(String, String)>,
    /// Hidden while the switch of this key is on, or off.
    pub hide_when: Option<String>,
    pub show_when: Option<String>,
}

/// One `[[setting_group]]`: a part of the settings page, in the order declared.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SettingGroup {
    pub title: String,
    pub note: String,
    /// Closed until it is opened.
    pub fold: bool,
}

/// One `[[tab]]`: a page the plugin adds, filled by running `command`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TabDecl {
    pub name: String,
    pub title: String,
    #[serde(default)]
    pub icon: Option<String>,
    pub command: Vec<String>,
    /// Where the tab is shown: the left bar (default) or the plugin's settings page.
    #[serde(default)]
    pub place: TabPlace,
}

/// Which entries in the Files dock show a plugin `[[file_menu]]` item.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileMenuTarget {
    File,
    Dir,
    #[default]
    Both,
}

/// One `[[lesson]]`: a place of the plugin where a lesson the user took is written (G31).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LessonDecl {
    pub name: String,
    /// What the user reads before the name of the company: "quy định của".
    pub title: String,
    /// What belongs there, for the AI that offers lessons.
    pub about: String,
    /// The kinds it tells apart, and what each is; none when it has no kinds.
    #[serde(default)]
    pub kinds: std::collections::BTreeMap<String, String>,
    /// The tool that writes it.
    pub tool: String,
    /// Its arguments; a value `{subject}`, `{kind}`, `{new}`, `{order}`, `{quote}`, `{message}` or
    /// `{person}` is filled in.
    pub args: serde_json::Value,
}

/// One `[[file_menu]]`: a context-menu action the plugin adds to the Files dock.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FileMenuDecl {
    pub name: String,
    pub title: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub on: FileMenuTarget,
    pub command: Vec<String>,
}

/// A resolved `[[file_menu]]` item from an enabled plugin, ready to render or execute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginFileMenu {
    pub plugin_id: String,
    pub name: String,
    pub title: String,
    pub icon: Option<String>,
    pub on: FileMenuTarget,
    pub command: Vec<String>,
    pub plugin_dir: PathBuf,
}

impl PluginFileMenu {
    /// Menu id unique across all plugins: `<plugin_id>.<name>`.
    pub fn id(&self) -> String {
        format!("{}.{}", self.plugin_id, self.name)
    }
}

/// Runs a plugin's `[[file_menu]]` action for `path`. Passes `{ "path", "is_dir", "name", "action" }`
/// on stdin and returns the child's status message (JSON `message` field, or trimmed stdout).
pub fn run_file_menu(
    item: &PluginFileMenu,
    path: &Path,
    is_dir: bool,
    env: &ProcessEnv,
) -> Result<String, String> {
    let (program, args) = item
        .command
        .split_first()
        .ok_or_else(|| format!("file_menu `{}` has an empty command", item.id()))?;
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(&item.plugin_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in &env.vars {
        cmd.env(k, v);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to run `{program}`: {e}"))?;
    let payload = json!({
        "path": path.to_string_lossy(),
        "is_dir": is_dir,
        "name": path.file_name().unwrap_or_default().to_string_lossy(),
        "action": item.name,
    });
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(payload.to_string().as_bytes());
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("failed to wait for `{program}`: {e}"))?;
    let hide = |text: String| {
        env.secrets
            .iter()
            .filter(|s| !s.is_empty())
            .fold(text, |t, s| t.replace(s.as_str(), "***"))
    };
    let stdout = hide(String::from_utf8_lossy(&out.stdout).trim().to_owned());
    let stderr = hide(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    if !out.status.success() {
        let detail = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!("exit {}", out.status)
        };
        return Err(detail);
    }
    let message = serde_json::from_str::<Value>(&stdout)
        .ok()
        .and_then(|v| v.get("message").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or(stdout);
    Ok(message)
}

/// `place` of a `[[tab]]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TabPlace {
    #[default]
    Sidebar,
    Settings,
}

#[derive(Default, Deserialize)]
struct PluginMeta {
    #[serde(default)]
    title: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    description: String,
}

/// A loaded plugin: its registrations (drop them to unregister) and what it declares.
pub struct Loaded {
    pub regs: Vec<Registration>,
    pub info: PluginInfo,
}

/// What [`load_all`] found: the plugins that loaded and, per plugin folder, why the others did not.
pub struct LoadReport {
    pub loaded: Vec<Loaded>,
    pub failed: Vec<(String, PluginError)>,
}

/// `plugin.toml`: one `[[block]]` table per block type.
#[derive(Deserialize)]
struct Manifest {
    #[serde(default)]
    plugin: PluginMeta,
    #[serde(default)]
    block: Vec<BlockDecl>,
    #[serde(default)]
    setting: Vec<SettingDecl>,
    #[serde(default)]
    setting_group: Vec<SettingGroup>,
    #[serde(default)]
    tab: Vec<TabDecl>,
    /// Actions added to the Files dock context menu.
    #[serde(default)]
    file_menu: Vec<FileMenuDecl>,
    /// Where lessons may be written (G31).
    #[serde(default)]
    lesson: Vec<LessonDecl>,
    /// Tools an `ai` block may call (G4).
    #[serde(default)]
    tool: Vec<ToolDef>,
    /// The program kept running while a workflow that uses the plugin runs (G7).
    listen: Option<ListenDecl>,
}

#[derive(Deserialize)]
struct ListenDecl {
    command: Vec<String>,
}

#[derive(Deserialize)]
struct BlockDecl {
    kind: String,
    /// Program and arguments; a relative program is looked up in the plugin
    /// folder first, then on `PATH`. A `source` or `wait` block has none.
    #[serde(default)]
    command: Vec<String>,
    /// The plugin's listener makes this block's jobs; it has no input port.
    #[serde(default)]
    source: bool,
    /// A job waits here until the plugin's listener resumes it.
    #[serde(default)]
    wait: bool,
    /// Config keys with their defaults (text, number or switch): one Inspector control each.
    #[serde(default)]
    config: Map<String, Value>,
    #[serde(default)]
    inputs: Vec<PortDecl>,
    #[serde(default)]
    outputs: Vec<PortDecl>,
    timeout_s: Option<f64>,
    /// Environment variables of the child; values may use `{{in.<port>}}`.
    #[serde(default)]
    env: Map<String, Value>,
}

#[derive(Deserialize)]
struct PortDecl {
    name: String,
    #[serde(rename = "type")]
    ty: String,
}

/// Registers the block types of every `<plugins_dir>/<name>/plugin.toml`.
/// Dropping the returned registrations unregisters them.
pub fn load_dir(ctx: &Context, plugins_dir: &Path) -> Result<Vec<Registration>, PluginError> {
    let io = |source| PluginError::Io {
        path: plugins_dir.to_owned(),
        source,
    };
    let mut dirs: Vec<PathBuf> = fs::read_dir(plugins_dir)
        .map_err(io)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()
        .map_err(io)?;
    dirs.sort();
    let mut regs = Vec::new();
    for dir in dirs.iter().filter(|d| d.join("plugin.toml").is_file()) {
        regs.extend(load(ctx, dir)?);
    }
    Ok(regs)
}

/// Loads every plugin folder of `plugins_dir` on its own: one that fails (bad toml, a
/// block kind taken by an earlier plugin) is listed in `failed` and the others still load.
/// Folders go in name order; `Err` only when `plugins_dir` cannot be read.
pub fn load_all(ctx: &Context, plugins_dir: &Path) -> Result<LoadReport, PluginError> {
    let io = |source| PluginError::Io {
        path: plugins_dir.to_owned(),
        source,
    };
    let mut dirs: Vec<PathBuf> = fs::read_dir(plugins_dir)
        .map_err(io)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()
        .map_err(io)?;
    dirs.sort();
    let mut report = LoadReport {
        loaded: Vec::new(),
        failed: Vec::new(),
    };
    for dir in dirs.iter().filter(|d| d.join("plugin.toml").is_file()) {
        match load_info(ctx, dir) {
            Ok(l) => report.loaded.push(l),
            Err(e) => report.failed.push((folder_name(dir), e)),
        }
    }
    Ok(report)
}

fn folder_name(dir: &Path) -> String {
    dir.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Registers the block types declared in `<plugin_dir>/plugin.toml`.
pub fn load(ctx: &Context, plugin_dir: &Path) -> Result<Vec<Registration>, PluginError> {
    load_info(ctx, plugin_dir).map(|l| l.regs)
}

/// [`load`] plus what the plugin declares. On an error nothing stays registered.
pub fn load_info(ctx: &Context, plugin_dir: &Path) -> Result<Loaded, PluginError> {
    let path = plugin_dir.join("plugin.toml");
    let text = fs::read_to_string(&path).map_err(|source| PluginError::Io {
        path: path.clone(),
        source,
    })?;
    let manifest: Manifest = toml::from_str(&text).map_err(|source| PluginError::Toml {
        path: path.clone(),
        source,
    })?;
    check_declared(&manifest, &path)?;
    let id = folder_name(plugin_dir);
    let command = |of, name: &str, line: &[String]| PluginCommand {
        of,
        name: name.to_owned(),
        line: line.join(" "),
    };
    let commands = manifest
        .block
        .iter()
        // A source or wait block runs no command of its own.
        .filter(|b| !b.command.is_empty())
        .map(|b| command("block", &b.kind, &b.command))
        .chain(
            manifest
                .listen
                .iter()
                .map(|l| command("listen", "", &l.command)),
        )
        .chain(
            manifest
                .tool
                .iter()
                .map(|t| command("tool", &t.name, &t.command)),
        )
        .chain(
            manifest
                .tab
                .iter()
                .map(|t| command("tab", &t.name, &t.command)),
        )
        .chain(
            manifest
                .file_menu
                .iter()
                .map(|m| command("file_menu", &m.name, &m.command)),
        )
        .collect();
    let info = PluginInfo {
        title: if manifest.plugin.title.is_empty() {
            id.clone()
        } else {
            manifest.plugin.title.clone()
        },
        id,
        version: manifest.plugin.version.clone(),
        description: manifest.plugin.description.clone(),
        blocks: manifest.block.iter().map(|b| b.kind.clone()).collect(),
        tools: manifest.tool.iter().map(|t| t.name.clone()).collect(),
        settings: manifest.setting,
        setting_groups: manifest.setting_group,
        tabs: manifest.tab,
        file_menus: manifest.file_menu,
        lessons: manifest.lesson,
        commands,
        listen: manifest.listen.as_ref().map(|l| l.command.clone()),
    };
    // Settings are read on each run, so a saved value counts without a reload (plan §3).
    let settings = (!info.settings.is_empty()).then(|| {
        Arc::new(PluginEnv {
            dir: plugin_dir.to_owned(),
            decls: Arc::new(info.settings.clone()),
            ctx: ctx.downgrade(),
        })
    });
    let ports = |ps: Vec<PortDecl>| ps.into_iter().map(|p| Port::new(&p.name, &p.ty)).collect();
    // A relative program, or a relative argument naming a file of the plugin folder (the script of
    // `python script.py`), becomes its full path: a block runs in its job folder, not in this one.
    let local = |command: &mut Vec<String>| {
        for (i, part) in command.iter_mut().enumerate() {
            let local = plugin_dir.join(&*part);
            if Path::new(part).is_relative() && (i == 0 && local.exists() || local.is_file()) {
                *part = local.to_string_lossy().into_owned();
            }
        }
    };
    let mut regs = Vec::new();
    let listens = manifest.listen.is_some();
    if let Some(l) = manifest.listen {
        let mut command = l.command;
        local(&mut command);
        let listen = Listen {
            command,
            dir: plugin_dir.to_owned(),
            settings: settings.clone(),
        };
        regs.push(ctx.provide(&format!("plugin.listen:{}", info.id), listen));
    }
    for mut def in manifest.tool {
        local(&mut def.command);
        let name = def.name.clone();
        regs.push(crate::ai::tool::register(ctx, def).map_err(PluginError::Tool)?);
        if let Some(env) = &settings {
            regs.push(crate::ai::tool::provide_env(ctx, &name, Arc::clone(env)));
        }
    }
    let blocks: Result<Vec<_>, _> = manifest
        .block
        .into_iter()
        .map(|b| {
            let mut command = b.command;
            local(&mut command);
            let mut config = Map::new();
            // A source or wait block runs no command, so it has none of the runner's keys.
            if !b.source && !b.wait {
                config.insert("command".to_owned(), json!(command));
                let timeout = b.timeout_s.unwrap_or(DEFAULT_TIMEOUT_S as f64);
                config.insert("timeout_s".to_owned(), json!(timeout));
                // Only when declared: the type's config keys are its form fields (V3-01),
                // and a block may still set `env` by hand in its own config.
                if !b.env.is_empty() {
                    config.insert("env".to_owned(), Value::Object(b.env));
                }
            }
            if b.source {
                // How many of its jobs run at once (G7 item 23); the engine reads it.
                config.insert("max_in_flight".to_owned(), json!(1));
            }
            let mut keys: Vec<String> = b.config.keys().cloned().collect();
            keys.sort_unstable();
            config.extend(b.config);
            let meta = PluginBlock {
                plugin: info.id.clone(),
                source: b.source,
                wait: b.wait,
                keys: keys.clone(),
            };
            // Only a listening plugin's blocks carry meta: the engine asks for it to find the
            // listener to start. A plugin without `[listen]` registers what it always did.
            let meta = listens.then(|| ctx.provide(&format!("plugin.block:{}", b.kind), meta));
            let env = settings.clone();
            let run: registry::Runner = if b.source {
                // The listener puts the job's values in; they go out as they are.
                Arc::new(|input: &RunInput| Ok(input.inputs.clone()))
            } else if b.wait {
                Arc::new(|_: &RunInput| {
                    Err("a wait block runs nothing: its plugin resumes the job".to_owned())
                })
            } else {
                Arc::new(move |input: &RunInput| {
                    let settings = match &env {
                        Some(env) => env.resolve()?,
                        None => ProcessEnv::default(),
                    };
                    run_process_keys(input, &settings, &keys, listens)
                })
            };
            let ty = registry::register(
                ctx,
                BlockType {
                    kind: b.kind,
                    inputs: ports(b.inputs),
                    outputs: ports(b.outputs),
                    config,
                    run,
                },
            )
            .map_err(PluginError::from)?;
            Ok::<_, PluginError>(std::iter::once(ty).chain(meta))
        })
        .collect();
    regs.extend(blocks?.into_iter().flatten());
    Ok(Loaded { regs, info })
}

/// Mistakes a plugin author can make in `[[setting]]` and `[[tab]]` that the toml parser cannot see.
fn check_declared(m: &Manifest, path: &Path) -> Result<(), PluginError> {
    let bad = |message: String| PluginError::Invalid {
        path: path.to_owned(),
        message,
    };
    for (i, s) in m.setting.iter().enumerate() {
        if m.setting[..i].iter().any(|o| o.key == s.key) {
            return Err(bad(format!("setting `{}` is declared twice", s.key)));
        }
        if s.kind == SettingKind::Choice && s.choices.is_empty() {
            return Err(bad(format!(
                "setting `{}` is a choice with no `choices`",
                s.key
            )));
        }
    }
    if m.listen.as_ref().is_some_and(|l| l.command.is_empty()) {
        return Err(bad("`listen` has an empty `command`".to_owned()));
    }
    for b in &m.block {
        let kind = &b.kind;
        if b.source && b.wait {
            return Err(bad(format!("block `{kind}` is both `source` and `wait`")));
        }
        if (b.source || b.wait) && m.listen.is_none() {
            return Err(bad(format!(
                "block `{kind}` is `source` or `wait` but the plugin has no `[listen]`"
            )));
        }
        if b.source && !b.inputs.is_empty() {
            return Err(bad(format!("source block `{kind}` has an input port")));
        }
        if !b.source && !b.wait && b.command.is_empty() {
            return Err(bad(format!("block `{kind}` has no `command`")));
        }
        if let Some(key) = b
            .config
            .keys()
            .find(|k| RESERVED_CONFIG.contains(&k.as_str()))
        {
            return Err(bad(format!(
                "block `{kind}` declares the reserved config key `{key}`"
            )));
        }
    }
    for (i, t) in m.tab.iter().enumerate() {
        if t.command.is_empty() {
            return Err(bad(format!("tab `{}` has an empty `command`", t.name)));
        }
        if m.tab[..i].iter().any(|o| o.name == t.name) {
            return Err(bad(format!("tab `{}` is declared twice", t.name)));
        }
    }
    for (i, fm) in m.file_menu.iter().enumerate() {
        if fm.name.trim().is_empty() {
            return Err(bad("`file_menu` has an empty `name`".to_owned()));
        }
        if fm.title.trim().is_empty() {
            return Err(bad(format!("file_menu `{}` has an empty `title`", fm.name)));
        }
        if fm.command.is_empty() {
            return Err(bad(format!(
                "file_menu `{}` has an empty `command`",
                fm.name
            )));
        }
        if m.file_menu[..i].iter().any(|o| o.name == fm.name) {
            return Err(bad(format!("file_menu `{}` is declared twice", fm.name)));
        }
    }
    for l in &m.lesson {
        if !m.tool.iter().any(|t| t.name == l.tool) {
            return Err(bad(format!(
                "lesson `{}` names the tool `{}`, which the plugin does not have",
                l.name, l.tool
            )));
        }
    }
    Ok(())
}
