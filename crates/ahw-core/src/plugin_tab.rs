//! A plugin tab: run the tab's command, read the JSON it prints and check it is
//! one of the three views the app can draw. See `g5b-plan.md` D6 and section 2.

use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::plugin::run_child;

/// Longest a tab command may run.
pub const TIMEOUT: Duration = Duration::from_secs(30);
/// Rows (or list items) kept; the rest are cut and `truncated` says so.
pub const MAX_ROWS: usize = 500;
/// Bytes of text kept in a `text` view.
pub const MAX_TEXT: usize = 1 << 20;
// shortcut: the whole stdout is read into memory before the check; over this it is refused. Stream it if a plugin needs more.
const MAX_STDOUT: usize = 8 << 20;
const MAX_STDERR: usize = 2000;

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
    let (program, args) = command
        .split_first()
        .ok_or_else(|| TabError::Start("the tab has no command".into()))?;
    let program = resolve(plugin_dir, program);
    let (status, stdout, stderr) = run_child(
        &program,
        args,
        std::iter::empty::<(&str, &str)>(),
        plugin_dir,
        "{}".to_owned(),
        timeout,
    )
    .map_err(TabError::Start)?;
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

fn parse(v: &Value, plugin_dir: &Path) -> Result<TabView, TabError> {
    let shape = |m: String| TabError::Shape(m);
    let obj = v.as_object().ok_or_else(|| shape("not an object".into()))?;
    let view = obj
        .get("view")
        .and_then(Value::as_str)
        .ok_or_else(|| shape("no `view`".into()))?;
    let mut truncated = false;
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
                let r = strings(Some(r), "a row")?;
                if r.len() != columns.len() {
                    return Err(shape(format!(
                        "row {} has {} cells but there are {} columns",
                        i + 1,
                        r.len(),
                        columns.len()
                    )));
                }
                out.push(r);
            }
            if out.len() > MAX_ROWS {
                out.truncate(MAX_ROWS);
                truncated = true;
            }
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
        other => return Err(shape(format!("unknown view `{other}`"))),
    };
    let actions = obj
        .get("actions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let label = a.get("label")?.as_str()?.to_owned();
            let command: Vec<String> = a
                .get("command")?
                .as_array()?
                .iter()
                .map(|c| c.as_str().map(str::to_owned))
                .collect::<Option<_>>()?;
            program_ok(plugin_dir, command.first()?).then_some(Action { label, command })
        })
        .collect();
    Ok(TabView {
        body,
        actions,
        truncated,
    })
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
