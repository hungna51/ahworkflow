//! Jobs a plugin's listener makes at its source blocks (G7 plan K5, K6, K12, K18, K19).

use super::*;
use crate::listen::Listener;
use crate::plugin;

/// Longest `key` of a `job` line, in characters (spec item 41).
const KEY_MAX: usize = 200;
/// Most jobs that wait in the queue of one source block (spec item 49).
const QUEUE_MAX: usize = 10_000;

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
