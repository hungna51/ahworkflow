//! The chat log: `assistant/sessions/<id>/events.jsonl`, append-only, the source of truth
//! (plan.md H6). The history sent to the model is derived from it by [`replay`].

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Redactor;
use crate::ai::provider::{ImagePart, Message, ToolCall};
use crate::files::base64;
use crate::order_chat::unbase64;

/// Picture types a chat keeps: (MIME type, file extension).
const IMAGE_TYPES: &[(&str, &str)] = &[
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
    ("image/bmp", "bmp"),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SessionEvent {
    User {
        text: String,
    },
    /// The pictures of the `User` line that follows: file names in the chat's `files/`.
    Images {
        files: Vec<String>,
    },
    /// The screen context of one turn; replayed for display, never sent again.
    Context {
        workflow: String,
        selected: String,
        failing: Vec<String>,
    },
    Assistant {
        text: String,
        tokens_in: u64,
        tokens_out: u64,
        cost: f64,
    },
    ToolCall {
        id: String,
        tool: String,
        args: Value,
        level: String,
    },
    /// A confirmation card: `state` is `asked`, `approved`, `denied` or `timeout`.
    Confirm {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tool: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        summary: Option<String>,
        state: String,
    },
    ToolResult {
        id: String,
        ok: bool,
        summary: String,
    },
    Error {
        text: String,
    },
    /// The user pressed Stop.
    Cancelled,
    /// The chat up to event number `upto` (from 0, counting every line) in words, written
    /// when the chat grew long (G5d2 plan.md J10). The lines before it stay in the file.
    Summary {
        upto: usize,
        text: String,
        tokens_in: u64,
        tokens_out: u64,
        cost: f64,
    },
    /// A line for the person reading the chat; never sent to the model.
    SystemNote {
        text: String,
    },
    /// The Claude Code session behind the chat, written once a turn (G19).
    ClaudeSession {
        session: String,
        /// The folder it was made in; it is resumed from there.
        cwd: String,
        /// The model picked, empty for Claude Code's own default.
        model: String,
        /// The last call to the model.
        at_ms: u64,
        /// How long its cache lives; 0 when unknown.
        ttl_min: u64,
        /// What Claude Code says the whole session has cost.
        total_cost: f64,
    },
    /// What an edit of Claude Code changes, under the call `id`; lines start with `-`, `+`
    /// or a space.
    Diff {
        id: String,
        path: String,
        lines: Vec<String>,
    },
    /// The questions of the `ask_user` call `id` as their card showed them, with the pictures
    /// kept in `files/`. For showing the chat again; never sent to the model.
    AskPictures {
        id: String,
        questions: Value,
    },
    /// Claude Code refused the turn for the usage limit, which opens again at this time.
    Limit {
        resets_ms: u64,
    },
    /// The chat went over to another engine (`ahw` or `claude`).
    Engine {
        engine: String,
    },
}

/// One line of the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub time_ms: u64,
    #[serde(flatten)]
    pub event: SessionEvent,
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("cannot read or write {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path} line {line} is not a chat event: {source}")]
    Parse {
        path: PathBuf,
        line: usize,
        source: serde_json::Error,
    },
    #[error("no chat `{0}`")]
    NotFound(String),
    #[error("ảnh đính kèm không đọc được ({0})")]
    BadImage(String),
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// One chat. Several handles on the same directory append to the same file.
#[derive(Clone)]
pub struct SessionLog {
    dir: PathBuf,
    redactor: Option<Arc<Redactor>>,
}

impl SessionLog {
    pub fn open(dir: impl Into<PathBuf>) -> Result<Self, SessionError> {
        let dir = dir.into();
        fs::create_dir_all(&dir).map_err(|source| SessionError::Io {
            path: dir.clone(),
            source,
        })?;
        Ok(Self {
            dir,
            redactor: None,
        })
    }

    /// Every string written from now on passes through `redactor` (plan.md H8).
    pub fn with_redactor(mut self, redactor: Arc<Redactor>) -> Self {
        self.redactor = Some(redactor);
        self
    }

    pub fn id(&self) -> &str {
        self.dir.file_name().and_then(|n| n.to_str()).unwrap_or("")
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn file(&self) -> PathBuf {
        self.dir.join("events.jsonl")
    }

    pub fn append(&self, event: &SessionEvent) -> Result<(), SessionError> {
        let mut value = serde_json::to_value(Line {
            time_ms: now_ms(),
            event: event.clone(),
        })
        .expect("event serializes");
        if let Some(r) = &self.redactor {
            mask(&mut value, r);
        }
        let mut line = value.to_string();
        line.push('\n');
        let path = self.file();
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut f| f.write_all(line.as_bytes()))
            .map_err(|source| SessionError::Io { path, source })
    }

    /// When it was last written to; `None` for an empty chat.
    pub fn changed(&self) -> Option<SystemTime> {
        fs::metadata(self.file()).ok()?.modified().ok()
    }

    /// Every line; a missing file is an empty chat.
    pub fn events(&self) -> Result<Vec<Line>, SessionError> {
        let path = self.file();
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => return Err(SessionError::Io { path, source }),
        };
        text.lines()
            .enumerate()
            .map(|(n, l)| {
                serde_json::from_str(l).map_err(|source| SessionError::Parse {
                    path: path.clone(),
                    line: n + 1,
                    source,
                })
            })
            .collect()
    }

    pub(crate) fn files_dir(&self) -> PathBuf {
        self.dir.join("files")
    }

    /// The picture `name` of the chat's `files/` as a `data:` address for an `<img>`.
    pub fn picture_url(&self, name: &str) -> Option<String> {
        let (stem, ext) = name.split_once('.')?;
        if stem.is_empty() || !stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return None;
        }
        let media = match ext {
            "svg" => "image/svg+xml",
            _ => IMAGE_TYPES.iter().find(|(_, e)| *e == ext)?.0,
        };
        let mut bytes = fs::read(self.files_dir().join(name)).ok()?;
        // A drawing kept by an earlier build may have no size of its own.
        if ext == "svg" {
            bytes = super::picture::sized(&String::from_utf8_lossy(&bytes)).into_bytes();
        }
        Some(format!("data:{media};base64,{}", base64(&bytes)))
    }

    /// Writes the pictures under `files/` and returns their names for an `Images` line.
    pub fn save_images(&self, images: &[ImagePart]) -> Result<Vec<String>, SessionError> {
        let dir = self.files_dir();
        let io = |path: &Path, source| SessionError::Io {
            path: path.to_owned(),
            source,
        };
        fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
        let ms = now_ms();
        let mut n = 0;
        images
            .iter()
            .map(|image| {
                let ext = IMAGE_TYPES.iter().find(|(m, _)| *m == image.media_type);
                let (Some((_, ext)), Some(bytes)) = (ext, unbase64(&image.data)) else {
                    return Err(SessionError::BadImage(image.media_type.clone()));
                };
                let (name, path) = loop {
                    let name = format!("{ms:013}-{n:03}.{ext}");
                    let path = dir.join(&name);
                    n += 1;
                    if !path.exists() {
                        break (name, path);
                    }
                };
                fs::write(&path, bytes).map_err(|e| io(&path, e))?;
                Ok(name)
            })
            .collect()
    }

    /// The newest summary and the messages after it, derived from the file.
    pub fn compacted(&self) -> Result<(Option<String>, Vec<Message>), SessionError> {
        let events: Vec<SessionEvent> = self.events()?.into_iter().map(|l| l.event).collect();
        Ok(compacted_with(&events, Some(&self.files_dir())))
    }

    /// The history to send the model, derived from the file.
    pub fn history(&self) -> Result<Vec<Message>, SessionError> {
        let events: Vec<SessionEvent> = self.events()?.into_iter().map(|l| l.event).collect();
        Ok(replay_with(&events, Some(&self.files_dir())))
    }
}

fn mask(value: &mut Value, r: &Redactor) {
    match value {
        Value::String(s) => *s = r.redact(s),
        Value::Array(a) => a.iter_mut().for_each(|v| mask(v, r)),
        Value::Object(o) => o.values_mut().for_each(|v| mask(v, r)),
        _ => {}
    }
}

/// The messages a chat's events stand for. `Context`, `Confirm`, `Error` and `Cancelled`
/// are for display and are not sent again. Pictures are left out: only a [`SessionLog`] knows
/// where their files are.
pub fn replay(events: &[SessionEvent]) -> Vec<Message> {
    replay_with(events, None)
}

/// The picture in `dir` called `name`; `None` when it is not a plain picture file there.
fn load_image(dir: &Path, name: &str) -> Option<ImagePart> {
    let (stem, ext) = name.split_once('.')?;
    let plain = !stem.is_empty() && stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let (media_type, _) = IMAGE_TYPES.iter().find(|(_, e)| *e == ext)?;
    let bytes = plain.then(|| fs::read(dir.join(name)).ok()).flatten()?;
    Some(ImagePart {
        media_type: (*media_type).to_owned(),
        data: base64(&bytes),
    })
}

fn replay_with(events: &[SessionEvent], files: Option<&Path>) -> Vec<Message> {
    let mut out: Vec<Message> = Vec::new();
    // The pictures waiting for their `User` line.
    let mut pictures: &[String] = &[];
    for e in events {
        match e {
            SessionEvent::Images { files } => pictures = files,
            SessionEvent::Error { .. } | SessionEvent::Cancelled => pictures = &[],
            SessionEvent::User { text } => {
                let names = std::mem::take(&mut pictures);
                let images: Vec<_> = files.map_or_else(Vec::new, |dir| {
                    names.iter().filter_map(|n| load_image(dir, n)).collect()
                });
                out.push(if images.is_empty() {
                    Message::User(text.clone())
                } else {
                    Message::UserParts {
                        text: text.clone(),
                        images,
                    }
                });
            }
            SessionEvent::Assistant { text, .. } => out.push(Message::Assistant {
                text: text.clone(),
                tool_calls: Vec::new(),
            }),
            SessionEvent::ToolCall { id, tool, args, .. } => {
                let call = ToolCall {
                    id: id.clone(),
                    name: tool.clone(),
                    input: args.clone(),
                };
                match out.last_mut() {
                    Some(Message::Assistant { tool_calls, .. }) => tool_calls.push(call),
                    _ => out.push(Message::Assistant {
                        text: String::new(),
                        tool_calls: vec![call],
                    }),
                }
            }
            SessionEvent::ToolResult { id, summary, .. } => out.push(Message::Tool {
                id: id.clone(),
                content: summary.clone(),
            }),
            _ => {}
        }
    }
    out
}

/// The newest summary, and the messages of the events after the last one it covers. Without
/// a summary this is [`replay`] of every event.
pub fn replay_compacted(events: &[SessionEvent]) -> (Option<String>, Vec<Message>) {
    compacted_with(events, None)
}

fn compacted_with(events: &[SessionEvent], files: Option<&Path>) -> (Option<String>, Vec<Message>) {
    let last = events.iter().enumerate().rev().find_map(|(i, e)| match e {
        SessionEvent::Summary { upto, text, .. } => Some((i, *upto, text.clone())),
        _ => None,
    });
    match last {
        Some((_, upto, text)) => (
            Some(text),
            replay_with(events.get(upto + 1..).unwrap_or(&[]), files),
        ),
        None => (None, replay_with(events, files)),
    }
}

/// A chat in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionInfo {
    pub id: String,
    /// The first message, cut to 60 characters.
    pub title: String,
    pub time_ms: u64,
}

/// The chats under `<data>/assistant/sessions/`.
pub struct Sessions {
    root: PathBuf,
    redactor: Option<Arc<Redactor>>,
}

impl Sessions {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            root: data_dir.join("assistant").join("sessions"),
            redactor: None,
        }
    }

    pub fn with_redactor(mut self, redactor: Arc<Redactor>) -> Self {
        self.redactor = Some(redactor);
        self
    }

    fn log(&self, id: &str) -> Result<SessionLog, SessionError> {
        let log = SessionLog::open(self.root.join(id))?;
        Ok(match &self.redactor {
            Some(r) => log.with_redactor(Arc::clone(r)),
            None => log,
        })
    }

    /// "Chat mới": a new directory; ids sort by creation time.
    pub fn create(&self) -> Result<SessionLog, SessionError> {
        let ms = now_ms();
        let id = (0..)
            .map(|n| format!("{ms:013}-{n:03}"))
            .find(|id| !self.root.join(id).exists())
            .expect("an unused id");
        self.log(&id)
    }

    /// An existing chat to carry on.
    pub fn open(&self, id: &str) -> Result<SessionLog, SessionError> {
        let plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if !plain || !self.root.join(id).is_dir() {
            return Err(SessionError::NotFound(id.to_owned()));
        }
        self.log(id)
    }

    /// Tokens and USD of every turn and every summary in every chat: the assistant's line of
    /// the cost report. Each line keeps the price it was made at.
    pub fn cost(&self) -> Result<crate::ai::cost::Cost, SessionError> {
        let mut total = crate::ai::cost::Cost::default();
        for (_, c) in self.cost_by_chat()? {
            total.tokens_in += c.tokens_in;
            total.tokens_out += c.tokens_out;
            total.usd += c.usd;
        }
        Ok(total)
    }

    /// [`Self::cost`] split by chat, newest chat first.
    pub fn cost_by_chat(&self) -> Result<Vec<(SessionInfo, crate::ai::cost::Cost)>, SessionError> {
        self.list()?
            .into_iter()
            .map(|info| {
                let mut total = crate::ai::cost::Cost::default();
                for line in self.open(&info.id)?.events()? {
                    if let SessionEvent::Assistant {
                        tokens_in,
                        tokens_out,
                        cost,
                        ..
                    }
                    | SessionEvent::Summary {
                        tokens_in,
                        tokens_out,
                        cost,
                        ..
                    } = line.event
                    {
                        total.tokens_in += tokens_in;
                        total.tokens_out += tokens_out;
                        total.usd += cost;
                    }
                }
                Ok((info, total))
            })
            .collect()
    }

    /// Newest first.
    pub fn list(&self) -> Result<Vec<SessionInfo>, SessionError> {
        let entries = match fs::read_dir(&self.root) {
            Ok(e) => e,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => {
                return Err(SessionError::Io {
                    path: self.root.clone(),
                    source,
                });
            }
        };
        let mut ids: Vec<String> = entries
            .filter_map(Result::ok)
            .filter(|e| e.path().is_dir())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        ids.sort_by(|a, b| b.cmp(a));
        ids.into_iter()
            .map(|id| {
                let title = self
                    .open(&id)?
                    .events()?
                    .into_iter()
                    .find_map(|l| match l.event {
                        SessionEvent::User { text } => Some(text.chars().take(60).collect()),
                        _ => None,
                    })
                    .unwrap_or_default();
                let time_ms = id
                    .split('-')
                    .next()
                    .and_then(|t| t.parse().ok())
                    .unwrap_or(0);
                Ok(SessionInfo { id, title, time_ms })
            })
            .collect()
    }
}
