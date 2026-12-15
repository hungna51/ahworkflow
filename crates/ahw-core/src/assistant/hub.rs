//! Who may touch a workflow while chats draft on it (G5d2 plan.md J4, J13, J16, J8).
//! `FlowHub` hands out the open `Editor` of a workflow (or a hidden one when its tab is closed),
//! remembers who last changed each key of it, and lets one merge at a time into a workflow.
//! `ChatFlow` is one chat's way in: it edits a draft and merges it on request.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use super::Redactor;
use super::draft::{Draft, DraftError, Summary};
use super::merge::{Blocked, BlockedBy, Key, Merged, Winner, Writer, changed_keys, merge};
use crate::actions::{self, Action, Actor};
use crate::change::Change;
use crate::command::{Command, CommandError, Editor};
use crate::context::Context;
use crate::model::{ModelError, Workflow};
use crate::types::PortTypes;
use serde_json::json;

/// How the undo step of a merge starts: `Trợ lý (<chat name>): gộp N thay đổi`.
pub const MERGE_LABEL: &str = "Trợ lý (";

/// Called inside the merge lock of a workflow, before the live workflow is read. For tests.
type Hook = Arc<dyn Fn(&Path) + Send + Sync>;

struct Entry {
    revision: u64,
    who: Writer,
    keys: Vec<Key>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct FlowHub {
    ctx: Context,
    types: PortTypes,
    open: Mutex<HashMap<PathBuf, Arc<Mutex<Editor>>>>,
    writers: Mutex<HashMap<PathBuf, Vec<Entry>>>,
    locks: Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>,
    hook: Mutex<Option<Hook>>,
}

impl FlowHub {
    pub fn new(ctx: Context, types: PortTypes) -> Arc<Self> {
        Arc::new(Self {
            ctx,
            types,
            open: Mutex::default(),
            writers: Mutex::default(),
            locks: Mutex::default(),
            hook: Mutex::default(),
        })
    }

    pub fn ctx(&self) -> &Context {
        &self.ctx
    }

    pub fn types(&self) -> &PortTypes {
        &self.types
    }

    /// The editor the screen has open for `dir`: edits and merges go through it.
    pub fn attach(&self, dir: &Path, editor: Arc<Mutex<Editor>>) {
        lock(&self.open).insert(dir.to_owned(), editor);
    }

    /// The tab closed.
    pub fn detach(&self, dir: &Path) {
        lock(&self.open).remove(dir);
    }

    /// The open editor of `dir`, or a hidden one opened for the caller to use and drop.
    pub fn editor_for(&self, dir: &Path) -> Result<Arc<Mutex<Editor>>, ModelError> {
        if let Some(e) = lock(&self.open).get(dir) {
            return Ok(Arc::clone(e));
        }
        let ed = Editor::open(dir, self.ctx.clone(), self.types.clone())?;
        Ok(Arc::new(Mutex::new(ed)))
    }

    fn dir_lock(&self, dir: &Path) -> Arc<Mutex<()>> {
        Arc::clone(lock(&self.locks).entry(dir.to_owned()).or_default())
    }

    #[doc(hidden)]
    pub fn set_merge_hook(&self, hook: impl Fn(&Path) + Send + Sync + 'static) {
        *lock(&self.hook) = Some(Arc::new(hook));
    }

    /// The live workflow as it is now.
    pub fn live(&self, dir: &Path) -> Result<Workflow, ModelError> {
        Ok(lock(&*self.editor_for(dir)?).workflow().clone())
    }

    /// An edit of the live workflow by the user or by a chat. Records who changed which keys.
    pub fn edit(&self, dir: &Path, who: Writer, cmd: Command) -> Result<(), CommandError> {
        let turn = self.dir_lock(dir);
        let _turn = lock(&turn);
        let editor = self.editor_for(dir)?;
        let mut ed = lock(&editor);
        let before = ed.workflow().clone();
        let actor = if who == Writer::User {
            Actor::User
        } else {
            Actor::Assistant
        };
        ed.as_actor(actor).apply(cmd)?;
        self.note(dir, who, &before, ed.workflow());
        Ok(())
    }

    fn note(&self, dir: &Path, who: Writer, before: &Workflow, after: &Workflow) {
        let keys = changed_keys(before, after);
        lock(&self.writers)
            .entry(dir.to_owned())
            .or_default()
            .push(Entry {
                revision: after.revision,
                who,
                keys,
            });
    }

    /// Who last changed `key` of `dir` after revision `base`; the user when nothing is known.
    pub fn writer_of(&self, dir: &Path, base: u64, key: &Key) -> Writer {
        let table = lock(&self.writers);
        let newest = table.get(dir).and_then(|entries| {
            entries
                .iter()
                .filter(|e| e.revision > base && e.keys.contains(key))
                .max_by_key(|e| e.revision)
        });
        newest.map_or(Writer::User, |e| e.who.clone())
    }

    /// Merges `draft` (made from `base`) into the live workflow of `dir` as one step labelled
    /// "Trợ lý (<name>): gộp N thay đổi". One merge at a time per workflow.
    pub fn merge(
        &self,
        dir: &Path,
        chat: &str,
        name: &str,
        base: &Workflow,
        draft: &Workflow,
    ) -> Result<Merged, Blocked> {
        let turn = self.dir_lock(dir);
        let _turn = lock(&turn);
        let hook = lock(&self.hook).clone();
        if let Some(h) = hook {
            h(dir);
        }
        let invalid = |reason: String| Blocked {
            by: BlockedBy::Invalid,
            reason,
        };
        let editor = self
            .editor_for(dir)
            .map_err(|e| invalid(format!("không mở được luồng để gộp ({e}); nháp vẫn còn")))?;
        let mut ed = lock(&editor);
        let live = ed.workflow().clone();
        let who = |k: &Key| self.writer_of(dir, base.revision, k);
        let merged = merge(base, &live, draft, &who, &self.types, Some(dir))?;
        let label = format!("{MERGE_LABEL}{name}): gộp {} thay đổi", merged.n_changes);
        let committed = ed
            .as_actor(Actor::Assistant)
            .commit_merged(merged.edits.clone(), &label);
        let rev = (live.revision, ed.workflow().revision);
        self.log_merge(dir, chat, rev, &merged, committed.as_ref().err());
        committed.map_err(|e| match e {
            CommandError::LockedElsewhere => Blocked {
                by: BlockedBy::Locked,
                reason: "một tiến trình khác đang chạy luồng này nên chưa gộp được; nháp vẫn còn"
                    .into(),
            },
            CommandError::JobsPending { blocks, jobs } => Blocked {
                by: BlockedBy::Jobs,
                reason: format!(
                    "còn {jobs} job chưa xong cần khối `{}`; nháp vẫn còn",
                    blocks.join("`, `")
                ),
            },
            other => invalid(format!("không ghi được: {other}; nháp vẫn còn")),
        })?;
        self.note(dir, Writer::Chat(chat.to_owned()), &live, ed.workflow());
        Ok(merged)
    }

    /// One `merge` line for the merge and one `conflict` line for each key both sides changed.
    /// A merge that changed nothing and settled nothing writes nothing. No value goes in.
    fn log_merge(
        &self,
        dir: &Path,
        chat: &str,
        (before, after): (u64, u64),
        merged: &Merged,
        failed: Option<&CommandError>,
    ) {
        let Some(log) = actions::log(&self.ctx) else {
            return;
        };
        if merged.edits.is_empty() && merged.conflicts.is_empty() {
            return;
        }
        let log = log.with_chat(chat);
        let target = format!(
            "workflow/{}",
            dir.file_name().unwrap_or_default().to_string_lossy()
        );
        let mut line = Action::now(
            Actor::Assistant,
            "merge",
            &target,
            &format!("gộp {} thay đổi", merged.n_changes),
        );
        (line.rev_before, line.rev_after) = (Some(before), Some(after));
        line.result = Some(json!({
            "n_changes": merged.n_changes,
            "conflicts": merged.conflicts.len(),
            "renamed": merged.renamed,
        }));
        if let Some(e) = failed {
            (line.ok, line.summary) = (false, e.to_string());
        }
        log.note(&line);
        if failed.is_some() {
            return;
        }
        let who = |w: &Writer| match w {
            Writer::User => "user".to_owned(),
            Writer::Chat(id) => id.clone(),
        };
        for c in &merged.conflicts {
            let me = Writer::Chat(chat.to_owned());
            let (winner, loser) = match c.winner {
                Winner::Draft => (&me, &c.live_writer),
                Winner::Live => (&c.live_writer, &me),
            };
            let mut line = Action::now(Actor::Assistant, "conflict", &target, "xung đột khi gộp");
            line.result = Some(json!({
                "key": c.key.describe(),
                "winner": who(winner),
                "loser": who(loser),
            }));
            log.note(&line);
        }
    }
}

/// What a chat's flow tools use (J8): the draft if the chat has one for the workflow, else the
/// live workflow. Every method names the workflow folder.
pub trait FlowAccess: Send + Sync {
    /// The workflow the chat sees: its draft, or the live one.
    fn workflow(&self, dir: &Path) -> Result<Workflow, String>;
    /// Runs an edit on the chat's draft of `dir`, making the draft on the first edit.
    fn apply(&self, dir: &Path, cmd: Command) -> Result<(), String> {
        self.apply_drag(dir, cmd, None).map(drop)
    }
    /// Like `apply`; edits with the same `drag` number in a row are one undo step.
    fn apply_drag(&self, dir: &Path, cmd: Command, drag: Option<u64>) -> Result<Change, String>;
    /// Sets the model of an `ai` block as one undo step, in the draft.
    fn assign_model(&self, dir: &Path, block: &str, model: &str) -> Result<(), String>;
    /// The workflow folders this chat has a draft of that is not merged yet.
    fn drafts(&self) -> Vec<PathBuf>;
    /// Undo in the draft only; the live history is the user's (J14).
    fn undo(&self, dir: &Path) -> Result<bool, String>;
    fn redo(&self, dir: &Path) -> Result<bool, String>;
    /// Merges the draft of `dir`, if any; `Ok(None)` when there is none.
    fn merge_now(&self, dir: &Path) -> Result<Option<Merged>, Blocked>;
    /// Throws the draft away; `false` when there was none.
    fn discard(&self, dir: &Path) -> bool;
}

/// One chat's drafts, one per workflow, kept in the chat's folder.
pub struct ChatFlow {
    hub: Arc<FlowHub>,
    session_dir: PathBuf,
    chat_id: String,
    chat_name: Mutex<String>,
    drafts: Mutex<Vec<Draft>>,
    redactor: Option<Arc<Redactor>>,
}

impl ChatFlow {
    /// The drafts the chat folder already holds (the app was closed and opened again) come back.
    pub fn open(
        hub: Arc<FlowHub>,
        session_dir: &Path,
        chat_id: &str,
        chat_name: &str,
    ) -> Result<Self, DraftError> {
        let mut drafts = Vec::new();
        if let Ok(entries) = std::fs::read_dir(session_dir) {
            let mut files: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    let n = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                    n == "draft.json" || (n.starts_with("draft-") && n.ends_with(".json"))
                })
                .collect();
            files.sort();
            for f in files {
                drafts.push(Draft::open(&f, hub.ctx().clone(), hub.types().clone())?);
            }
        }
        Ok(Self {
            hub,
            session_dir: session_dir.to_owned(),
            chat_id: chat_id.to_owned(),
            chat_name: Mutex::new(chat_name.to_owned()),
            drafts: Mutex::new(drafts),
            redactor: None,
        })
    }

    /// The draft files of this chat hide every key from now on.
    pub fn with_redactor(mut self, redactor: Arc<Redactor>) -> Self {
        let drafts = std::mem::take(&mut *lock(&self.drafts));
        *lock(&self.drafts) = drafts
            .into_iter()
            .map(|d| d.with_redactor(Arc::clone(&redactor)))
            .collect();
        self.redactor = Some(redactor);
        self
    }

    pub fn rename(&self, name: &str) {
        *lock(&self.chat_name) = name.to_owned();
        for d in lock(&self.drafts).iter_mut() {
            d.set_chat_name(name);
            let _ = d.save();
        }
    }

    /// `(workflow folder, number of changes, summary)` of each draft not merged yet.
    pub fn pending(&self) -> Vec<(PathBuf, usize, Summary)> {
        let drafts = lock(&self.drafts);
        drafts
            .iter()
            .map(|d| (d.workflow_dir().to_owned(), d.n_changes(), d.summary()))
            .collect()
    }

    /// Runs `f` on the draft of `dir`; the first edit makes the draft, kept only if `f` works.
    fn edit<T>(
        &self,
        dir: &Path,
        f: impl FnOnce(&mut Draft) -> Result<T, CommandError>,
    ) -> Result<T, String> {
        let mut drafts = lock(&self.drafts);
        if let Some(d) = drafts.iter_mut().find(|d| d.workflow_dir() == dir) {
            return f(d).map_err(|e| e.to_string());
        }
        let base = self.hub.live(dir).map_err(|e| e.to_string())?;
        let name = lock(&self.chat_name).clone();
        let path = self.next_path(&drafts);
        let mut d = Draft::new(
            path,
            dir.to_owned(),
            base,
            &name,
            self.hub.ctx().clone(),
            self.hub.types().clone(),
        );
        if let Some(r) = &self.redactor {
            d = d.with_redactor(Arc::clone(r));
        }
        let done = f(&mut d).map_err(|e| e.to_string())?;
        drafts.push(d);
        Ok(done)
    }

    fn next_path(&self, drafts: &[Draft]) -> PathBuf {
        let taken = |p: &PathBuf| drafts.iter().any(|d| d.path() == p);
        let first = self.session_dir.join("draft.json");
        if !taken(&first) {
            return first;
        }
        (2..)
            .map(|n| self.session_dir.join(format!("draft-{n}.json")))
            .find(|p| !taken(p))
            .expect("an unbounded range has a free name")
    }
}

impl FlowAccess for ChatFlow {
    fn workflow(&self, dir: &Path) -> Result<Workflow, String> {
        if let Some(d) = lock(&self.drafts).iter().find(|d| d.workflow_dir() == dir) {
            return Ok(d.workflow().clone());
        }
        self.hub.live(dir).map_err(|e| e.to_string())
    }

    fn apply_drag(&self, dir: &Path, cmd: Command, drag: Option<u64>) -> Result<Change, String> {
        self.edit(dir, |d| match drag {
            Some(n) => d.apply_drag(cmd, n),
            None => d.apply(cmd),
        })
    }

    fn assign_model(&self, dir: &Path, block: &str, model: &str) -> Result<(), String> {
        self.edit(dir, |d| d.assign_model(block, model))
    }

    fn drafts(&self) -> Vec<PathBuf> {
        let drafts = lock(&self.drafts);
        drafts.iter().map(|d| d.workflow_dir().to_owned()).collect()
    }

    fn undo(&self, dir: &Path) -> Result<bool, String> {
        match lock(&self.drafts)
            .iter_mut()
            .find(|d| d.workflow_dir() == dir)
        {
            Some(d) => d.undo().map_err(|e| e.to_string()),
            None => Err("cuộc này chưa sửa luồng việc nào để hoàn tác".into()),
        }
    }

    fn redo(&self, dir: &Path) -> Result<bool, String> {
        match lock(&self.drafts)
            .iter_mut()
            .find(|d| d.workflow_dir() == dir)
        {
            Some(d) => d.redo().map_err(|e| e.to_string()),
            None => Err("cuộc này chưa sửa luồng việc nào để làm lại".into()),
        }
    }

    fn merge_now(&self, dir: &Path) -> Result<Option<Merged>, Blocked> {
        let mut drafts = lock(&self.drafts);
        let Some(at) = drafts.iter().position(|d| d.workflow_dir() == dir) else {
            return Ok(None);
        };
        let name = lock(&self.chat_name).clone();
        let d = &drafts[at];
        let merged = self
            .hub
            .merge(dir, &self.chat_id, &name, d.base(), d.workflow())?;
        drafts.remove(at).remove_file();
        Ok(Some(merged))
    }

    fn discard(&self, dir: &Path) -> bool {
        let mut drafts = lock(&self.drafts);
        match drafts.iter().position(|d| d.workflow_dir() == dir) {
            Some(at) => {
                drafts.remove(at).remove_file();
                true
            }
            None => false,
        }
    }
}
