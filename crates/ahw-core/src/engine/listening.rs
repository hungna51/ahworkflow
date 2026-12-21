//! The listener task of one plugin (G7 plan K1). It never hands an error to the run loop:
//! a listener that ends, or cannot start, pauses the plugin's blocks and nothing else.

use super::parking::Waits;
use super::*;
use crate::listen::Listener;
use crate::plugin::{self, Listen};
use crate::plugin_settings::ProcessEnv;

/// How often a running listener is told which of its jobs ended (plan K6).
const DONE_EVERY: Duration = Duration::from_secs(1);

/// `state/listen/<plugin>.json`: the blocks a dead listener paused, and with what error.
/// Kept on disk so the next run can tell them from blocks paused for another reason.
#[derive(Serialize, Deserialize)]
struct Halt {
    error: String,
    blocks: Vec<String>,
}

impl Engine {
    fn halt_path(&self, plugin: &str) -> PathBuf {
        self.dir.join("state/listen").join(format!("{plugin}.json"))
    }

    /// The blocks of `plugin` in the workflow now, as the `blocks` line lists them:
    /// id, kind, and the declared config keys with what the user set (spec items 7, 37).
    fn plugin_blocks(&self, plugin: &str) -> Vec<Value> {
        let wf = self.current();
        let listed = wf.blocks.iter().filter_map(|b| {
            let meta = plugin::block_meta(&self.ctx, &b.kind).filter(|m| m.plugin == plugin)?;
            let mut all = registry::get(&self.ctx, &b.kind)?.config.clone();
            if let Value::Object(set) = &b.config {
                all.extend(set.clone());
            }
            let config: Map<String, Value> = (meta.keys.iter())
                .filter_map(|k| Some((k.clone(), all.get(k)?.clone())))
                .collect();
            Some(serde_json::json!({ "id": b.id, "kind": b.kind, "config": config }))
        });
        listed.collect()
    }

    /// Pauses every running block of `plugin` with `error` and remembers which (spec item 9).
    fn halt(&self, plugin: &str, error: String) {
        let ids = self.plugin_blocks(plugin);
        let ids = ids.iter().filter_map(|b| b["id"].as_str());
        let state = BlockState::PausedError {
            error: error.clone(),
        };
        let blocks: Vec<String> = ids
            .filter(|id| matches!(self.block_state(id), Ok(BlockState::Running)))
            .filter(|id| self.set_state(id, &state).is_ok())
            .map(str::to_owned)
            .collect();
        let path = self.halt_path(plugin);
        let halt = Halt {
            error: error.clone(),
            blocks,
        };
        // Without the file the blocks stay paused until a person resumes each one.
        let _ = fs::create_dir_all(self.dir.join("state/listen")).and_then(|()| {
            let json = serde_json::to_vec(&halt).map_err(std::io::Error::other)?;
            write_atomic(&path, &json).map_err(std::io::Error::other)
        });
        let plugin = plugin.to_owned();
        let kind = EventKind::ListenerExited { plugin, error };
        self.ctx.emit(&Event::now("", "", kind));
    }

    /// Whether the listener of `plugin` stays down. It does until a person resumes one of
    /// the plugin's blocks; then the other blocks it paused run again too (spec items 9, 40).
    fn halted(&self, plugin: &str, blocks: &[Value]) -> bool {
        let path = self.halt_path(plugin);
        if !path.exists() {
            return false;
        }
        let resumed = (blocks.iter().filter_map(|b| b["id"].as_str()))
            .any(|id| matches!(self.block_state(id), Ok(BlockState::Running)));
        if resumed {
            self.lift(&path);
        }
        !resumed
    }

    /// Sets the blocks listed in the halt file at `path` running again, those still paused
    /// with its error, and removes the file.
    fn lift(&self, path: &Path) {
        let halt = fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        if let Some(Halt { error, blocks }) = halt {
            for id in blocks {
                let ours = matches!(self.block_state(&id), Ok(BlockState::PausedError { error: e }) if e == error);
                if ours {
                    let _ = self.set_state(&id, &BlockState::Running);
                }
            }
        }
        let _ = fs::remove_file(path);
    }

    /// A new run starts every listener again, so blocks paused by a dead one run (spec item 40).
    pub(super) fn clear_halts(&self) {
        for f in fs::read_dir(self.dir.join("state/listen"))
            .into_iter()
            .flatten()
            .flatten()
        {
            self.lift(&f.path());
        }
    }

    /// Starts the listener and sends what it must know first: `blocks`, `done` for every
    /// job that ended unreported, `wait` for every parked job, then `ready` (spec item 43). `Err` is the reason the plugin's blocks pause with.
    fn start_listener(
        &self,
        plugin: &str,
        listen: &Listen,
        blocks: &[Value],
    ) -> Result<(Listener, Waits), String> {
        let failed =
            |e: String| format!("không khởi chạy được tiến trình nghe của plugin `{plugin}`: {e}");
        let env = match &listen.settings {
            Some(s) => s.resolve().map_err(failed)?,
            None => ProcessEnv::default(),
        };
        let log = self.dir.join("runs/listen").join(format!("{plugin}.log"));
        let l = Listener::start(listen, env, &log).map_err(failed)?;
        l.send(&serde_json::json!({ "blocks": blocks }));
        self.send_done(plugin, &l);
        let mut waits = Waits::new();
        self.sync_waits(plugin, &l, &mut waits);
        l.send(&serde_json::json!({ "ready": true }));
        Ok((l, waits))
    }

    /// One line from the listener: `job`, `resume`, or `notify`; any other type is noted and dropped.
    fn on_line(
        &self,
        plugin: &str,
        listen: &Listen,
        l: &Listener,
        line: &Value,
        waits: &mut Waits,
    ) {
        if let Some(job) = line.get("job") {
            return self.on_job(plugin, &listen.dir, l, job);
        }
        if let Some(resume) = line.get("resume") {
            return self.on_resume(plugin, &listen.dir, l, resume, waits);
        }
        if let Some(notify) = line.get("notify") {
            return self.on_notify(plugin, l, notify);
        }
        let kind = line.as_object().and_then(|o| o.keys().next());
        l.note(&format!(
            "ignored a line of unknown type `{}`",
            kind.map_or("", String::as_str)
        ));
    }

    /// A `notify` line: emits a [`EventKind::PluginNotify`] event for the notification bell.
    fn on_notify(&self, plugin: &str, l: &Listener, spec: &Value) {
        let message = spec["message"].as_str().unwrap_or_default().trim();
        if message.is_empty() {
            l.note("ignored a notify without `message`");
            return;
        }
        let mut job = spec["job"].as_str().unwrap_or_default().to_owned();
        let mut block = spec["block"].as_str().unwrap_or_default().to_owned();
        let kind = EventKind::PluginNotify {
            plugin: plugin.to_owned(),
            message: message.to_owned(),
        };
        if job.is_empty()
            && let Some(key) = spec["key"].as_str()
            && let Some(((b, j), _)) = self
                .parked_of(plugin)
                .into_iter()
                .find(|(_, p)| p.key == key)
        {
            block = b;
            job = j;
        }
        if !job.is_empty() && self.dir.join("runs").join(&job).is_dir() {
            if let Err(e) = self.emit(&job, &block, kind) {
                l.note(&format!("could not record notify for job {job}: {e}"));
            }
        } else {
            self.ctx.emit(&Event::now(job, block, kind));
        }
    }

    /// Keeps the listener of `plugin` running while the plugin is enabled and has a block
    /// in the workflow, until `stop` (spec items 2, 8, 38).
    pub(super) async fn listen_loop(
        self: Arc<Self>,
        plugin: String,
        stop: Arc<AtomicBool>,
    ) -> Result<(), EngineError> {
        let mut live: Option<Listener> = None;
        // The `blocks` the listener was last told.
        let mut told = Vec::new();
        let mut scanned = Instant::now();
        // The parked jobs the listener was told to wait for.
        let mut waits = Waits::new();
        loop {
            let stopping = stop.load(Ordering::Relaxed);
            let blocks = self.plugin_blocks(&plugin);
            let listen =
                plugin::listen_of(&self.ctx, &plugin).filter(|_| !blocks.is_empty() && !stopping);
            // Why the listener is down for good, if it just went.
            let mut dead = None;
            match (live.as_mut(), listen) {
                (None, Some(listen)) if !self.halted(&plugin, &blocks) => {
                    match self.start_listener(&plugin, &listen, &blocks) {
                        Ok((l, w)) => (live, told, waits) = (Some(l), blocks, w),
                        Err(reason) => dead = Some(reason),
                    }
                }
                (Some(l), Some(listen)) => {
                    if let Some((code, stderr)) = l.exited() {
                        let code = code.map_or("không có".to_owned(), |c| c.to_string());
                        let mut reason = format!(
                            "tiến trình nghe của plugin `{plugin}` đã thoát, mã thoát {code}"
                        );
                        if !stderr.is_empty() {
                            reason.push_str(&format!("\nstderr:\n{stderr}"));
                        }
                        dead = Some(reason);
                    } else {
                        while let Some(line) = l.next() {
                            self.on_line(&plugin, &listen, l, &line, &mut waits);
                        }
                        self.sync_waits(&plugin, l, &mut waits);
                        if scanned.elapsed() >= DONE_EVERY {
                            self.send_done(&plugin, l);
                            scanned = Instant::now();
                        }
                        if blocks != told {
                            if l.send(&serde_json::json!({ "blocks": blocks })) {
                                told = blocks;
                            } else {
                                dead = Some(format!(
                                    "tiến trình nghe của plugin `{plugin}` không đọc dữ liệu gửi tới"
                                ));
                            }
                        }
                    }
                }
                // The engine stops, the plugin was switched off, or its last block is gone.
                (Some(_), None) => {
                    if let Some(l) = live.take() {
                        let _ = tokio::task::spawn_blocking(move || l.stop()).await;
                    }
                }
                (None, _) => {}
            }
            if let Some(reason) = dead {
                if let Some(l) = live.take() {
                    let _ = tokio::task::spawn_blocking(move || l.stop()).await;
                }
                self.halt(&plugin, reason);
            }
            self.limits()
                .set_listening(&self.dir, &plugin, live.is_some());
            // Kept current even while no job of ours waits to leave: other engines of the
            // app are held back by what this one reports (plan K9).
            self.report_running(&plugin, stopping);
            if stopping {
                return Ok(());
            }
            tokio::time::sleep(POLL).await;
        }
    }
}
