//! Jobs a plugin's listener makes at its source blocks (G7 plan K5, K6, K12, K18, K19).

use super::*;
use crate::listen::Listener;
use crate::plugin;
use crate::plugin_limits::PluginLimits;
use crate::plugin_settings;

/// Longest `key` of a `job` line, in characters (spec item 41).
const KEY_MAX: usize = 200;
/// Most jobs that wait in the queue of one source block (spec item 49).
pub(super) const QUEUE_MAX: usize = 10_000;

/// `state/sources/<block>/<hash of key>.json`: the job made for `key`. It is there from
/// before the job exists until the listener was told `done`, so a `job` line sent again
/// after a crash finds it (spec item 12, N2).
#[derive(Serialize, Deserialize)]
struct Made {
    key: String,
    job: String,
}

/// FNV-1a of `key` as a file name: a key can hold any character and be 800 bytes long.
fn hashed(key: &str) -> String {
    let hash = (key.bytes()).fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}.json")
}

/// Test hook (LN-18): ends the process at a named point between `job` and `ack`, as a
/// kill there would. Debug builds only.
fn die_at(point: &str) {
    if cfg!(debug_assertions) && std::env::var("AHW_G7_DIE_AT").as_deref() == Ok(point) {
        // Lets a line just queued for the listener reach it.
        std::thread::sleep(Duration::from_millis(200));
        std::process::exit(86);
    }
}

impl Engine {
    /// A source block takes jobs from its plugin's listener only (spec item 15).
    pub(super) fn refuse_source(&self, b: &Block) -> Result<(), EngineError> {
        if plugin::block_meta(&self.ctx, &b.kind).is_some_and(|m| m.source) {
            return Err(EngineError::Block {
                block: b.id.clone(),
                message: "module nguồn chỉ nhận job từ tiến trình nghe của plugin".to_owned(),
            });
        }
        Ok(())
    }

    /// The top-level jobs not finished yet: each one that, itself or as a child job
    /// `<job>.<n>`, sits in a queue or inflight at any block (plan K6). Read from disk,
    /// the same source of truth `recover` uses.
    pub(super) fn live_jobs(&self) -> HashSet<String> {
        let mut live = HashSet::new();
        let blocks = fs::read_dir(self.dir.join("state/queues"));
        for block in blocks.into_iter().flatten().flatten() {
            let Ok(q) = self.queue(&block.file_name().to_string_lossy()) else {
                continue;
            };
            let jobs = q.jobs().into_iter().chain(q.inflight()).flatten();
            live.extend(jobs.map(|j| j.split('.').next().unwrap_or_default().to_owned()));
        }
        live
    }

    /// The plugin of `b` if `b` is a source block.
    pub(super) fn source_of(&self, b: &Block) -> Option<String> {
        let meta = plugin::block_meta(&self.ctx, &b.kind).filter(|m| m.source)?;
        Some(meta.plugin.clone())
    }

    /// The source block each running job came from (plan K7). A job runs from the moment
    /// it is taken at its source block until it has finished; with its child jobs it is
    /// one. A job that only waits, for a person or for the plugin, does not run (spec
    /// item 24); one held at a paused block does.
    pub(super) fn running(&self) -> HashMap<String, HashSet<String>> {
        let wf = self.current();
        let is_source = |block: &str| {
            (wf.blocks.iter().find(|b| b.id == block)).is_some_and(|b| self.source_of(b).is_some())
        };
        let mut active = HashSet::new();
        // No job is handed from one block to the next while the queues are read, so a job
        // on its way is seen at the block it leaves or at the one it reaches.
        let _one = self.delivery.lock().unwrap_or_else(PoisonError::into_inner);
        let blocks = fs::read_dir(self.dir.join("state/queues"));
        for block in blocks.into_iter().flatten().flatten() {
            let block = block.file_name().to_string_lossy().into_owned();
            let Ok(q) = self.queue(&block) else { continue };
            let root = |job: &str| job.split('.').next().unwrap_or_default().to_owned();
            let queued = || q.jobs().into_iter().flatten().map(|j| root(&j));
            // A source block's queue holds the jobs that have not left yet, maybe thousands.
            let counts_queue = !is_source(&block);
            if counts_queue {
                active.extend(queued());
            }
            let taken = q.inflight().into_iter().flatten();
            let waits =
                |j: &String| self.waiting_path(&block, j).exists() || self.is_parked(&block, j);
            active.extend(taken.filter(|j| !waits(j)).map(|j| root(&j)));
            // Again: a job moves between queue and inflight within its block at any time,
            // either way, and must not slip between the two reads.
            if counts_queue {
                active.extend(queued());
            }
        }
        drop(_one);
        let mut by_source: HashMap<String, HashSet<String>> = HashMap::new();
        for job in active {
            // Only a job from a `job` line has an origin.
            let origin = fs::read(self.dir.join("runs").join(&job).join("origin.json")).ok();
            let origin: Option<Value> = origin.and_then(|b| serde_json::from_slice(&b).ok());
            if let Some(block) = origin.as_ref().and_then(|o| o["block"].as_str()) {
                by_source.entry(block.to_owned()).or_default().insert(job);
            }
        }
        by_source
    }

    /// How many jobs of `plugin`'s source blocks this engine has running.
    pub(super) fn running_of(
        &self,
        plugin: &str,
        running: &HashMap<String, HashSet<String>>,
    ) -> usize {
        let wf = self.current();
        let ours = wf
            .blocks
            .iter()
            .filter(|b| self.source_of(b).as_deref() == Some(plugin));
        ours.filter_map(|b| running.get(&b.id))
            .map(HashSet::len)
            .sum()
    }

    /// The app-wide ceilings, or this engine's own where the context has none (a bare engine).
    pub(super) fn limits(&self) -> Arc<PluginLimits> {
        (self.ctx.service::<PluginLimits>("plugin.limits"))
            .unwrap_or_else(|| Arc::clone(&self.own_limits))
    }

    /// Takes the next job of source block `b` of `plugin` if it may leave: fewer than the
    /// block's `max_in_flight` of its own jobs run, and the plugin is under its ceiling over
    /// every engine of the app (spec items 23, 25). Both limits are read now, so a change
    /// counts from the next job (item 47). Counting and taking happen under one gate, so
    /// two source blocks, or two engines, cannot both take the last place.
    // shortcut: reads the queues of the whole workflow before each job a source block lets
    // out; keep the counts in memory if a workflow with thousands of running jobs shows it.
    pub(super) fn take_at_source(
        &self,
        b: &Block,
        plugin: &str,
        q: &Queue,
    ) -> Result<Option<String>, EngineError> {
        if q.jobs()?.is_empty() {
            return Ok(None);
        }
        let limits = self.limits();
        let mut gate = limits.gate();
        let running = self.running();
        let max = (b.config.get("max_in_flight")).map_or(1, plugin_settings::limit_of);
        if running.get(&b.id).map_or(0, HashSet::len) >= max {
            return Ok(None);
        }
        let ceiling = plugin::listen_of(&self.ctx, plugin)
            .map_or(plugin_settings::DEFAULT_CEILING, |l| {
                plugin_settings::ceiling(&l.dir)
            });
        if !gate.admit(
            &self.dir,
            plugin,
            self.running_of(plugin, &running),
            ceiling,
        ) {
            return Ok(None);
        }
        Ok(self.take_free(q)?.map(|(job, _)| job))
    }

    /// Tells the app-wide ceiling how many jobs of `plugin` run here; `stopped` clears it.
    pub(super) fn report_running(&self, plugin: &str, stopped: bool) {
        let limits = self.limits();
        // Counted under the gate: a count from before it would wipe out a job taken meanwhile.
        let mut gate = limits.gate();
        let n = if stopped {
            0
        } else {
            self.running_of(plugin, &self.running())
        };
        gate.set(&self.dir, plugin, n);
    }

    /// A `job` line: makes the job and answers `ack`, or answers `nack` with the reason
    /// (spec items 11 to 13).
    pub(super) fn on_job(&self, plugin: &str, plugin_dir: &Path, l: &Listener, spec: &Value) {
        let key = spec["key"].as_str().unwrap_or_default();
        match self.make_job(plugin, plugin_dir, spec) {
            Ok(()) => {
                l.send(&serde_json::json!({ "ack": key }));
                die_at("ack");
            }
            Err(reason) => {
                l.note(&format!("refused a job: {reason}"));
                l.send(&serde_json::json!({ "nack": { "key": key, "reason": reason } }));
            }
        }
    }

    /// Makes the job of a `job` line unless its key already has one that is not finished.
    /// The order keeps a kill at any point from losing or doubling the job (plan K12): the
    /// record with the job's id first, then the job under that id, then (by the caller) `ack`.
    fn make_job(&self, plugin: &str, plugin_dir: &Path, spec: &Value) -> Result<(), String> {
        let key = spec["key"].as_str().unwrap_or_default();
        if !(1..=KEY_MAX).contains(&key.chars().count()) {
            return Err(format!("`key` phải là chuỗi 1 đến {KEY_MAX} ký tự"));
        }
        let id = spec["block"].as_str().unwrap_or_default();
        let wf = self.current();
        let b = (wf.blocks.iter().find(|b| b.id == id))
            .ok_or_else(|| format!("module `{id}` không tồn tại"))?;
        let ours = |m: Arc<plugin::PluginBlock>| m.source && m.plugin == plugin;
        if !plugin::block_meta(&self.ctx, &b.kind).is_some_and(ours) {
            return Err(format!(
                "module `{id}` không phải module nguồn của plugin này"
            ));
        }
        let none = Map::new();
        let outputs = match &spec["outputs"] {
            Value::Object(o) => o,
            Value::Null => &none,
            _ => return Err("`outputs` phải là một đối tượng".to_owned()),
        };
        // Port name to the file to copy in; a text or json port holds its value instead.
        let mut files = HashMap::new();
        for (name, value) in outputs {
            let port = (b.outputs.iter().find(|p| p.name == *name))
                .ok_or_else(|| format!("module `{id}` không có cổng ra `{name}`"))?;
            if !matches!(port.port_type.as_str(), "text" | "json") {
                let path = value.as_str().map(|p| plugin_dir.join(p));
                let path = path.ok_or_else(|| format!("cổng `{name}` cần đường dẫn tệp"))?;
                if !path.exists() {
                    return Err(format!("tệp `{}` không tồn tại", path.display()));
                }
                files.insert(name, path);
            }
        }
        let io = |e: std::io::Error| e.to_string();
        let record = (self.dir.join("state/sources").join(id)).join(hashed(key));
        let made: Option<Made> =
            (fs::read(&record).ok()).and_then(|b| serde_json::from_slice(&b).ok());
        // shortcut: two keys of one block with the same 64-bit hash cannot both be live;
        // the second is refused. Name the file by a longer hash if that ever shows.
        if made.as_ref().is_some_and(|m| m.key != key) {
            return Err("`key` trùng mã băm với một key khác đang chạy".to_owned());
        }
        let job = match made {
            Some(m) if self.live_jobs().contains(&m.job) => return Ok(()),
            // The record was written and the engine died before the job: make it now.
            Some(m) if !events::log_path(&self.dir, &m.job).exists() => m.job,
            // No job for this key, or one that has finished: a new job (spec item 42).
            _ => {
                // Counted, not listed: the queue may hold thousands of files.
                let waiting = fs::read_dir(self.dir.join("state/queues").join(id));
                if waiting.map_or(0, Iterator::count) >= QUEUE_MAX {
                    return Err("hàng đợi đầy".to_owned());
                }
                let job = ulid::Ulid::generate().to_string();
                let made = Made {
                    key: key.to_owned(),
                    job: job.clone(),
                };
                fs::create_dir_all(record.parent().unwrap_or(&self.dir)).map_err(io)?;
                let json = serde_json::to_vec(&made).map_err(|e| e.to_string())?;
                write_atomic(&record, &json).map_err(io)?;
                job
            }
        };
        die_at("record");
        self.pin_revision(&job, wf.revision)
            .map_err(|e| e.to_string())?;
        // The source block passes its inputs on as its outputs, so the values go in `in/`.
        let inbox = self.workspace(id, &job).join("in");
        let _ = fs::remove_dir_all(&inbox);
        for (name, value) in outputs {
            let dir = inbox.join(name);
            match files.get(name) {
                Some(path) => copy_into(path, &dir).map_err(io)?,
                None => {
                    fs::create_dir_all(&dir).map_err(io)?;
                    let json = serde_json::to_vec(value).map_err(|e| e.to_string())?;
                    write_atomic(&dir.join(VALUE), &json).map_err(io)?;
                }
            }
        }
        fs::create_dir_all(&inbox).map_err(io)?;
        let origin = serde_json::json!({ "block": id, "key": key, "plugin": plugin });
        let origin_file = self.dir.join("runs").join(&job).join("origin.json");
        write_atomic(&origin_file, origin.to_string().as_bytes()).map_err(io)?;
        self.enqueue(id, &job).map_err(|e| e.to_string())?;
        die_at("job");
        Ok(())
    }

    /// Sends `done` for every job of `plugin`'s source blocks that has finished, and drops
    /// its record: sent at least once, as a kill between the two sends it again (plan K18).
    pub(super) fn send_done(&self, plugin: &str, l: &Listener) {
        let wf = self.current();
        let sources = wf.blocks.iter().filter(|b| {
            plugin::block_meta(&self.ctx, &b.kind).is_some_and(|m| m.source && m.plugin == plugin)
        });
        let mut live = None;
        for b in sources {
            let records = fs::read_dir(self.dir.join("state/sources").join(&b.id));
            for f in records.into_iter().flatten().flatten() {
                let made = fs::read(f.path()).ok();
                let Some(Made { key, job }) = made.and_then(|b| serde_json::from_slice(&b).ok())
                else {
                    continue;
                };
                // No log yet: the job was never queued (see `make_job`), so it has not ended.
                let ended = !live.get_or_insert_with(|| self.live_jobs()).contains(&job)
                    && events::log_path(&self.dir, &job).exists();
                if ended && l.send(&serde_json::json!({ "done": key })) {
                    let _ = fs::remove_file(f.path());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plan section 6: the once-a-second scan must stay cheap with thousands of jobs.
    #[test]
    fn live_jobs_reads_five_thousand_jobs_quickly() {
        let tmp = tempfile::tempdir().unwrap();
        let flow = serde_json::json!({ "schema_version": 1, "blocks": [], "wires": [] });
        fs::write(tmp.path().join("workflow.json"), flow.to_string()).unwrap();
        let engine = Engine::open(tmp.path()).unwrap();
        let dir = tmp.path().join("state/queues/b");
        fs::create_dir_all(&dir).unwrap();
        for n in 0..5000 {
            fs::write(dir.join(format!("{n:020}_J{n}.3.json")), b"{}").unwrap();
        }
        let at = Instant::now();
        let live = engine.live_jobs();
        eprintln!("live_jobs over 5000 jobs: {:?}", at.elapsed());
        assert_eq!(live.len(), 5000);
        assert!(live.contains("J42"), "a child job counts as its parent");
        assert!(at.elapsed() < Duration::from_secs(2));
    }
}
