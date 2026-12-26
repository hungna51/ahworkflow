//! What the panel adds to the assistant (G19): the queue of messages, attachments, skills behind
//! "/", files behind "@", the model picker and the panel's saved shape. No drawing in here.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

use ahw_core::ai::models::Models;
use ahw_core::ai::provider::ImagePart;
use ahw_core::assistant::inbox::Late;
use ahw_core::assistant::pool::{MAX_RUNNING, PoolError};
use ahw_core::assistant::prompt::ScreenContext;
use ahw_core::assistant::session::{Line, SessionEvent as E};
use ahw_core::assistant::{AssistantSettings, PANEL_MIN_WIDTH};
use ahw_core::claude::Mode;
use ahw_core::files::base64;
use ahw_core::order_chat::unbase64;

use super::claude::{self, Status, alias_of};
use super::{Assistant, coordinator_id, load_settings, lock, models_of, name_of};
use crate::strings::t;

/// The largest picture that is sent to a model.
pub const IMAGE_MAX: u64 = 5 * 1024 * 1024;
/// The largest other file that is copied into a chat.
pub const FILE_MAX: u64 = 20 * 1024 * 1024;
/// The most files the "@" list shows.
const MENTION_MAX: usize = 30;
/// The most folder entries one "@" search looks at.
const MENTION_VISITS: usize = 5000;
const MENTION_DEPTH: usize = 6;

/// Something attached to the message being written.
#[derive(Debug, Clone, PartialEq)]
pub struct Attach {
    pub name: String,
    pub data: AttachData,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AttachData {
    Image(ImagePart),
    /// Any other file, copied into the chat's folder when the message goes.
    File(PathBuf),
}

fn image_type(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        _ => None,
    }
}

fn too_big(name: &str, max: u64) -> String {
    t("assistant.too_big")
        .replace("{name}", name)
        .replace("{mb}", &(max / (1024 * 1024)).to_string())
}

/// The file the user picked.
pub fn attach_path(path: &Path) -> Result<Attach, String> {
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let size = std::fs::metadata(path)
        .map_err(|e| format!("{name}: {e}"))?
        .len();
    let data = match image_type(&name) {
        Some(media_type) => {
            if size > IMAGE_MAX {
                return Err(too_big(&name, IMAGE_MAX));
            }
            let bytes = std::fs::read(path).map_err(|e| format!("{name}: {e}"))?;
            AttachData::Image(ImagePart {
                media_type: media_type.to_owned(),
                data: base64(&bytes),
            })
        }
        None => {
            if size > FILE_MAX {
                return Err(too_big(&name, FILE_MAX));
            }
            AttachData::File(path.to_owned())
        }
    };
    Ok(Attach { name, data })
}

/// A picture pasted into the box: the web view hands over its type and base64 text.
pub fn attach_pasted(media_type: &str, data: String) -> Result<Attach, String> {
    let ext = match media_type {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/bmp" => "bmp",
        _ => return Err(t("assistant.bad_paste").to_owned()),
    };
    let name = format!("{}.{ext}", t("assistant.pasted_name"));
    let bytes = unbase64(&data).ok_or_else(|| t("assistant.bad_paste").to_owned())?;
    if bytes.len() as u64 > IMAGE_MAX {
        return Err(too_big(&name, IMAGE_MAX));
    }
    Ok(Attach {
        name,
        data: AttachData::Image(ImagePart {
            media_type: media_type.to_owned(),
            data,
        }),
    })
}

/// A message that waits for its chat to be free.
#[derive(Debug, Clone)]
pub struct Queued {
    pub key: u64,
    pub text: String,
    workflow: String,
    images: Vec<ImagePart>,
}

#[derive(Default)]
pub struct Queue {
    chats: HashMap<String, VecDeque<Queued>>,
    next: u64,
    /// Why the first message of a chat could not start; it is not tried again until the user
    /// does something.
    stuck: HashMap<String, String>,
    /// The settings the last turn of a chat started with: Claude Code keeps them while it runs.
    began: HashMap<String, Began>,
}

/// Model, effort, mode and folders.
type Began = (Option<String>, Option<String>, Mode, Vec<String>);

fn began(s: AssistantSettings) -> Began {
    (s.model, s.claude_effort, s.claude_mode, s.claude_dirs)
}

/// What choosing a model in the picker led to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picked {
    Done,
    /// The chat has messages of the other engine: the box asks first.
    Ask,
    /// Claude Code is not there: the guidance shows and the choice stays.
    Install,
}

fn words(e: PoolError) -> String {
    match e {
        PoolError::Full { max, .. } => t("assistant.full").replace("{max}", &max.to_string()),
        PoolError::Busy(_) => t("assistant.busy").to_owned(),
        other => other.to_string(),
    }
}

/// The skill a message asks for: it starts with "/name " (or is just "/name").
fn asked_skill<'a>(text: &str, known: &'a [(String, String)]) -> Option<&'a str> {
    let first = text.strip_prefix('/')?.split_whitespace().next()?;
    known
        .iter()
        .find(|(n, _)| n == first)
        .map(|(n, _)| n.as_str())
}

impl Assistant {
    fn skills_dir(&self) -> PathBuf {
        self.data_dir.join("assistant").join("skills")
    }

    /// The skills behind "/": (folder name, what its front matter says it does).
    pub fn skills(&self) -> Vec<(String, String)> {
        let dir = self.skills_dir();
        let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                let plain = name.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_'
                });
                let text = std::fs::read_to_string(e.path().join("SKILL.md")).ok()?;
                let about = text
                    .lines()
                    .find_map(|l| l.strip_prefix("description:"))
                    .map_or_else(
                        || t("assistant.skill_here").to_owned(),
                        |d| d.trim().chars().take(80).collect(),
                    );
                plain.then_some((name, about))
            })
            .collect();
        out.sort();
        out
    }

    /// The files behind "@": the workflow on screen first, then the data folder's text files,
    /// each as a path below the data folder, those that hold `query`.
    pub fn mentions(&self, workflow: &str, query: &str) -> Vec<String> {
        mention_files(&self.data_dir, workflow, query)
    }

    /// The models of the model list: (id, name).
    pub fn model_list(&self) -> Vec<(String, String)> {
        models_of(&self.ctx)
            .into_iter()
            .map(|m| (m.id, m.name))
            .collect()
    }

    /// The API models of the picker: (id, name, whose it is).
    pub fn api_models(&self) -> Vec<(String, String, String)> {
        super::picker::api_rows(&models_of(&self.ctx))
    }

    /// The model picker of the composer.
    pub fn set_model(&self, id: &str) -> Result<(), String> {
        let mut s = load_settings(&self.data_dir);
        s.model = Some(id.to_owned());
        s.save(&self.data_dir).map_err(|e| e.to_string())?;
        lock(&self.queue).stuck.clear();
        Ok(())
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// The model picker, for chat `chat` on screen.
    pub fn pick(&self, chat: &str, id: &str) -> Result<Picked, String> {
        if alias_of(id).is_some() {
            let hub = self.claude();
            // Not looked at yet: look now, so the first click is not lost.
            let status = hub.status().unwrap_or_else(|| hub.check());
            if !matches!(status, Status::Ready { .. }) {
                return Ok(Picked::Install);
            }
        }
        let engine = self.chat_engine(chat);
        // The coordinator stays on Claude Code, so there is nothing to carry over.
        let pinned = coordinator_id(&self.data_dir).as_deref() == Some(chat);
        if !pinned && engine.is_some_and(|e| e != claude::kind_of(id)) {
            return Ok(Picked::Ask);
        }
        self.set_model(id)?;
        Ok(Picked::Done)
    }

    /// The "/" list: Claude Code's commands and skills, or AHW's skills.
    pub fn slash_items(&self) -> Vec<(String, String)> {
        if self.claude_selected() {
            ahw_core::claude::commands(&self.data_dir)
                .into_iter()
                .map(|n| (n, String::new()))
                .collect()
        } else {
            self.skills()
        }
    }

    /// Saves whether the panel shows and how wide it is.
    pub fn save_panel(
        &self,
        open: Option<bool>,
        width: Option<u32>,
    ) -> Result<AssistantSettings, String> {
        let mut s = AssistantSettings::load(&self.data_dir).map_err(|e| e.to_string())?;
        s.panel_open = open.unwrap_or(s.panel_open);
        s.panel_width = width.unwrap_or(s.panel_width).max(PANEL_MIN_WIDTH);
        s.save(&self.data_dir).map_err(|e| e.to_string())?;
        Ok(s)
    }

    /// Whether the chosen model takes pictures.
    pub fn reads_images(&self) -> bool {
        let id = load_settings(&self.data_dir).model.unwrap_or_default();
        if alias_of(&id).is_some() {
            return true;
        }
        let models = self.ctx.service::<Models>("ai.models");
        models.is_some_and(|m| m.load_options().get(&id).is_some_and(|o| o.input_image))
    }

    /// One turn, with the skill the message asks for and the pictures.
    pub(super) fn start(
        &self,
        id: &str,
        text: &str,
        screen: ScreenContext,
        images: Vec<ImagePart>,
    ) -> Result<(), PoolError> {
        let first = !self
            .lines(id)
            .iter()
            .any(|l| matches!(l.event, E::User { .. }));
        let pinned = coordinator_id(&self.data_dir).as_deref() == Some(id);
        if first && !pinned && !lock(&self.names).contains_key(id) {
            // The name is what was typed, without the lines naming attached files.
            let marker = t("assistant.file_line")
                .split("{path}")
                .next()
                .unwrap_or_default();
            let typed = text.split(marker).next().unwrap_or_default().trim();
            let shown = if typed.is_empty() { text } else { typed };
            self.pool.rename(id, &name_of(&self.redactor(), shown));
        }
        let model = load_settings(&self.data_dir).model.unwrap_or_default();
        // The coordinator runs on Claude Code whatever the picker says.
        let engine = if pinned {
            "claude"
        } else {
            claude::kind_of(&model)
        };
        if !model.is_empty() || pinned {
            // Backstop of the box: a chat never goes to the other engine by itself.
            if self.needs_switch(id).is_some() {
                return Err(PoolError::Setup(t("assistant.switch_needed").to_owned()));
            }
            self.mark_engine(id, engine).map_err(PoolError::Setup)?;
        }
        let mut full = text.to_owned();
        let skill = if engine == "claude" {
            // The coordinator gets Teams text and opens no file.
            let (absolute, dirs) = if pinned {
                (text.to_owned(), Vec::new())
            } else {
                claude::absolute_paths(&self.data_dir, text)
            };
            full = absolute;
            lock(&self.claude().turns).insert(
                id.to_owned(),
                claude::Turn {
                    workflow: screen.workflow.clone(),
                    dirs,
                },
            );
            None
        } else {
            asked_skill(text, &self.skills()).map(str::to_owned)
        };
        match skill {
            Some(name) => lock(&self.turn_skill).insert(id.to_owned(), name),
            None => lock(&self.turn_skill).remove(id),
        };
        self.pool.start_turn_with(id, &full, Some(screen), images)?;
        let now = began(load_settings(&self.data_dir));
        lock(&self.queue).began.insert(id.to_owned(), now);
        Ok(())
    }

    /// Copies the attached files into the chat's folder; returns the lines that name them and
    /// the copies.
    fn copy_files(
        &self,
        id: &str,
        attached: &[Attach],
    ) -> Result<(Vec<String>, Vec<PathBuf>), String> {
        let rel = format!("assistant/sessions/{id}/files");
        let dir = self.data_dir.join(&rel);
        let (mut lines, mut made) = (Vec::new(), Vec::new());
        for a in attached {
            let AttachData::File(from) = &a.data else {
                continue;
            };
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let mut name = a.name.clone();
            let mut n = 1;
            while dir.join(&name).exists() {
                n += 1;
                name = format!("{n}-{}", a.name);
            }
            std::fs::copy(from, dir.join(&name)).map_err(|e| format!("{}: {e}", a.name))?;
            made.push(dir.join(&name));
            lines.push(t("assistant.file_line").replace("{path}", &format!("{rel}/{name}")));
        }
        Ok((lines, made))
    }

    /// The message of the composer. `true`: its turn started; `false`: it waits in the queue.
    /// An error keeps nothing, so the caller keeps the text and the attachments.
    pub fn post(
        &self,
        id: &str,
        text: &str,
        attached: &[Attach],
        workflow: &str,
    ) -> Result<bool, String> {
        let images: Vec<ImagePart> = attached
            .iter()
            .filter_map(|a| match &a.data {
                AttachData::Image(i) => Some(i.clone()),
                AttachData::File(_) => None,
            })
            .collect();
        if !images.is_empty() && !self.reads_images() {
            return Err(t("assistant.no_image_input").to_owned());
        }
        let (named, made) = self.copy_files(id, attached)?;
        let mut parts: Vec<&str> = Vec::new();
        if !text.is_empty() {
            parts.push(text);
        }
        parts.extend(named.iter().map(String::as_str));
        let mut full = parts.join("\n");
        if full.is_empty() {
            full = t("assistant.image_only").to_owned();
        }
        let waits = {
            let mut q = lock(&self.queue);
            q.stuck.remove(id);
            q.chats.get(id).is_some_and(|c| !c.is_empty())
        };
        let active = self.pool.active();
        let busy = active.len() >= MAX_RUNNING || active.iter().any(|(c, _)| c == id);
        let busy = busy || self.pool.resting(id);
        if !waits && !busy {
            let screen = ScreenContext {
                workflow: workflow.to_owned(),
                ..ScreenContext::default()
            };
            match self.start(id, &full, screen, images.clone()) {
                Ok(()) => return Ok(true),
                Err(PoolError::Full { .. } | PoolError::Busy(_)) => {}
                Err(e) => {
                    for f in made {
                        let _ = std::fs::remove_file(f);
                    }
                    return Err(words(e));
                }
            }
        }
        let key = {
            let mut q = lock(&self.queue);
            q.next += 1;
            q.next
        };
        if !waits && let Some(text) = self.said_while_busy(id, &full) {
            let late = Late {
                key,
                text,
                images: images.clone(),
                workflow: workflow.to_owned(),
            };
            if self.pool.tell(id, late) {
                return Ok(false);
            }
        }
        let mut q = lock(&self.queue);
        q.chats.entry(id.to_owned()).or_default().push_back(Queued {
            key,
            text: full,
            workflow: workflow.to_owned(),
            images,
        });
        Ok(false)
    }

    /// The messages of chat `id` that wait, in order.
    pub fn queued(&self, id: &str) -> Vec<(u64, String)> {
        let r = self.redactor();
        let mut out = self.pool.unread(id);
        if let Some(c) = lock(&self.queue).chats.get(id) {
            out.extend(c.iter().map(|m| (m.key, m.text.clone())));
        }
        for (_, text) in &mut out {
            *text = r.redact(text);
        }
        out
    }

    /// `text` as the turn that runs now can read it, or `None` when it has to wait for the end: a
    /// command, a file outside the folders the turn was given, the coordinator, an API model.
    fn said_while_busy(&self, id: &str, text: &str) -> Option<String> {
        let pinned = coordinator_id(&self.data_dir).as_deref() == Some(id);
        let resting = self.pool.resting(id);
        let command = text.starts_with('/') && !resting;
        if pinned || command || self.chat_engine(id) != Some("claude") || self.changed(id) {
            return None;
        }
        let (full, dirs) = claude::absolute_paths(&self.data_dir, text);
        let auto = load_settings(&self.data_dir).claude_mode == Mode::Auto;
        (dirs.is_empty() || auto).then_some(full)
    }

    /// Whether the user changed the model, the mode or the folders since the last turn of chat
    /// `id` began.
    fn changed(&self, id: &str) -> bool {
        let now = began(load_settings(&self.data_dir));
        (lock(&self.queue).began.get(id)).is_some_and(|b| *b != now)
    }

    /// Keeps `text` for the user, who sees why it did not go.
    pub(super) fn keep_waiting(&self, id: &str, text: String, why: String) {
        let mut q = lock(&self.queue);
        q.next += 1;
        let key = q.next;
        q.chats.entry(id.to_owned()).or_default().push_back(Queued {
            key,
            text,
            workflow: String::new(),
            images: Vec::new(),
        });
        q.stuck.insert(id.to_owned(), why);
    }

    pub fn drop_queued(&self, id: &str, key: u64) {
        self.pool.drop_unread(id, key);
        let mut q = lock(&self.queue);
        q.stuck.remove(id);
        if let Some(c) = q.chats.get_mut(id) {
            c.retain(|m| m.key != key);
        }
    }

    /// Why the queue of chat `id` stands still, if it does.
    pub fn stuck(&self, id: &str) -> Option<String> {
        let (stuck, waits) = {
            let q = lock(&self.queue);
            let waits = q.chats.get(id).is_some_and(|c| !c.is_empty());
            (q.stuck.get(id).cloned(), waits)
        };
        let for_jobs = || t("assistant.waits_for_jobs").to_owned();
        stuck.or_else(|| (waits && self.pool.resting(id) && self.changed(id)).then(for_jobs))
    }

    /// Sends the next message of every chat that is free, the oldest first. `true` when a
    /// turn started. Called by the polling loop, shown panel or not.
    pub fn pump(&self) -> bool {
        // What a turn ended without reading goes first.
        for (id, left) in self.pool.take_left() {
            let mut q = lock(&self.queue);
            let chat = q.chats.entry(id).or_default();
            for m in left.into_iter().rev() {
                chat.push_front(Queued {
                    key: m.key,
                    text: m.text,
                    workflow: m.workflow,
                    images: m.images,
                });
            }
        }
        let mut waiting: Vec<(String, Queued)> = {
            let q = lock(&self.queue);
            q.chats
                .iter()
                .filter(|(id, _)| !q.stuck.contains_key(*id))
                .filter_map(|(id, c)| c.front().map(|m| (id.clone(), m.clone())))
                .collect()
        };
        if waiting.is_empty() {
            return false;
        }
        waiting.sort_by_key(|(_, m)| m.key);
        let mut started = false;
        for (id, m) in waiting {
            let active = self.pool.active();
            if self.pool.resting(&id) || active.iter().any(|(c, _)| *c == id) {
                // The Claude Code that runs takes it.
                if let Some(text) = self.said_while_busy(&id, &m.text) {
                    let late = Late {
                        key: m.key,
                        text,
                        images: m.images.clone(),
                        workflow: m.workflow.clone(),
                    };
                    if self.pool.tell(&id, late)
                        && let Some(c) = lock(&self.queue).chats.get_mut(&id)
                    {
                        c.retain(|x| x.key != m.key);
                    }
                }
                continue;
            }
            if active.len() >= MAX_RUNNING {
                continue;
            }
            let screen = ScreenContext {
                workflow: m.workflow.clone(),
                ..ScreenContext::default()
            };
            let done = if !m.images.is_empty() && !self.reads_images() {
                Err(PoolError::Setup(t("assistant.no_image_input").to_owned()))
            } else {
                self.start(&id, &m.text, screen, m.images.clone())
            };
            let mut q = lock(&self.queue);
            match done {
                Ok(()) => {
                    started = true;
                    if let Some(c) = q.chats.get_mut(&id) {
                        c.retain(|x| x.key != m.key);
                    }
                }
                Err(PoolError::Full { .. } | PoolError::Busy(_)) => {}
                Err(e) => {
                    q.stuck.insert(id, words(e));
                }
            }
        }
        started
    }
}

/// The total tokens and USD of a chat.
pub fn usage(lines: &[Line]) -> (u64, f64) {
    lines.iter().fold((0, 0.0), |(n, usd), l| match &l.event {
        E::Assistant {
            tokens_in,
            tokens_out,
            cost,
            ..
        }
        | E::Summary {
            tokens_in,
            tokens_out,
            cost,
            ..
        } => (n + tokens_in + tokens_out, usd + cost),
        _ => (n, usd),
    })
}

/// `4210` as `4.210`.
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Names that may hold a key or the assistant's own settings; never listed.
fn private(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with('.')
        || ["secret", "key", "token", "credential", "password", "cookie"]
            .iter()
            .any(|w| n.contains(w))
        || matches!(
            n.as_str(),
            "settings.json" | "models.json" | "models-options.json"
        )
}

fn is_text(name: &str) -> bool {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    ext.is_some_and(|e| {
        [
            "txt", "md", "json", "jsonl", "csv", "log", "py", "toml", "yaml", "yml", "rs", "js",
            "ts", "html", "css", "xml", "ini", "dxf", "svg", "sql", "ps1",
        ]
        .contains(&e.as_str())
    })
}

/// See [`Assistant::mentions`]. Links are not followed, so nothing outside is reached.
pub fn mention_files(data_dir: &Path, workflow: &str, query: &str) -> Vec<String> {
    let needle = query.to_lowercase();
    let mut found = Vec::new();
    let mut visits = 0;
    let mut roots = Vec::new();
    let current = data_dir.join("workflows").join(workflow);
    if !workflow.is_empty() && !workflow.contains(['/', '\\', '.']) {
        roots.push(current.clone());
    }
    roots.push(data_dir.to_owned());
    for (i, root) in roots.iter().enumerate() {
        // Breadth first: the files near the top come first.
        let mut todo = VecDeque::from([(root.clone(), 0)]);
        while let Some((dir, depth)) = todo.pop_front() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            let mut entries: Vec<_> = entries.flatten().collect();
            entries.sort_by_key(std::fs::DirEntry::file_name);
            for e in entries {
                visits += 1;
                if visits > MENTION_VISITS || found.len() >= MENTION_MAX {
                    return found;
                }
                let name = e.file_name().to_string_lossy().into_owned();
                let Ok(kind) = e.file_type() else { continue };
                if kind.is_symlink() || private(&name) {
                    continue;
                }
                let path = e.path();
                if kind.is_dir() {
                    let skip = (dir == data_dir && name == "assistant")
                        // Already listed by the first root.
                        || (i > 0 && roots.len() > 1 && path == current);
                    if !skip && depth < MENTION_DEPTH {
                        todo.push_back((path, depth + 1));
                    }
                } else if is_text(&name) {
                    let rel = path.strip_prefix(data_dir).unwrap_or(&path);
                    let rel = rel.to_string_lossy().replace('\\', "/");
                    if rel.to_lowercase().contains(&needle) {
                        found.push(rel);
                    }
                }
            }
        }
    }
    found
}
