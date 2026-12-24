//! The bridge to the Claude Code the user installed (G19 batch 2). Claude Code is one more
//! engine of the assistant's `Agent` (`Agent::with_claude`); it is spoken to over its
//! `stream-json` control protocol. No sign-in file or setting of Claude Code is ever read.

mod cli;
pub(crate) mod diff;
pub mod guard;
pub(crate) mod protocol;
pub mod python;
pub mod warm;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use cli::{SystemCli, find, running, update, version};
pub use protocol::ask;

use crate::ai::provider::ToolSpec;
use crate::assistant::Level;
use crate::assistant::session::{SessionError, SessionEvent as E, SessionLog};

/// The oldest Claude Code the bridge works with.
const MIN_VERSION: (u64, u64, u64) = (2, 1, 337);
/// The end of an effort that also turns Ultracode on: "max+ultracode".
pub const ULTRA: &str = "+ultracode";
/// How long a handoff summary may be, in characters.
const HANDOFF_CHARS: usize = 6000;

/// One running Claude Code process.
pub trait Pipe: Send {
    /// Writes one line to its input.
    fn send(&mut self, line: &str) -> Result<(), String>;
    /// The next line of its output; `None` when none came within `wait`, an error when the
    /// process has closed its output.
    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String>;
}

/// Starts Claude Code; dropping the pipe ends the process.
pub trait Cli: Send + Sync {
    fn open(&self, args: &[String], cwd: &Path) -> Result<Box<dyn Pipe>, String>;

    /// [`Cli::open`] with extra environment variables. One that cannot set them does not
    /// start: an order session relies on them.
    fn open_with_env(
        &self,
        args: &[String],
        cwd: &Path,
        env: &[(String, String)],
    ) -> Result<Box<dyn Pipe>, String> {
        if env.is_empty() {
            self.open(args, cwd)
        } else {
            Err("không đặt được biến môi trường cho Claude Code".into())
        }
    }
}

/// The permission mode of Claude Code.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Ask,
    AcceptEdits,
    Plan,
    #[default]
    Auto,
}

impl Mode {
    /// The value of `--permission-mode`.
    pub fn flag(self) -> &'static str {
        match self {
            Mode::Ask => "default",
            Mode::AcceptEdits => "acceptEdits",
            Mode::Plan => "plan",
            Mode::Auto => "auto",
        }
    }
}

/// What a turn on Claude Code runs with.
#[derive(Clone)]
pub struct Engine {
    pub cli: Arc<dyn Cli>,
    pub model: Option<String>,
    /// A level of `--effort`, with [`ULTRA`] at its end when Ultracode is on.
    pub effort: Option<String>,
    pub mode: Mode,
    /// The folders Claude Code may work in; the first one is where a new session runs.
    pub dirs: Vec<PathBuf>,
}

/// A tool of an order session and how much it asks first.
#[derive(Debug, Clone)]
pub struct OrderTool {
    pub spec: ToolSpec,
    pub level: Level,
}

/// Runs one tool of an order session by name.
pub type OrderCall = dyn Fn(&str, &Value) -> Result<Value, String> + Send + Sync;

/// What makes a turn on Claude Code the turn of one order (G19 batch 3, see
/// `Agent::with_order`): the guard is [`guard::check_order`], and the only `mcp__ahw__` tools
/// are these.
#[derive(Clone)]
pub struct OrderSession {
    /// Extra environment variables of the process; the app points the Teams plugin's
    /// folders at empty ones.
    pub env: Vec<(String, String)>,
    pub tools: Vec<OrderTool>,
    /// Runs a tool of `tools`, after its card if it has one.
    pub call: Arc<OrderCall>,
}

/// Whether the text of `claude --version` names a version the bridge works with.
pub fn version_ok(text: &str) -> bool {
    let Some(word) = text.split_whitespace().next() else {
        return false;
    };
    let mut parts = word.split('.').map(|p| {
        let digits: String = p.chars().take_while(char::is_ascii_digit).collect();
        digits.parse::<u64>().ok()
    });
    match (parts.next(), parts.next(), parts.next()) {
        (Some(Some(a)), Some(Some(b)), Some(Some(c))) => (a, b, c) >= MIN_VERSION,
        _ => false,
    }
}

/// Hands the chat over to another engine: it gets a summary made from the log (no model is
/// called), not the messages themselves.
pub fn switch_engine(log: &SessionLog, engine: &str) -> Result<(), SessionError> {
    let events: Vec<E> = log.events()?.into_iter().map(|l| l.event).collect();
    let (old, from) = events
        .iter()
        .rev()
        .find_map(|e| match e {
            E::Summary { upto, text, .. } => Some((Some(text.as_str()), upto + 1)),
            _ => None,
        })
        .unwrap_or((None, 0));
    let lines: Vec<String> = events
        .get(from..)
        .unwrap_or(&[])
        .iter()
        .filter_map(|e| match e {
            E::User { text } => Some(format!("Người dùng: {text}")),
            E::Assistant { text, .. } if !text.is_empty() => Some(format!("Trợ lý: {text}")),
            E::ToolCall { tool, .. } => Some(format!("Trợ lý dùng công cụ {tool}")),
            _ => None,
        })
        .collect();
    if !lines.is_empty() {
        let text: Vec<&str> = old
            .into_iter()
            .chain(lines.iter().map(String::as_str))
            .collect();
        let text = text.join("\n");
        // The newest part is kept.
        let skip = text.chars().count().saturating_sub(HANDOFF_CHARS);
        log.append(&E::Summary {
            upto: events.len().saturating_sub(1),
            text: text.chars().skip(skip).collect(),
            tokens_in: 0,
            tokens_out: 0,
            cost: 0.0,
        })?;
    }
    log.append(&E::Engine {
        engine: engine.to_owned(),
    })
}

fn commands_file(data_dir: &Path) -> PathBuf {
    data_dir.join("assistant").join("claude-commands.json")
}

/// Keeps the `/` commands of the last session that started.
pub(crate) fn save_commands(data_dir: &Path, names: &[String]) {
    let path = commands_file(data_dir);
    let bytes = serde_json::to_vec(names).expect("names serialize");
    // Only the `/` menu reads it; a turn does not fail over it.
    let _ = std::fs::create_dir_all(data_dir.join("assistant"))
        .and_then(|()| crate::store::write_atomic(&path, &bytes));
}

/// The `/` commands and skills of Claude Code: those of the last session, else the names of
/// the user's own skills and commands on disk (names only, no file is read).
pub fn commands(data_dir: &Path) -> Vec<String> {
    let cached = std::fs::read(commands_file(data_dir))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok());
    if let Some(names) = cached {
        return names;
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    home.map_or_else(Vec::new, |h| {
        installed_commands(&Path::new(&h).join(".claude"))
    })
}

fn installed_commands(claude: &Path) -> Vec<String> {
    let entries = |dir: &str| {
        std::fs::read_dir(claude.join(dir))
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
    };
    let skills = entries("skills")
        .filter(|p| p.join("SKILL.md").is_file())
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
    let commands = entries("commands")
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .filter_map(|p| p.file_stem().map(|n| n.to_string_lossy().into_owned()));
    let mut names: Vec<String> = skills.chain(commands).collect();
    names.sort();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    #[test]
    fn installed_skills_and_commands_are_listed_by_name() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("skills/draw")).unwrap();
        std::fs::write(dir.path().join("skills/draw/SKILL.md"), "").unwrap();
        std::fs::create_dir_all(dir.path().join("commands")).unwrap();
        std::fs::write(dir.path().join("commands/ship.md"), "").unwrap();
        assert_eq!(super::installed_commands(dir.path()), ["draw", "ship"]);
    }
}
