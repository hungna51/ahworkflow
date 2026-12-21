//! Jobs that wait for their plugin's listener (G7 plan K5, K10, K11, K17): at a wait block,
//! or at an ordinary block of the plugin that asked to wait with exit code 75.

use std::collections::BTreeMap;

use super::*;
use crate::listen::Listener;
use crate::plugin;

/// `state/parked/<block>/<job>.json`. The job stays inflight meanwhile, like one waiting
/// for approval; it has its own folder so `Engine::pending` does not list it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Parked {
    /// What the listener resumes it by: the job id at a wait block, else the key the
    /// block gave, which several jobs can share.
    pub key: String,
    pub reason: String,
    pub since_ms: u64,
}

/// A job waiting for its plugin's listener, for a viewer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParkedJob {
    pub block: String,
    pub job: String,
    /// What the plugin said it waits for; the wait block's name when it said nothing.
    pub reason: String,
    pub since_ms: u64,
}

/// The jobs waiting for a plugin in the workflow in `dir`, oldest first; read from disk, so
/// a viewer needs no engine. They are not in [`pending_in`]: no person decides them.
pub fn parked_in(dir: &Path) -> Vec<ParkedJob> {
    let mut all = Vec::new();
    let blocks = fs::read_dir(dir.join("state/parked"));
    for block in blocks.into_iter().flatten().flatten() {
        for f in fs::read_dir(block.path()).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let parked = fs::read(f.path()).ok();
            let parked: Option<Parked> = parked.and_then(|b| serde_json::from_slice(&b).ok());
            if let (Some(job), Some(p)) = (name.strip_suffix(".json"), parked) {
                all.push(ParkedJob {
                    block: block.file_name().to_string_lossy().into_owned(),
                    job: job.to_owned(),
                    reason: p.reason,
                    since_ms: p.since_ms,
                });
            }
        }
    }
    all.sort_by(|a, b| (a.since_ms, &a.job).cmp(&(b.since_ms, &b.job)));
    all
}

/// The jobs of one plugin the listener was told to wait for: (block, job) to key.
pub(super) type Waits = BTreeMap<(String, String), String>;

impl Engine {
    pub(super) fn parked_path(&self, block: &str, job: &str) -> PathBuf {
        (self.dir.join("state/parked").join(block)).join(format!("{job}.json"))
    }

    pub(super) fn is_parked(&self, block: &str, job: &str) -> bool {
        self.parked_path(block, job).exists()
    }

    pub(super) fn is_wait_block(&self, b: &Block) -> bool {
        plugin::block_meta(&self.ctx, &b.kind).is_some_and(|m| m.wait)
    }

    /// Marks `job` as waiting at `block` under `key`. The listener task finds the mark and
    /// sends `wait`; with no listener running it is sent when one starts (spec item 19).
    pub(super) fn park_plugin(
        &self,
        block: &str,
        job: &str,
        key: &str,
        reason: &str,
    ) -> Result<(), EngineError> {
        let since_ms = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let (key, reason) = (key.to_owned(), reason.to_owned());
        let mark = self.parked_path(block, job);
        fs::create_dir_all(mark.parent().expect("parked file has a folder"))?;
        let parked = Parked {
            key,
            reason: reason.clone(),
            since_ms,
        };
        write_atomic(&mark, &serde_json::to_vec(&parked)?)?;
        self.emit(job, block, EventKind::AwaitingPlugin { reason })
    }

    /// A job taken at a wait block runs nothing: it parks under its own id (spec item 16).
    pub(super) fn park_at_wait(&self, b: &Block, job: &str) -> Result<(), EngineError> {
        self.emit(job, &b.id, EventKind::Started)?;
        let name = if b.title.is_empty() { &b.id } else { &b.title };
        self.park_plugin(&b.id, job, job, name)
    }

    /// Every job parked at a block of `plugin` in the workflow now.
    pub(super) fn parked_of(&self, plugin: &str) -> BTreeMap<(String, String), Parked> {
        let wf = self.current();
        let ours = wf
            .blocks
            .iter()
            .filter(|b| plugin::block_meta(&self.ctx, &b.kind).is_some_and(|m| m.plugin == plugin));
        let mut all = BTreeMap::new();
        for b in ours {
            let marks = fs::read_dir(self.dir.join("state/parked").join(&b.id));
            for f in marks.into_iter().flatten().flatten() {
                let name = f.file_name().to_string_lossy().into_owned();
                let parked = fs::read(f.path()).ok();
                let parked = parked.and_then(|b| serde_json::from_slice(&b).ok());
                if let (Some(job), Some(parked)) = (name.strip_suffix(".json"), parked) {
                    all.insert((b.id.clone(), job.to_owned()), parked);
                }
            }
        }
        all
    }

    /// Brings the listener up to date with the parked jobs: `wait` for each one it was not
    /// told, `cancel` for each key whose jobs are gone without a `resume` (spec items 16,
    /// 20). With `told` empty, as at a start, that is every parked job (item 43).
    pub(super) fn sync_waits(&self, plugin: &str, l: &Listener, told: &mut Waits) {
        let parked = self.parked_of(plugin);
        for ((block, job), p) in &parked {
            if told.contains_key(&(block.clone(), job.clone())) {
                continue;
            }
            let inputs = read_inputs(&self.workspace(block, job).join("in")).unwrap_or_default();
            let wait =
                serde_json::json!({ "key": p.key, "block": block, "job": job, "inputs": inputs });
            if l.send(&serde_json::json!({ "wait": wait })) {
                told.insert((block.clone(), job.clone()), p.key.clone());
            }
        }
        let gone: Vec<_> = (told.keys().filter(|k| !parked.contains_key(*k)).cloned()).collect();
        let mut cancelled = BTreeSet::new();
        for at in gone {
            let key = told.remove(&at).unwrap_or_default();
            // A key shared by several jobs is cancelled when the last of them is.
            if !parked.values().any(|p| p.key == key) && cancelled.insert(key.clone()) {
                l.send(&serde_json::json!({ "cancel": key }));
            }
        }
    }

    /// A `resume` line: every job parked under its key at a block of `plugin` goes on
    /// (spec items 17, 18, 21). Each mark is taken by renaming it, so a job resumes once.
    pub(super) fn on_resume(
        &self,
        plugin: &str,
        plugin_dir: &Path,
        l: &Listener,
        spec: &Value,
        told: &mut Waits,
    ) {
        let key = spec["key"].as_str().unwrap_or_default();
        let mut found = false;
        for ((block, job), p) in self.parked_of(plugin) {
            let mark = self.parked_path(&block, &job);
            let claim = mark.with_extension("resuming");
            if p.key != key || fs::rename(&mark, &claim).is_err() {
                continue;
            }
            found = true;
            told.remove(&(block.clone(), job.clone()));
            if let Err(e) = self.resume_parked(&block, &job, plugin_dir, spec) {
                l.note(&format!("job {job} could not go on at `{block}`: {e}"));
            }
            let _ = fs::remove_file(&claim);
        }
        if !found {
            l.note(&format!(
                "ignored a resume for `{key}`: no job waits under that key"
            ));
        }
    }

    /// Lets one parked job go on. At a wait block the outputs of the `resume` line are the
    /// block's outputs and the job is handed on; at any other block the job goes back to
    /// the queue and the block runs it again. An `error`, or an output the block does not
    /// have, fails the job there as a failed run would (spec items 17, 45).
    fn resume_parked(
        &self,
        block: &str,
        job: &str,
        plugin_dir: &Path,
        spec: &Value,
    ) -> Result<(), EngineError> {
        let wf = self.workflow_for(job)?;
        let b = block_in(&wf, block)?;
        let q = self.queue(block)?;
        let outcome = match spec["error"].as_str() {
            Some(error) => Err(error.to_owned()),
            None if self.is_wait_block(b) => {
                self.write_outputs(b, job, plugin_dir, &spec["outputs"])
            }
            None => Ok(()),
        };
        match outcome {
            Ok(()) if self.is_wait_block(b) => {
                self.emit(job, block, EventKind::Resumed { rerun: false })?;
                self.finish(&wf, block, &q, job)
            }
            Ok(()) => {
                q.return_front(job)?;
                self.emit(job, block, EventKind::Resumed { rerun: true })
            }
            Err(error) => {
                q.return_front(job)?;
                let state = BlockState::PausedError {
                    error: error.clone(),
                };
                self.set_state(block, &state)?;
                self.emit(job, block, EventKind::BlockPaused { error })
            }
        }
    }

    /// Writes the `outputs` of a `resume` line into the job's `out/` at wait block `b`: a
    /// value for a text or json port, else a file (absolute, or relative to the plugin folder).
    fn write_outputs(
        &self,
        b: &Block,
        job: &str,
        plugin_dir: &Path,
        outputs: &Value,
    ) -> Result<(), String> {
        let none = Map::new();
        let outputs = outputs.as_object().unwrap_or(&none);
        if let Some(name) = (outputs.keys()).find(|n| !b.outputs.iter().any(|p| p.name == **n)) {
            return Err(format!("no output port `{name}`"));
        }
        let io = |e: std::io::Error| e.to_string();
        for (name, value) in outputs {
            let dir = self.workspace(&b.id, job).join("out").join(name);
            let file = b
                .outputs
                .iter()
                .any(|p| p.name == *name && !matches!(p.port_type.as_str(), "text" | "json"));
            if file {
                let path = value.as_str().map(|p| plugin_dir.join(p));
                let path = path.ok_or_else(|| format!("port `{name}` needs a path"))?;
                copy_into(&path, &dir).map_err(io)?;
            } else {
                fs::create_dir_all(&dir).map_err(io)?;
                let json = serde_json::to_vec(value).map_err(|e| e.to_string())?;
                write_atomic(&dir.join(VALUE), &json).map_err(io)?;
            }
        }
        Ok(())
    }
}
