//! The action log: `actions.jsonl` in the data folder, one line per command that
//! changed (or tried to change) the user's data, by the user or by the assistant.
//! Append-only. A key value never goes in: callers pass fixed summaries only.
//! See `docs/specs/G5-khung-plugin-tro-ly/g5a-plan.md` section 4.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::context::{Context, Registration};
use crate::format::{Display, day_start};

/// Most lines one [`ActionLog::read`] returns.
pub const MAX_READ: usize = 500;
/// Warnings kept until someone takes them; a log that stays broken must not grow memory.
const MAX_WARNINGS: usize = 20;
const DAY_MS: u64 = 86_400_000;
const SERVICE: &str = "actions";

/// Who gave a command (written as `by`; at an `approval` block as the decider).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Actor {
    #[default]
    User,
    Assistant,
}

impl Actor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
        }
    }
}

/// One line of `actions.jsonl`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Action {
    pub time_ms: u64,
    pub by: Actor,
    /// The command, in snake case: `add_block`, `undo`, `assign_all`, `set_key`...
    pub command: String,
    /// What it acted on: `workflow/<folder>`, `model/<id>`, `key/<model id>`...
    pub target: String,
    pub summary: String,
    pub ok: bool,
    /// The revision of the workflow before and after a workflow edit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev_before: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev_after: Option<u64>,
    /// The assistant chat that gave the command; none for the user and for the first lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    /// What a merge or a conflict came to: numbers and names, never a value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
}

impl Action {
    /// An action that happened now and went well.
    pub fn now(by: Actor, command: &str, target: &str, summary: &str) -> Self {
        Self {
            time_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64),
            by,
            command: command.to_owned(),
            target: target.to_owned(),
            summary: summary.to_owned(),
            ok: true,
            rev_before: None,
            rev_after: None,
            chat: None,
            result: None,
        }
    }
}

/// The days `first_ms` to `last_ms` (both inclusive), as `display` cuts days.
#[derive(Debug, Clone, Copy)]
pub struct DayRange {
    pub first_ms: u64,
    pub last_ms: u64,
    pub display: Display,
}

/// What [`ActionLog::read`] keeps; the default keeps all.
#[derive(Debug, Clone, Copy, Default)]
pub struct Filter {
    pub by: Option<Actor>,
    pub days: Option<DayRange>,
}

impl Filter {
    fn keeps(&self, a: &Action) -> bool {
        self.by.is_none_or(|by| by == a.by)
            && self.days.is_none_or(|d| {
                a.time_ms >= day_start(d.first_ms, &d.display)
                    && a.time_ms < day_start(d.last_ms, &d.display) + DAY_MS
            })
    }
}

/// The log file and the warnings its failed writes left. Clones share the warnings.
#[derive(Debug, Clone)]
pub struct ActionLog {
    path: PathBuf,
    warnings: Arc<Mutex<Vec<String>>>,
}

impl ActionLog {
    pub fn open(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join("actions.jsonl"),
            warnings: Arc::default(),
        }
    }

    /// Appends one line, in one write.
    pub fn record(&self, action: &Action) -> io::Result<()> {
        let mut line = serde_json::to_string(action)?;
        line.push('\n');
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?
            .write_all(line.as_bytes())
    }

    /// Like [`Self::record`], but a failure only leaves a warning: losing the trace
    /// must not fail the command that already did its work.
    pub fn note(&self, action: &Action) {
        if let Err(e) = self.record(action) {
            let mut w = self.warnings.lock().unwrap_or_else(PoisonError::into_inner);
            if w.len() < MAX_WARNINGS {
                w.push(format!("Không ghi được nhật ký thao tác: {e}"));
            }
        }
    }

    /// The warnings of failed writes since the last call.
    pub fn take_warnings(&self) -> Vec<String> {
        let mut w = self.warnings.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *w)
    }

    /// Newest first, at most [`MAX_READ`] lines that pass `filter`. A missing file is an
    /// empty log; a line that does not parse (cut short by a crash) is skipped.
    // shortcut: reads the whole file and the file never rotates; rotate when it is too big to read.
    pub fn read(&self, filter: &Filter) -> Vec<Action> {
        let Ok(bytes) = fs::read(&self.path) else {
            return Vec::new();
        };
        String::from_utf8_lossy(&bytes)
            .lines()
            .rev()
            .filter_map(|l| serde_json::from_str::<Action>(l).ok())
            .filter(|a| filter.keeps(a))
            .take(MAX_READ)
            .collect()
    }
}

/// The log as one assistant chat writes it: every line is the assistant's and names the chat.
/// The signatures of [`ActionLog::record`] and [`Actor`] stay as they were; a user's line
/// never goes through here, so it has no `chat` and is the same bytes as before.
#[derive(Debug, Clone)]
pub struct ChatLog {
    log: ActionLog,
    chat: String,
}

impl ChatLog {
    fn stamp(&self, action: &Action) -> Action {
        Action {
            by: Actor::Assistant,
            chat: Some(self.chat.clone()),
            ..action.clone()
        }
    }

    pub fn record(&self, action: &Action) -> io::Result<()> {
        self.log.record(&self.stamp(action))
    }

    pub fn note(&self, action: &Action) {
        self.log.note(&self.stamp(action));
    }
}

impl ActionLog {
    /// The same file, written as chat `chat`.
    pub fn with_chat(&self, chat: &str) -> ChatLog {
        ChatLog {
            log: self.clone(),
            chat: chat.to_owned(),
        }
    }
}

/// Makes `log` the log of every command that runs with `ctx`.
pub fn provide(ctx: &Context, log: ActionLog) -> Registration {
    ctx.provide(SERVICE, log)
}

pub fn log(ctx: &Context) -> Option<Arc<ActionLog>> {
    ctx.service(SERVICE)
}

/// Records `action` in the log of `ctx`; none provided means none kept.
pub fn note(ctx: &Context, action: &Action) {
    if let Some(log) = log(ctx) {
        log.note(action);
    }
}
