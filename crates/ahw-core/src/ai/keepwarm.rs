//! Keeping the cache of a kept conversation warm while the person checks (G12 items 30 to 39,
//! 50, 51, 57; plan K11 to K13). A ping is the start of the next request sent again with the
//! shortest answer allowed; it changes nothing in the conversation.
//!
//! All state is in the conversation file (`keepwarm`) and the log `keepwarm.jsonl` beside it, so
//! a new [`Keepwarm`] built from disk goes on where the last one stopped (item 36).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::keep::{self, Conversation, Loaded, SavedMessage};
use super::models::{ModelDef, ModelKind, ModelOptions, Models};
use super::provider::{CacheTtl, CacheUsage, Message, Request};
use crate::context::{Context, WeakContext};
use crate::model::Workflow;

/// A ping may take this long.
const PING_TIMEOUT: Duration = Duration::from_secs(60);
/// How often the thread looks (item 31 of plan K11).
pub const TICK_EVERY: Duration = Duration::from_secs(60);
/// Pings go this many minutes apart for a cache of one hour (item 33).
const ANTHROPIC_INTERVAL_MIN: u64 = 50;
const ANTHROPIC_TTL_MIN: u64 = 60;
/// Slack on the money ceilings, for the rounding of sums of floats.
const EPS: f64 = 1e-9;

/// What the warm keeping of a chat on Claude Code does now (G19 items 63 and 64).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schedule {
    Wait,
    Ping,
    /// `cold`, `short_ttl`, `errors` or `expired`.
    Stop(&'static str),
}

/// `last_ms` is the last call (turn or ping), `last_turn_ms` the last real turn.
pub fn schedule(
    now_ms: u64,
    last_ms: u64,
    last_turn_ms: u64,
    ttl_min: u64,
    max_hours: u32,
    errors: u32,
) -> Schedule {
    let since = |ms: u64| now_ms.saturating_sub(ms) / 60_000;
    if ttl_min < ANTHROPIC_TTL_MIN {
        Schedule::Stop("short_ttl")
    } else if errors >= 2 {
        Schedule::Stop("errors")
    } else if since(last_turn_ms) >= u64::from(max_hours) * 60 {
        Schedule::Stop("expired")
    } else if since(last_ms) >= ttl_min {
        Schedule::Stop("cold")
    } else if since(last_ms) >= ANTHROPIC_INTERVAL_MIN {
        Schedule::Ping
    } else {
        Schedule::Wait
    }
}

/// `keepwarm` in the conversation file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Warm {
    /// `pending` (a turn was saved; waits for a place), `on`, or `off`.
    pub state: String,
    /// Why it is off (item 31, 35, 51): a code of tests.md "Lý do không giữ ấm" or "Lý do dừng".
    pub reason: String,
    pub interval_min: u64,
    pub ttl_min: u64,
    /// When the last call, real or ping, was made.
    pub last_ms: u64,
    pub pings: u64,
    pub spent_usd: f64,
    /// Pings in a row that failed.
    pub errors: u32,
    pub cap_usd: f64,
    /// Break-even of item 50; `None` when the module turned it off.
    pub ceiling_usd: Option<f64>,
    /// What one ping costs: the prefix at the read price.
    pub ping_usd: f64,
    /// The provider refused zero tokens: ask for one (Analyze 17).
    pub one_token: bool,
}

/// What the module is set to, and what the last answer of the turn reported.
pub struct Plan<'a> {
    pub def: &'a ModelDef,
    pub options: &'a ModelOptions,
    pub cap_usd: f64,
    pub breakeven: bool,
    pub usage: CacheUsage,
    pub now_ms: u64,
}

fn off(reason: &str) -> Warm {
    Warm {
        state: "off".to_owned(),
        reason: reason.to_owned(),
        ..Warm::default()
    }
}

/// Items 31, 44, 51: whether the turn just saved can be kept warm.
pub fn after_turn(p: &Plan) -> Warm {
    if p.cap_usd <= 0.0 {
        return off("cap_zero");
    }
    let prefix = p.usage.read + p.usage.write;
    if prefix == 0 {
        return off("no_cache");
    }
    let (interval_min, ttl_min) = match p.def.kind {
        ModelKind::Anthropic | ModelKind::Cli => (ANTHROPIC_INTERVAL_MIN, ANTHROPIC_TTL_MIN),
        _ => match p.options.cache_ttl_min {
            Some(m) if m > 5 => (m - 5, m),
            _ => return off("unknown_ttl"),
        },
    };
    let prices = p.options.cache_prices(p.def.price_in);
    let tokens = prefix as f64 / 1e6;
    // What a cold write costs, less the extra of the hour write, less the read of the next turn.
    let ceiling = tokens * (prices.write_5m - (prices.write_1h - prices.write_5m) - prices.read);
    Warm {
        state: "pending".to_owned(),
        interval_min,
        ttl_min,
        last_ms: p.now_ms,
        cap_usd: p.cap_usd,
        // A CLI has no price of writing again to weigh against: only the cap stops it.
        ceiling_usd: (p.breakeven && p.def.kind != ModelKind::Cli).then_some(ceiling),
        ping_usd: if p.def.kind == ModelKind::Cli {
            0.0
        } else {
            tokens * prices.read
        },
        ..Warm::default()
    }
}

fn log_path(wf_dir: &Path, block: &str) -> PathBuf {
    keep::module_dir(wf_dir, block).join("keepwarm.jsonl")
}

/// Appends one line to the ping log of the module.
pub fn log(wf_dir: &Path, block: &str, line: &Value) {
    let path = log_path(wf_dir, block);
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let file = OpenOptions::new().create(true).append(true).open(path);
    if let Ok(mut f) = file {
        let _ = writeln!(f, "{line}");
    }
}

/// `{ts, event: "stop", module, key, reason}`.
pub fn log_stop(wf_dir: &Path, block: &str, key: &str, reason: &str, now_ms: u64) {
    let line =
        json!({ "ts": now_ms, "event": "stop", "module": block, "key": key, "reason": reason });
    log(wf_dir, block, &line);
}

/// The lines of the ping logs of `wf_dir` as json: a ping has `usd`.
pub fn read_logs(wf_dir: &Path) -> Vec<Value> {
    let root = wf_dir.join("state").join("conversations");
    let mut out = vec![];
    for module in fs::read_dir(root).into_iter().flatten().flatten() {
        let text = fs::read_to_string(module.path().join("keepwarm.jsonl")).unwrap_or_default();
        out.extend(
            text.lines()
                .filter_map(|l| serde_json::from_str::<Value>(l).ok()),
        );
    }
    out
}

/// The warm-keeping of every conversation of the workflows `workflows` names.
pub struct Keepwarm {
    ctx: WeakContext,
    workflows: Box<dyn Fn() -> Vec<PathBuf> + Send + Sync>,
    max: Box<dyn Fn() -> usize + Send + Sync>,
}

impl Keepwarm {
    pub fn new(
        ctx: &Context,
        workflows: impl Fn() -> Vec<PathBuf> + Send + Sync + 'static,
    ) -> Self {
        Self {
            ctx: ctx.downgrade(),
            workflows: Box::new(workflows),
            max: Box::new(|| 3),
        }
    }

    /// Most conversations warm at once, in the whole app (item 35).
    #[must_use]
    pub fn with_max(mut self, max: usize) -> Self {
        self.max = Box::new(move || max);
        self
    }

    /// Like [`Keepwarm::with_max`], read again at every look (the setting may change).
    #[must_use]
    pub fn with_max_from(mut self, max: impl Fn() -> usize + Send + Sync + 'static) -> Self {
        self.max = Box::new(max);
        self
    }

    /// Where every conversation file is: `(workflow, module, path)`.
    fn files(&self) -> Vec<(PathBuf, String, PathBuf)> {
        let mut out = vec![];
        for wf in (self.workflows)() {
            let root = wf.join("state").join("conversations");
            for module in fs::read_dir(root).into_iter().flatten().flatten() {
                let name = module.file_name().to_string_lossy().into_owned();
                for f in fs::read_dir(module.path()).into_iter().flatten().flatten() {
                    if f.path().extension().is_some_and(|e| e == "json") {
                        out.push((wf.clone(), name.clone(), f.path()));
                    }
                }
            }
        }
        out
    }

    /// One look at every conversation at `now_ms`: starts, pings and stops (items 31 to 36).
    pub fn tick(&self, now_ms: u64) {
        let Some(ctx) = self.ctx.upgrade() else {
            return;
        };
        let files = self.files();
        let on = |c: &Conversation| c.keepwarm.as_ref().is_some_and(|w| w.state == "on");
        let mut active = files
            .iter()
            .filter_map(|(_, _, p)| match keep::load(p) {
                Loaded::Found(c) => Some(c),
                _ => None,
            })
            .filter(on)
            .count();
        for (wf, block, path) in files {
            // A job holds the key now: the turn it makes decides (item 34, new turn).
            let Ok(Some(_held)) = keep::lock(&path, || true) else {
                continue;
            };
            let Loaded::Found(conv) = keep::load(&path) else {
                continue;
            };
            let Some(warm) = conv.keepwarm.clone() else {
                continue;
            };
            let worker = Worker {
                ctx: &ctx,
                wf: &wf,
                block: &block,
                path: &path,
                now_ms,
            };
            let state = warm.state.clone();
            match state.as_str() {
                "pending" => {
                    if worker.start(conv, warm, (self.max)(), active) {
                        active += 1;
                    }
                }
                "on" if !worker.step(conv, warm) => active = active.saturating_sub(1),
                _ => {}
            }
        }
    }

    /// The app is leaving: says so for each conversation kept warm. They stay as they are on
    /// disk, so the next start goes on with those still in date (item 36).
    pub fn stop_all(&self, now_ms: u64) {
        for (wf, block, path) in self.files() {
            if let Loaded::Found(c) = keep::load(&path)
                && c.keepwarm.as_ref().is_some_and(|w| w.state == "on")
            {
                log_stop(&wf, &block, &c.key, "app_exit", now_ms);
            }
        }
    }
}

struct Worker<'a> {
    ctx: &'a Context,
    wf: &'a Path,
    block: &'a str,
    path: &'a Path,
    now_ms: u64,
}

impl Worker<'_> {
    fn save(&self, conv: &Conversation, warm: Warm) {
        let mut conv = conv.clone();
        conv.keepwarm = Some(warm);
        if let Ok(bytes) = serde_json::to_vec(&conv) {
            let _ = keep::write(self.path, &bytes);
        }
    }

    fn stop(&self, conv: &Conversation, mut warm: Warm, reason: &str) {
        log_stop(self.wf, self.block, &conv.key, reason, self.now_ms);
        warm.state = "off".to_owned();
        warm.reason = reason.to_owned();
        self.save(conv, warm);
    }

    /// The module as the workflow has it now, if it is still an `ai` module.
    fn config(&self) -> Option<serde_json::Map<String, Value>> {
        let wf = Workflow::load(self.wf).ok()?;
        let b = wf
            .blocks
            .into_iter()
            .find(|b| b.id == self.block && b.kind == "ai")?;
        b.config.as_object().cloned()
    }

    /// A pending turn becomes a warm one, if there is a place (items 31, 35). Whether it did.
    fn start(&self, conv: Conversation, mut warm: Warm, max: usize, active: usize) -> bool {
        if self.now_ms.saturating_sub(warm.last_ms) > warm.ttl_min * 60_000 {
            self.stop(&conv, warm, "cold");
            return false;
        }
        if active >= max {
            warm.state = "off".to_owned();
            warm.reason = "full".to_owned();
            self.save(&conv, warm);
            return false;
        }
        warm.state = "on".to_owned();
        self.save(&conv, warm);
        let line =
            json!({ "ts": self.now_ms, "event": "start", "module": self.block, "key": conv.key });
        log(self.wf, self.block, &line);
        true
    }

    /// One look at a warm conversation. Whether it is still warm.
    fn step(&self, conv: Conversation, mut warm: Warm) -> bool {
        let Some(cfg) = self.config() else {
            self.stop(&conv, warm, "keep_off");
            return false;
        };
        let flag = |k: &str| cfg.get(k).and_then(Value::as_bool).unwrap_or(false);
        let hours = cfg
            .get("keep_hours")
            .and_then(Value::as_u64)
            .unwrap_or(keep::DEFAULT_HOURS);
        let tools: Vec<String> = (cfg
            .get("tools")
            .and_then(Value::as_array)
            .into_iter()
            .flatten())
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
        let model = cfg.get("model").and_then(Value::as_str).unwrap_or_default();
        let reason = if keep::expired(conv.updated_ms, hours, self.now_ms) {
            Some("expired")
        } else if !flag("keep") {
            Some("keep_off")
        } else if !flag("keepwarm") {
            Some("keepwarm_off")
        } else if model != conv.model || keep::tools_hash(&tools) != conv.tools_hash {
            Some("config_changed")
        } else if self.now_ms.saturating_sub(warm.last_ms) > warm.ttl_min * 60_000 {
            Some("cold")
        } else {
            None
        };
        if let Some(reason) = reason {
            self.stop(&conv, warm, reason);
            return false;
        }
        if self.now_ms < warm.last_ms + warm.interval_min * 60_000 {
            return true;
        }
        let next = warm.spent_usd + warm.ping_usd;
        if next > warm.cap_usd + EPS {
            self.stop(&conv, warm, "cap");
            return false;
        }
        if warm.ceiling_usd.is_some_and(|c| next > c + EPS) {
            self.stop(&conv, warm, "breakeven");
            return false;
        }
        let Some(sent) = self.ping(&cfg, &conv, &warm) else {
            return true;
        };
        warm.last_ms = self.now_ms;
        warm.pings += 1;
        match sent {
            Ok((usage, output, usd)) => {
                warm.spent_usd += usd;
                warm.errors = 0;
                let hit = usage.read > 0;
                let result = if hit { "hit" } else { "miss" };
                self.log_ping(&conv, &cfg, usage, output, usd, result, None);
                if hit {
                    self.save(&conv, warm);
                    return true;
                }
                self.stop(&conv, warm, "miss");
                false
            }
            Err(message) => {
                warm.errors += 1;
                if message.contains("400") {
                    warm.one_token = true;
                }
                self.log_ping(
                    &conv,
                    &cfg,
                    CacheUsage::default(),
                    0,
                    0.0,
                    "error",
                    Some(&message),
                );
                if warm.errors >= 2 {
                    self.stop(&conv, warm, "errors");
                    return false;
                }
                self.save(&conv, warm);
                true
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn log_ping(
        &self,
        conv: &Conversation,
        cfg: &serde_json::Map<String, Value>,
        usage: CacheUsage,
        output: u64,
        usd: f64,
        result: &str,
        error: Option<&str>,
    ) {
        let model = cfg.get("model").and_then(Value::as_str).unwrap_or_default();
        let mut line = json!({
            "ts": self.now_ms, "module": self.block, "key": conv.key, "model": model,
            "input": usage.input, "cache_write": usage.write, "cache_read": usage.read,
            "output": output, "usd": usd, "result": result,
        });
        if let Some(e) = error {
            line["error"] = json!(e);
        }
        log(self.wf, self.block, &line);
    }

    /// The ping of the session of a `cli` model (item 44, K14).
    fn ping_cli(
        &self,
        def: &ModelDef,
        conv: &Conversation,
    ) -> Option<Result<(CacheUsage, u64, f64), String>> {
        let session = conv.sessions.last()?.session.clone();
        let limits = self.ctx.service::<super::limits::Limits>("ai.limits");
        let _slot = match &limits {
            Some(l) => Some(l.try_acquire(&def.id, def.max_parallel)?),
            None => None,
        };
        let provider = match super::provider_for(Some(self.ctx), def, &std::env::temp_dir()) {
            Ok(p) => p,
            Err(e) => return Some(Err(e.to_string())),
        };
        Some(match provider.ping_session(&session, PING_TIMEOUT) {
            Ok((usage, output)) => {
                let usd = (usage.input as f64 * def.price_in + output as f64 * def.price_out) / 1e6;
                Ok((usage, output, usd))
            }
            Err(e) => Err(e.to_string()),
        })
    }

    /// Sends the ping. `None` when it cannot be sent now (no free place, no model): it is
    /// looked at again at the next tick. `Some(Err)` is a ping that failed; the text has the
    /// key masked.
    fn ping(
        &self,
        cfg: &serde_json::Map<String, Value>,
        conv: &Conversation,
        warm: &Warm,
    ) -> Option<Result<(CacheUsage, u64, f64), String>> {
        let models = self.ctx.service::<Models>("ai.models")?;
        let model = cfg.get("model").and_then(Value::as_str);
        let def = models.resolve(self.block, model).ok()?;
        if def.kind == ModelKind::Cli {
            return self.ping_cli(&def, conv);
        }
        let limits = self.ctx.service::<super::limits::Limits>("ai.limits");
        let _slot = match &limits {
            Some(l) => Some(l.try_acquire(&def.id, def.max_parallel)?),
            None => None,
        };
        let options = models.load_options().remove(&def.id).unwrap_or_default();
        let strings = |k: &str| -> Vec<String> {
            let items = cfg.get(k).and_then(Value::as_array);
            (items.into_iter().flatten())
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        };
        let built = super::system_prompt_of(self.ctx, &strings("skills")).and_then(|system| {
            let tools = super::tool_specs_of(self.ctx, &strings("tools"))?;
            Ok((system, tools))
        });
        let (system, tools) = match built {
            Ok(v) => v,
            Err(e) => return Some(Err(e)),
        };
        let messages: Vec<Message> = conv.turns.iter().map(SavedMessage::to_message).collect();
        let kept = messages.len();
        let req = Request {
            system,
            messages,
            tools,
            timeout: PING_TIMEOUT,
        };
        let provider = match super::provider_for(Some(self.ctx), &def, &std::env::temp_dir()) {
            Ok(p) => p,
            Err(e) => return Some(Err(e.to_string())),
        };
        provider.cache(Some(CacheTtl::Hour1), kept);
        let prices = options.cache_prices(def.price_in);
        Some(match provider.ping(&req, warm.one_token) {
            Ok((usage, output)) => {
                let five = usage.write.saturating_sub(usage.write_1h) as f64;
                let usd = (usage.input as f64 * def.price_in
                    + usage.read as f64 * prices.read
                    + five * prices.write_5m
                    + usage.write_1h as f64 * prices.write_1h
                    + output as f64 * def.price_out)
                    / 1e6;
                Ok((usage, output, usd))
            }
            Err(e) => Err(e.to_string()),
        })
    }
}

/// Runs [`Keepwarm::tick`] every [`TICK_EVERY`] until `stop` is set (item 36). The clock is
/// that of the context.
pub fn spawn(kw: Arc<Keepwarm>, ctx: &Context, stop: Arc<AtomicBool>) -> JoinHandle<()> {
    spawn_every(kw, ctx, stop, TICK_EVERY)
}

/// [`spawn`] with the time between looks given (tests use a short one).
pub fn spawn_every(
    kw: Arc<Keepwarm>,
    ctx: &Context,
    stop: Arc<AtomicBool>,
    every: Duration,
) -> JoinHandle<()> {
    let clock = keep::clock(ctx);
    thread::spawn(move || {
        let mut swept = clock.now_ms();
        let mut next = std::time::Instant::now();
        while !stop.load(Ordering::Relaxed) {
            if std::time::Instant::now() >= next {
                let now = clock.now_ms();
                kw.tick(now);
                if now.saturating_sub(swept) >= keep::HOUR_MS {
                    for (wf, _, _) in kw.files() {
                        keep::sweep(&wf, now);
                    }
                    swept = now;
                }
                next = std::time::Instant::now() + every;
            }
            thread::sleep(Duration::from_millis(20));
        }
        kw.stop_all(clock.now_ms());
    })
}
