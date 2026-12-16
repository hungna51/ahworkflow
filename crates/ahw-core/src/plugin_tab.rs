//! A plugin tab: run the tab's command, read the JSON it prints and check it is
//! one of the views the app can draw. See `g5b-plan.md` D6 and section 2. G8 adds what a
//! button may ask of the user ([`More`]), kept beside the [`TabView`] the older callers build.

use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::plugin::run_child;
use crate::plugin_settings::ProcessEnv;

/// Longest a tab command may run.
pub const TIMEOUT: Duration = Duration::from_secs(30);
/// Rows (or list items) kept; the rest are cut and `truncated` says so.
pub const MAX_ROWS: usize = 500;
/// Bytes of text kept in a `text` view.
pub const MAX_TEXT: usize = 1 << 20;
// shortcut: the whole stdout is read into memory before the check; over this it is refused. Stream it if a plugin needs more.
const MAX_STDOUT: usize = 8 << 20;
const MAX_STDERR: usize = 2000;
/// Characters kept of what the user types into one text box (G8 item 33).
pub const MAX_INPUT: usize = 100_000;
/// Inputs one button may declare (G8 item 29).
const MAX_INPUTS: usize = 20;
/// Longest a button may ask to run, in seconds (G8 item 9).
const MAX_TIMEOUT_S: u64 = 600;
/// Sections one screen may hold (G8 item 22).
const MAX_SECTIONS: usize = 12;
/// Largest image a `thread` may show, and the file types it may be (G8 item 16).
const MAX_IMAGE: u64 = 10 << 20;
const IMAGE_TYPES: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum TabError {
    #[error("{0}")]
    Start(String),
    #[error("timed out after {0} s")]
    Timeout(f64),
    #[error("exited with code {code}: {stderr}")]
    Exit { code: String, stderr: String },
    #[error("the result is not JSON: {0}")]
    NotJson(String),
    #[error("the result is not a valid view: {0}")]
    Shape(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListItem {
    pub title: String,
    pub subtitle: String,
}

/// A button under the view; `command` is checked by [`run_tab`] to point only at the plugin or `PATH`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub label: String,
    pub command: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabBody {
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    List(Vec<ListItem>),
    Text(String),
    /// Messages in the order the plugin gave them (G8 item 15).
    Thread(Vec<Message>),
    /// Several bodies from top to bottom; a section holds no sections (G8 items 20, 21).
    Sections(Vec<Section>),
}

/// A file attached to a message; with a `path` the app can open it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    pub name: String,
    pub path: Option<PathBuf>,
}

/// One message of a `thread`. Any field may be empty. `text` is plain text: markup in it is
/// shown as written.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Message {
    pub author: String,
    pub time: String,
    pub text: String,
    /// Image files on this computer, checked when the screen was read.
    pub images: Vec<PathBuf>,
    pub files: Vec<Attachment>,
}

/// One part of a `sections` screen, with buttons of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: String,
    pub body: TabBody,
    pub actions: Vec<Action>,
    pub more: More,
}

/// One option of a `choice` input: what is sent and what is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputKind {
    Text,
    Multiline,
    Choice(Vec<Choice>),
    /// A day, sent as `YYYY-MM-DD`.
    Date,
    /// One file on this computer, sent as its full path.
    File,
}

/// Why a value does not fit its input; the app words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputError {
    Required,
    BadDate,
    NotAChoice,
}

/// A box a button shows; its value goes to the command on stdin under `name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputDecl {
    pub name: String,
    pub label: String,
    pub kind: InputKind,
    /// What the box holds at first; empty for none.
    pub default: String,
    pub required: bool,
}

impl InputDecl {
    /// Whether `value`, as the user left it, may be sent (G8 items 6, 31).
    pub fn check(&self, value: &str) -> Result<(), InputError> {
        if value.trim().is_empty() {
            return if self.required {
                Err(InputError::Required)
            } else {
                Ok(())
            };
        }
        match &self.kind {
            InputKind::Date if !is_date(value) => Err(InputError::BadDate),
            InputKind::Choice(all) if !all.iter().any(|c| c.value == value) => {
                Err(InputError::NotAChoice)
            }
            _ => Ok(()),
        }
    }
}

fn is_date(text: &str) -> bool {
    text.len() == 10 && chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").is_ok()
}

/// `text` cut to [`MAX_INPUT`] characters.
pub fn clip(text: &str) -> &str {
    match text.char_indices().nth(MAX_INPUT) {
        Some((end, _)) => &text[..end],
        None => text,
    }
}

/// What G8 adds to a view or to a section, kept beside it: one entry per button, one per row.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct More {
    /// The inputs of each button; empty for a button that asks nothing.
    pub inputs: Vec<Vec<InputDecl>>,
    /// The time limit each button declared; `None` leaves it to the caller.
    pub timeouts: Vec<Option<Duration>>,
    /// The id of each row of a table, empty for a row that has none (G8 item 12).
    pub row_ids: Vec<String>,
    /// The command a click on a row runs, with `{"row": id}` on stdin.
    pub row_action: Option<Vec<String>>,
}

/// A view with everything the plugin said about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    pub view: TabView,
    pub more: More,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabView {
    pub body: TabBody,
    pub actions: Vec<Action>,
    /// Rows, items or text were cut to the limits above.
    pub truncated: bool,
}

/// Runs `command` (a tab's, or an action's) in `plugin_dir` and returns the view it printed.
/// A relative program is looked up in the plugin folder first, then on `PATH`.
pub fn run_tab(
    plugin_dir: &Path,
    command: &[String],
    timeout: Duration,
) -> Result<TabView, TabError> {
    let empty = Value::Object(Default::default());
    run_screen(plugin_dir, command, &empty, &ProcessEnv::default(), timeout).map(|s| s.view)
}

/// [`run_tab`] with what G8 adds: `stdin` is what the command reads (`{}`, a button's
/// `{"inputs": ...}`), `env` the plugin's settings. Every secret of `env` reads `***` in the
/// screen and in the error, as in a block's output. What the user typed goes on stdin only,
/// never on the command line.
pub fn run_screen(
    plugin_dir: &Path,
    command: &[String],
    stdin: &Value,
    env: &ProcessEnv,
    timeout: Duration,
) -> Result<Screen, TabError> {
    let (program, args) = command
        .split_first()
        .ok_or_else(|| TabError::Start("the tab has no command".into()))?;
    let program = resolve(plugin_dir, program);
    let (status, stdout, stderr) = run_child(
        &program,
        args,
        env.vars.iter().map(|(k, v)| (k.as_str(), v.as_str())),
        plugin_dir,
        stdin.to_string(),
        timeout,
    )
    .map_err(TabError::Start)?;
    // Hidden in the raw text, before it is read: no field of the screen can carry a secret.
    // A secret that is part of the JSON syntax breaks the screen instead of showing (G8 item 43).
    let hide =
        |text: String| (env.secrets.iter()).fold(text, |t, s| crate::ai::provider::redact(&t, s));
    let (stdout, stderr) = (hide(stdout), hide(stderr));
    match status {
        Err(m) if m.starts_with("timed out") => {
            return Err(TabError::Timeout(timeout.as_secs_f64()));
        }
        Err(m) => return Err(TabError::Start(m)),
        Ok(s) if !s.success() => {
            return Err(TabError::Exit {
                code: s.code().map_or_else(|| "?".into(), |c| c.to_string()),
                stderr: stderr.trim().chars().take(MAX_STDERR).collect(),
            });
        }
        Ok(_) => {}
    }
    if stdout.len() > MAX_STDOUT {
        return Err(TabError::Shape(format!(
            "more than {} MB of output",
            MAX_STDOUT >> 20
        )));
    }
    let value: Value =
        serde_json::from_str(&stdout).map_err(|e| TabError::NotJson(e.to_string()))?;
    parse(&value, plugin_dir)
}

fn parse(v: &Value, plugin_dir: &Path) -> Result<Screen, TabError> {
    let part = part(v, plugin_dir, "", true)?;
    Ok(Screen {
        view: TabView {
            body: part.body,
            actions: part.actions,
            truncated: part.truncated,
        },
        more: part.more,
    })
}

/// A body with its buttons: the whole screen, or one section of it.
struct Part {
    body: TabBody,
    actions: Vec<Action>,
    more: More,
    truncated: bool,
}

/// Reads one body. `at` says where it is for an error (`sections[2].`, empty for the
/// screen itself); only the screen itself (`top`) may be `sections`.
fn part(v: &Value, plugin_dir: &Path, at: &str, top: bool) -> Result<Part, TabError> {
    let shape = |m: String| TabError::Shape(format!("{at}{m}"));
    let obj = v.as_object().ok_or_else(|| shape("not an object".into()))?;
    let view = obj
        .get("view")
        .and_then(Value::as_str)
        .ok_or_else(|| shape("no `view`".into()))?;
    let mut truncated = false;
    let mut more = More::default();
    let cell = |v: &Value| match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    let strings = |v: Option<&Value>, what: &str| -> Result<Vec<String>, TabError> {
        v.and_then(Value::as_array)
            .ok_or_else(|| shape(format!("`{what}` is not a list")))
            .map(|a| a.iter().map(cell).collect())
    };
    let body = match view {
        "table" => {
            let columns = strings(obj.get("columns"), "columns")?;
            let rows = obj
                .get("rows")
                .and_then(Value::as_array)
                .ok_or_else(|| shape("`rows` is not a list".into()))?;
            let mut out = Vec::new();
            for (i, r) in rows.iter().enumerate() {
                // A row is its cells, or `{ id, cells }` when it can be clicked.
                let (id, cells) = match r {
                    Value::Object(o) => (o.get("id").map(cell).unwrap_or_default(), o.get("cells")),
                    bare => (String::new(), Some(bare)),
                };
                let r = strings(cells, "a row")?;
                if r.len() != columns.len() {
                    return Err(shape(format!(
                        "row {} has {} cells but there are {} columns",
                        i + 1,
                        r.len(),
                        columns.len()
                    )));
                }
                out.push(r);
                more.row_ids.push(id);
            }
            if out.len() > MAX_ROWS {
                out.truncate(MAX_ROWS);
                more.row_ids.truncate(MAX_ROWS);
                truncated = true;
            }
            // A command that is not the plugin's is left out, as a button's is.
            more.row_action = (obj.get("row_action")).and_then(|a| command_of(a, plugin_dir));
            TabBody::Table { columns, rows: out }
        }
        "list" => {
            let items = obj
                .get("items")
                .and_then(Value::as_array)
                .ok_or_else(|| shape("`items` is not a list".into()))?;
            let mut out: Vec<ListItem> = items
                .iter()
                .map(|i| ListItem {
                    title: i.get("title").map(cell).unwrap_or_default(),
                    subtitle: i.get("subtitle").map(cell).unwrap_or_default(),
                })
                .collect();
            if out.len() > MAX_ROWS {
                out.truncate(MAX_ROWS);
                truncated = true;
            }
            TabBody::List(out)
        }
        "text" => {
            let mut text = obj
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| shape("`text` is not a string".into()))?
                .to_owned();
            if text.len() > MAX_TEXT {
                let mut end = MAX_TEXT;
                while !text.is_char_boundary(end) {
                    end -= 1;
                }
                text.truncate(end);
                truncated = true;
            }
            TabBody::Text(text)
        }
        "thread" => {
            let list = obj
                .get("messages")
                .and_then(Value::as_array)
                .ok_or_else(|| shape("`messages` is not a list".into()))?;
            let mut out = Vec::new();
            let mut size = 0;
            for (i, m) in list.iter().enumerate() {
                let message = message(m, &format!("{at}messages[{i}]"))?;
                size += message.text.len();
                // The messages past 500, or past 1 MB of text in all, are cut (G8 items 19, 38).
                if out.len() == MAX_ROWS || size > MAX_TEXT {
                    truncated = true;
                    break;
                }
                out.push(message);
            }
            TabBody::Thread(out)
        }
        "sections" if top => {
            let list = obj
                .get("sections")
                .and_then(Value::as_array)
                .ok_or_else(|| shape("`sections` is not a list".into()))?;
            if list.len() > MAX_SECTIONS {
                return Err(shape(format!("more than {MAX_SECTIONS} sections")));
            }
            let mut out = Vec::new();
            for (i, section) in list.iter().enumerate() {
                let p = part(section, plugin_dir, &format!("sections[{i}]: "), false)?;
                truncated |= p.truncated;
                out.push(Section {
                    title: section.get("title").map(cell).unwrap_or_default(),
                    body: p.body,
                    actions: p.actions,
                    more: p.more,
                });
            }
            TabBody::Sections(out)
        }
        "sections" => return Err(shape("a section cannot hold sections".into())),
        other => return Err(shape(format!("unknown view `{other}`"))),
    };
    let mut actions = Vec::new();
    // `sections[2]: ` reads `sections[2].actions[0]` in front of a button.
    let place = at
        .strip_suffix(": ")
        .map(|s| format!("{s}."))
        .unwrap_or_default();
    let declared = obj.get("actions").and_then(Value::as_array);
    for (i, a) in declared.into_iter().flatten().enumerate() {
        // A button without a label, or whose program is not the plugin's, is left out, as before.
        let Some(action) = action(a, plugin_dir) else {
            continue;
        };
        let at = format!("{place}actions[{i}]");
        more.inputs.push(inputs(a.get("inputs"), &at)?);
        more.timeouts.push(timeout_of(a.get("timeout_s"), &at)?);
        actions.push(action);
    }
    Ok(Part {
        body,
        actions,
        more,
        truncated,
    })
}

/// One message of a `thread`; its images and the paths of its files are checked here, so the
/// app only ever draws what passed (G8 items 16, 40).
fn message(m: &Value, at: &str) -> Result<Message, TabError> {
    let text = |key: &str| {
        m.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let list = |key: &str| {
        m.get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
    };
    let mut images = Vec::new();
    for (j, image) in list("images") {
        let bad = |why: &str| TabError::Shape(format!("{at}.images[{j}]: {why}"));
        let path = PathBuf::from(image.as_str().ok_or_else(|| bad("not a path"))?);
        if !path.is_absolute() {
            return Err(bad(
                "an image must be a full path to a file on this computer",
            ));
        }
        let kind = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_lowercase();
        if !IMAGE_TYPES.contains(&kind.as_str()) {
            return Err(bad("not a png, jpg, jpeg, gif or webp file"));
        }
        match std::fs::metadata(&path) {
            Ok(meta) if meta.is_file() && meta.len() <= MAX_IMAGE => images.push(path),
            Ok(meta) if meta.is_file() => return Err(bad("larger than 10 MB")),
            _ => return Err(bad("the file does not exist")),
        }
    }
    let mut files = Vec::new();
    for (j, file) in list("files") {
        let path = match file.get("path").and_then(Value::as_str) {
            Some(p) if !Path::new(p).is_absolute() => {
                return Err(TabError::Shape(format!(
                    "{at}.files[{j}]: `path` must be a full path"
                )));
            }
            p => p.map(PathBuf::from),
        };
        let name = file
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        files.push(Attachment { name, path });
    }
    Ok(Message {
        author: text("author"),
        time: text("time"),
        text: text("text"),
        images,
        files,
    })
}

/// The `command` of a button or of `row_action`, if its program is the plugin's or on `PATH`.
fn command_of(a: &Value, plugin_dir: &Path) -> Option<Vec<String>> {
    let command: Vec<String> = a
        .get("command")?
        .as_array()?
        .iter()
        .map(|c| c.as_str().map(str::to_owned))
        .collect::<Option<_>>()?;
    program_ok(plugin_dir, command.first()?).then_some(command)
}

fn action(a: &Value, plugin_dir: &Path) -> Option<Action> {
    let label = a.get("label")?.as_str()?.to_owned();
    let command = command_of(a, plugin_dir)?;
    Some(Action { label, command })
}

/// A button's `timeout_s`: a whole number of seconds from 1 to [`MAX_TIMEOUT_S`].
fn timeout_of(v: Option<&Value>, at: &str) -> Result<Option<Duration>, TabError> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_u64().filter(|s| (1..=MAX_TIMEOUT_S).contains(s)) {
            Some(s) => Ok(Some(Duration::from_secs(s))),
            None => Err(TabError::Shape(format!(
                "{at}.timeout_s must be a whole number from 1 to {MAX_TIMEOUT_S}"
            ))),
        },
    }
}

/// A button's `inputs`, checked: each has a name of its own and a known kind (G8 items 3, 4, 29 to 31).
fn inputs(v: Option<&Value>, at: &str) -> Result<Vec<InputDecl>, TabError> {
    let shape = |m: String| TabError::Shape(m);
    let list = match v {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(v) => v
            .as_array()
            .ok_or_else(|| shape(format!("{at}.inputs is not a list")))?,
    };
    if list.len() > MAX_INPUTS {
        return Err(shape(format!(
            "{at}.inputs has more than {MAX_INPUTS} inputs"
        )));
    }
    let mut out: Vec<InputDecl> = Vec::new();
    for (j, input) in list.iter().enumerate() {
        let at = format!("{at}.inputs[{j}]");
        let text = |key: &str| input.get(key).and_then(Value::as_str).unwrap_or_default();
        let name = text("name");
        if name.is_empty() {
            return Err(shape(format!("{at} has no `name`")));
        }
        if out.iter().any(|o| o.name == name) {
            return Err(shape(format!("{at}: the name `{name}` is used twice")));
        }
        let default = text("default").to_owned();
        let kind = match text("kind") {
            "text" => InputKind::Text,
            "multiline" => InputKind::Multiline,
            "file" => InputKind::File,
            "date" => {
                if !default.is_empty() && !is_date(&default) {
                    return Err(shape(format!("{at}: `default` is not a YYYY-MM-DD date")));
                }
                InputKind::Date
            }
            "choice" => {
                let all = choices(input.get("choices"));
                if !default.is_empty() && !all.iter().any(|c| c.value == default) {
                    return Err(shape(format!("{at}: `default` is not one of the choices")));
                }
                InputKind::Choice(all)
            }
            other => return Err(shape(format!("{at}: unknown kind `{other}`"))),
        };
        out.push(InputDecl {
            name: name.to_owned(),
            label: text("label").to_owned(),
            kind,
            default,
            required: input
                .get("required")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        });
    }
    Ok(out)
}

/// `choices`: each a bare string (sent and shown) or `{ value, label }`; none is allowed.
fn choices(v: Option<&Value>) -> Vec<Choice> {
    let one = |c: &Value| match c {
        Value::String(s) => Some(Choice {
            value: s.clone(),
            label: s.clone(),
        }),
        Value::Object(o) => {
            let value = o.get("value")?.as_str()?.to_owned();
            let label = o
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or(&value)
                .to_owned();
            Some(Choice { value, label })
        }
        _ => None,
    };
    v.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(one)
        .collect()
}

/// A relative program that exists in the plugin folder resolves to it; anything else stays as written.
fn resolve(plugin_dir: &Path, program: &str) -> String {
    let local = plugin_dir.join(program);
    if Path::new(program).is_relative() && local.exists() {
        local.to_string_lossy().into_owned()
    } else {
        program.to_owned()
    }
}

/// Whether an action may start `program`: a file inside the plugin folder, or a name found on `PATH`.
fn program_ok(plugin_dir: &Path, program: &str) -> bool {
    let p = Path::new(program);
    if p.components().any(|c| matches!(c, Component::ParentDir)) {
        return false;
    }
    if p.is_absolute() {
        let inside = |a: &Path, b: &Path| a.canonicalize().ok().zip(b.canonicalize().ok());
        return inside(p, plugin_dir).is_some_and(|(a, root)| a.starts_with(root) && a.is_file());
    }
    if plugin_dir.join(p).is_file() {
        return true;
    }
    // A bare name only: `sub\x` that is not in the plugin folder is not looked up on PATH.
    p.components().count() == 1 && on_path(program)
}

fn on_path(name: &str) -> bool {
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT".into())
            .split(';')
            .map(str::to_owned)
            .collect()
    } else {
        Vec::new()
    };
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| {
            let at = |n: String| -> PathBuf { dir.join(n) };
            at(name.to_owned()).is_file() || exts.iter().any(|e| at(format!("{name}{e}")).is_file())
        })
    })
}
