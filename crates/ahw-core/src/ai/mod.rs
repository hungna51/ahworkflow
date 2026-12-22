//! The `ai` block (G4 plan.md §6, §10, §12): builds the prompt, asks the model, runs the
//! tools it asks for and asks again until it answers. One run of this loop is one attempt of
//! the block; a retry (G1) starts it again from the first message.

pub mod cost;
pub mod end;
pub mod keep;
pub mod keep_compact;
pub mod keepwarm;
pub mod limits;
pub mod models;
pub mod provider;
pub mod skill;
pub mod tool;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::assistant::Redactor;
use crate::context::Context;
use crate::events::{self, Event, EventKind};
use crate::plugin::{self, Live};
use crate::registry::{RunInput, Runner};
use crate::secrets;
use keep::{Conversation, SavedMessage, Start};
use limits::Limits;
use models::{CachePrices, ModelDef, ModelKind, ModelOptions, Models};
use provider::{Anthropic, CacheTtl, CacheUsage, Cli, Message, OpenAi, Provider, ProviderError};
use provider::{Request, Response};
use provider::{ToolCall, ToolSpec};

/// Longest one call to a model may take (plan.md §10); `timeout_s` can only shorten it.
const CALL_TIMEOUT: Duration = Duration::from_secs(120);
/// How often the block looks at its cancel flag while a call is in flight (plan.md §10).
const POLL: Duration = Duration::from_millis(100);
/// Largest share of the context window the input may fill before the next call (spec B10).
const WINDOW_PERCENT: u64 = 95;
/// `args` and `summary` of the tool events are cut to this many bytes (plan.md §12).
const CUT: usize = 4096;
const STOPPED: &str = "stopped: the job was cancelled";

/// The runner of the `ai` block. It holds only a weak handle to `ctx`, which owns it.
pub fn runner(ctx: &Context) -> Runner {
    let weak = ctx.downgrade();
    Arc::new(move |input: &RunInput| {
        let ctx = weak
            .upgrade()
            .ok_or_else(|| "the host is gone".to_owned())?;
        run(&ctx, input)
    })
}

struct Config {
    model: Option<String>,
    prompt: String,
    skills: Vec<String>,
    tools: Vec<String>,
    allow_irreversible: Vec<String>,
    max_steps: u64,
    timeout: Duration,
    keep: bool,
    /// `keep_key` as written, with `{{in.*}}` not yet replaced; empty is allowed.
    keep_key: String,
    keep_hours: u64,
    keepwarm: bool,
    keepwarm_cap_usd: f64,
    keepwarm_breakeven: bool,
}

impl Config {
    fn read(config: &Map<String, Value>) -> Result<Self, String> {
        let text = |k: &str| config.get(k).and_then(Value::as_str).map(str::to_owned);
        let list = |k: &str| -> Vec<String> {
            let items = config.get(k).and_then(Value::as_array);
            let strings = items.into_iter().flatten().filter_map(Value::as_str);
            strings.map(str::to_owned).collect()
        };
        let timeout_s = config.get("timeout_s").and_then(Value::as_f64);
        let timeout_s = timeout_s.unwrap_or(plugin::DEFAULT_TIMEOUT_S as f64);
        Ok(Self {
            model: text("model"),
            prompt: text("prompt").ok_or("config `prompt` is required")?,
            skills: list("skills"),
            tools: list("tools"),
            allow_irreversible: list("allow_irreversible"),
            max_steps: config
                .get("max_steps")
                .and_then(Value::as_u64)
                .unwrap_or(20),
            timeout: Duration::try_from_secs_f64(timeout_s)
                .map_err(|_| format!("bad `timeout_s` {timeout_s}"))?,
            keep: config.get("keep").and_then(Value::as_bool).unwrap_or(false),
            keep_key: text("keep_key").unwrap_or_default(),
            keep_hours: keep_hours(config)?,
            keepwarm: config
                .get("keepwarm")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            keepwarm_cap_usd: config
                .get("keepwarm_cap_usd")
                .and_then(Value::as_f64)
                .unwrap_or(0.5),
            keepwarm_breakeven: config
                .get("keepwarm_breakeven")
                .and_then(Value::as_bool)
                .unwrap_or(true),
        })
    }
}

/// `workspaces/<block>/<job>` under the workflow folder, which the block runner is not told
/// otherwise: the workflow folder and the block id.
pub(super) fn locate(workspace: &Path) -> Result<(PathBuf, String), String> {
    let block = workspace.parent();
    let found = block.and_then(|b| Some((b.parent()?.parent()?, b.file_name()?)));
    found
        .map(|(dir, name)| (dir.to_owned(), name.to_string_lossy().into_owned()))
        .ok_or_else(|| format!("{} is not a job workspace", workspace.display()))
}

/// The key comes from the variable, else the `secrets` service of `ctx` (G5a plan.md §3).
pub fn provider_for(
    ctx: Option<&Context>,
    def: &ModelDef,
    workspace: &Path,
) -> Result<Arc<dyn Provider>, ProviderError> {
    let key = || {
        let store = ctx.and_then(secrets::store);
        secrets::resolve_key(def, |name| std::env::var(name).ok(), store.as_deref())
    };
    let options = ctx
        .and_then(|c| c.service::<Models>("ai.models"))
        .and_then(|m| m.load_options().remove(&def.id))
        .unwrap_or_default();
    Ok(match def.kind {
        ModelKind::OpenAi => Arc::new(OpenAi::with_key(def, key()?).with_options(options)),
        ModelKind::Anthropic => Arc::new(Anthropic::with_key(def, key()?)?.with_options(options)),
        ModelKind::Cli => Arc::new(Cli::from_def(def, workspace)?.with_options(options)),
    })
}

/// Provides the `ai.ping` service ("Thử kết nối", spec 2): one short message through
/// the same provider the block uses, no tools. The app and `ahw` both call it.
pub fn provide_ping(ctx: &Context) -> crate::context::Registration {
    let weak = ctx.downgrade();
    let ping: models::Ping = Arc::new(move |def: &ModelDef| {
        let req = Request {
            system: String::new(),
            messages: vec![Message::User("ping".to_owned())],
            tools: vec![],
            timeout: CALL_TIMEOUT,
        };
        // A CLI model runs somewhere harmless: there is no job workspace here.
        provider_for(weak.upgrade().as_ref(), def, &std::env::temp_dir())
            .and_then(|p| p.complete(&req))
            .map(|_| ())
            .map_err(|e| e.to_string())
    });
    ctx.provide("ai.ping", ping)
}

/// The conversation a job keeps (G12): its key, the turns before this job's, and the lock of the key.
struct Keeping {
    key: String,
    base: Vec<SavedMessage>,
    /// For a `cli` model: the turns before this job's (their sessions).
    history: Vec<keep::CliTurn>,
    /// For a `cli` model that goes on: how many turns the conversation had.
    resumed: Option<u64>,
    _lock: keep::KeyLock,
}

/// `keep_hours` of the config: a whole number from 1 to 72, default 8 (item 4).
fn keep_hours(config: &Map<String, Value>) -> Result<u64, String> {
    crate::registry::validate_keep(config).map_err(|e| e.to_string())?;
    Ok(config
        .get("keep_hours")
        .and_then(Value::as_u64)
        .unwrap_or(keep::DEFAULT_HOURS))
}

/// What one run needs besides its config.
struct Agent<'a> {
    ctx: &'a Context,
    input: &'a RunInput<'a>,
    dir: PathBuf,
    block: String,
    def: ModelDef,
    provider: Arc<dyn Provider>,
    limits: Option<Arc<Limits>>,
    /// Set when the job is cancelled; also kills the tool or CLI running now.
    live: Live,
    /// Masks what the app knows to hide; set when the job keeps a conversation.
    masker: OnceLock<Redactor>,
    prices: OnceLock<CachePrices>,
}

fn run(ctx: &Context, input: &RunInput) -> Result<Map<String, Value>, String> {
    let cfg = Config::read(input.config)?;
    let (dir, block) = locate(input.workspace)?;
    let models = ctx
        .service::<Models>("ai.models")
        .ok_or("chưa có danh sách model")?;
    let def = models
        .resolve(&block, cfg.model.as_deref())
        .map_err(|e| e.to_string())?;
    let provider = provider_for(Some(ctx), &def, input.workspace).map_err(|e| e.to_string())?;
    let agent = Agent {
        ctx,
        input,
        dir,
        block,
        def,
        provider,
        limits: ctx.service("ai.limits"),
        live: Live::register(input.workspace),
        masker: OnceLock::new(),
        prices: OnceLock::new(),
    };
    let text = agent.converse(&cfg)?;
    Ok(Map::from_iter([("out".to_owned(), Value::String(text))]))
}

impl Agent<'_> {
    fn converse(&self, cfg: &Config) -> Result<String, String> {
        let system = self.system(&cfg.skills)?;
        let prompt = plugin::expand(&cfg.prompt, self.input.inputs)?;
        let specs = self.tool_specs(&cfg.tools)?;
        // A job of the same key goes first; the wait is not part of `timeout_s` (item 14).
        let key = self.keep_key(cfg)?;
        let lock = key.as_ref().map(|k| self.lock(k)).transpose()?;
        let started = Instant::now();
        let keeping = match (key, lock) {
            (Some(key), Some(lock)) => Some(self.begin(cfg, key, lock, &prompt, started)?),
            _ => None,
        };
        if self.def.kind == ModelKind::Cli
            && let Some(k) = keeping
        {
            return self.converse_cli(cfg, k, system, prompt, started);
        }
        let kept = keeping.as_ref().map_or(0, |k| k.base.len());
        let mut messages: Vec<Message> = keeping
            .iter()
            .flat_map(|k| &k.base)
            .map(SavedMessage::to_message)
            .collect();
        messages.push(Message::User(prompt));
        let mut last_in = 0;
        let mut cold = 0.0;
        for step in 1..=cfg.max_steps {
            self.check_window(last_in, step)?;
            let left = cfg.timeout.saturating_sub(started.elapsed());
            if left.is_zero() {
                return Err(format!("hết giờ ({} giây)", cfg.timeout.as_secs()));
            }
            let request = Request {
                system: system.clone(),
                messages: messages.clone(),
                tools: specs.clone(),
                timeout: left.min(self.call_timeout()),
            };
            let (reply, usage) = self.ask(request)?;
            last_in = reply.tokens_in;
            if step == 1 && usage.write > 0 && usage.read == 0 && kept > 0 {
                cold = self.write_usd(&usage);
            }
            if reply.tool_calls.is_empty() {
                self.emit(EventKind::AiFinal { steps: step })?;
                if let Some(k) = &keeping {
                    self.save(cfg, k, &messages[kept..], &reply.text, cold, usage)?;
                }
                return Ok(reply.text);
            }
            if step == cfg.max_steps {
                break;
            }
            let grant = tool::Grant {
                tools: &cfg.tools,
                allow_irreversible: &cfg.allow_irreversible,
            };
            let answers = self.run_tools(&reply.tool_calls, &grant)?;
            messages.push(Message::Assistant {
                text: reply.text,
                tool_calls: reply.tool_calls,
            });
            messages.extend(answers);
        }
        Err(format!("quá số bước (max_steps = {})", cfg.max_steps))
    }

    /// The key of this job's conversation; `None` when the module does not keep, or the key is
    /// bad (items 2, 3).
    fn keep_key(&self, cfg: &Config) -> Result<Option<String>, String> {
        if !cfg.keep || cfg.keep_key.trim().is_empty() {
            return Ok(None);
        }
        // A key that cannot be made (an unknown `{{in.*}}`) is a bad key: the job runs (item 3).
        let key = plugin::expand(&cfg.keep_key, self.input.inputs).unwrap_or_default();
        if key.trim().is_empty() || key.chars().count() > keep::KEY_MAX {
            self.keep_event("off", "", 0, "bad_key")?;
            return Ok(None);
        }
        Ok(Some(key))
    }

    fn keep_path(&self, key: &str) -> PathBuf {
        keep::conversation_path(&self.dir, &self.block, key)
    }

    fn lock(&self, key: &str) -> Result<keep::KeyLock, String> {
        let path = self.keep_path(key);
        match keep::lock(&path, || self.live.killed()).map_err(|e| e.to_string())? {
            Some(lock) => Ok(lock),
            None => Err(STOPPED.to_owned()),
        }
    }

    fn keep_event(&self, action: &str, key: &str, turns: u64, reason: &str) -> Result<(), String> {
        self.emit(EventKind::AiKeep {
            action: action.to_owned(),
            key: key.to_owned(),
            turns,
            reason: reason.to_owned(),
        })
    }

    /// Reads the conversation of `key` and decides to go on from it or start fresh (items 7,
    /// 8, 13, 15, 16, 18), and says which in the log (item 20).
    fn begin(
        &self,
        cfg: &Config,
        key: String,
        lock: keep::KeyLock,
        prompt: &str,
        started: Instant,
    ) -> Result<Keeping, String> {
        let _ = self.masker.set(keep::redactor(self.ctx));
        let path = self.keep_path(&key);
        let tools = keep::tools_hash(&cfg.tools);
        let now = keep::clock(self.ctx).now_ms();
        let job = self.input.job;
        let loaded = keep::load(&path);
        // A new turn ends the warm-keeping of the conversation (item 34).
        if let keep::Loaded::Found(c) = &loaded
            && c.keepwarm.as_ref().is_some_and(|w| w.state == "on")
        {
            keepwarm::log_stop(&self.dir, &self.block, &key, "new_turn", now);
            let mut stopped = c.clone();
            if let Some(w) = stopped.keepwarm.as_mut() {
                w.state = "off".to_owned();
                w.reason = "new_turn".to_owned();
            }
            let bytes = serde_json::to_vec(&stopped).map_err(|e| e.to_string())?;
            keep::write(&path, &bytes).map_err(|e| e.to_string())?;
        }
        let start = keep::decide(loaded, now, cfg.keep_hours, &self.def.id, &tools, job);
        let cli = self.def.kind == ModelKind::Cli;
        let mut history = vec![];
        let mut resumed = None;
        let (base, action, reason, turns) = match start {
            Start::Fresh(reason) => {
                if reason == "unreadable" {
                    keep::discard(&path);
                }
                (vec![], "fresh", reason, 0)
            }
            Start::Resume(conv) => {
                if cli {
                    // The CLI keeps the words; what is kept here is the list of sessions.
                    history = conv.sessions;
                    resumed = Some(history.len() as u64);
                    (vec![], "resume", "", resumed.unwrap_or(0))
                } else {
                    let turns = conv.turn_count();
                    match self.fit(cfg, conv.turns, prompt, started)? {
                        Some(base) => (base, "resume", "", turns),
                        None => (vec![], "fresh", "too_long", 0),
                    }
                }
            }
        };
        // A `cli` model that goes on says so after the run: it may find the session gone.
        if resumed.is_none() {
            self.keep_event(action, &key, turns, reason)?;
        }
        let ttl = if cfg.keepwarm {
            CacheTtl::Hour1
        } else {
            CacheTtl::Minutes5
        };
        self.provider.cache(Some(ttl), base.len());
        Ok(Keeping {
            key,
            base,
            history,
            resumed,
            _lock: lock,
        })
    }

    /// The old messages as they will be sent: as they are, or with the oldest turns summarised
    /// when with the prompt they pass 80% of the window. `None`: it cannot be made to fit.
    fn fit(
        &self,
        cfg: &Config,
        mut old: Vec<SavedMessage>,
        prompt: &str,
        started: Instant,
    ) -> Result<Option<Vec<SavedMessage>>, String> {
        let window = self.def.context_tokens;
        let prompt_tokens = prompt.chars().count() as u64 / 4;
        if !keep_compact::too_long(&old, prompt_tokens, window) {
            return Ok(Some(old));
        }
        let cut = keep_compact::cut_point(&old, window);
        let recent = old.split_off(cut);
        let left = cfg.timeout.saturating_sub(started.elapsed());
        let summary = match self.summarise(&old, left) {
            Ok(text) => text,
            Err(e) if e == STOPPED => return Err(e),
            Err(_) => return Ok(None),
        };
        let mut fitted = vec![SavedMessage::Summary { text: summary }];
        fitted.extend(recent);
        let still_long = keep_compact::too_long(&fitted, prompt_tokens, window);
        Ok((!still_long).then_some(fitted))
    }

    /// Asks the model to summarise `items`; the call is logged and costed like any other.
    fn summarise(&self, items: &[SavedMessage], left: Duration) -> Result<String, String> {
        if left.is_zero() {
            return Err("hết giờ".to_owned());
        }
        let request = Request {
            system: keep_compact::SUMMARY_PROMPT.to_owned(),
            messages: vec![Message::User(keep_compact::render(items))],
            tools: vec![],
            timeout: left.min(self.call_timeout()),
        };
        let (reply, _) = self.ask(request)?;
        match reply.text.trim() {
            "" => Err("tóm tắt rỗng".to_owned()),
            _ => Ok(reply.text),
        }
    }

    /// Saves the turn just finished with the ones before it (items 6, 10, 17, 22, 23).
    fn save(
        &self,
        cfg: &Config,
        keeping: &Keeping,
        turn: &[Message],
        answer: &str,
        cold: f64,
        usage: CacheUsage,
    ) -> Result<(), String> {
        let mut turns = keeping.base.clone();
        turns.extend(turn.iter().map(SavedMessage::from_message));
        turns.push(SavedMessage::Assistant {
            text: answer.to_owned(),
            tool_calls: vec![],
        });
        let mut conv = Conversation {
            key: keeping.key.clone(),
            model: self.def.id.clone(),
            tools_hash: keep::tools_hash(&cfg.tools),
            keep_hours: cfg.keep_hours,
            updated_ms: keep::clock(self.ctx).now_ms(),
            last_job: self.input.job.to_owned(),
            turns,
            cold_write_usd: cold,
            keepwarm: self.warm_after(cfg, usage),
            sessions: vec![],
            note: None,
        };
        let path = self.keep_path(&keeping.key);
        let mut bytes = self.encode(&conv)?;
        if bytes.len() as u64 > keep::MAX_BYTES {
            // The turns before this job's are summarised; this job's own stay whole.
            self.provider.cache(None, 0);
            let at = keeping.base.len();
            let summary = match at {
                0 => None,
                _ => self.summarise(&conv.turns[..at], self.call_timeout()).ok(),
            };
            if let Some(text) = summary {
                let own = conv.turns.split_off(at);
                conv.turns = vec![SavedMessage::Summary { text }];
                conv.turns.extend(own);
                bytes = self.encode(&conv)?;
            }
            if bytes.len() as u64 > keep::MAX_BYTES {
                keep::discard(&path);
                return self.keep_event("off", &keeping.key, 0, "too_big");
            }
        }
        keep::write(&path, &bytes).map_err(|e| format!("không lưu được hội thoại: {e}"))
    }

    /// The warm-keeping the turn just saved starts, if the module asks for it (item 31).
    fn warm_after(&self, cfg: &Config, usage: CacheUsage) -> Option<keepwarm::Warm> {
        if !cfg.keepwarm {
            return None;
        }
        let models = self.ctx.service::<Models>("ai.models");
        let options = models
            .and_then(|m| m.load_options().remove(&self.def.id))
            .unwrap_or_default();
        Some(keepwarm::after_turn(&keepwarm::Plan {
            def: &self.def,
            options: &options,
            cap_usd: cfg.keepwarm_cap_usd,
            breakeven: cfg.keepwarm_breakeven,
            usage,
            now_ms: keep::clock(self.ctx).now_ms(),
        }))
    }

    /// The conversation as the json that goes to disk, with every secret masked (item 22).
    fn encode(&self, conv: &Conversation) -> Result<Vec<u8>, String> {
        let value = serde_json::to_value(conv).map_err(|e| e.to_string())?;
        let value = self
            .masker
            .get()
            .map_or(value.clone(), |m| m.redact_value(&value));
        serde_json::to_vec(&value).map_err(|e| e.to_string())
    }

    /// `text` with the secrets the app knows hidden; as it is when the job keeps nothing.
    fn mask(&self, text: &str) -> String {
        self.masker
            .get()
            .map_or_else(|| text.to_owned(), |m| m.redact(text))
    }

    /// The skills joined in the order given; a skill needs the `ai.skills` folder.
    fn system(&self, skills: &[String]) -> Result<String, String> {
        system_prompt_of(self.ctx, skills)
    }

    fn tool_specs(&self, names: &[String]) -> Result<Vec<ToolSpec>, String> {
        tool_specs_of(self.ctx, names)
    }

    /// Refuses a call once the last answer's input filled the window (spec B10).
    fn check_window(&self, last_in: u64, step: u64) -> Result<(), String> {
        let window = self.def.context_tokens;
        if step > 1 && window > 0 && last_in.saturating_mul(100) > window * WINDOW_PERCENT {
            return Err(format!(
                "vượt cửa sổ ngữ cảnh: {last_in} / {window} token (quá {WINDOW_PERCENT}%)"
            ));
        }
        Ok(())
    }

    /// Runs the calls in order; a failing tool is an answer for the model, not a block error.
    fn run_tools(&self, calls: &[ToolCall], grant: &tool::Grant) -> Result<Vec<Message>, String> {
        let mut answers = Vec::new();
        for call in calls {
            self.emit(EventKind::AiToolCall {
                tool: call.name.clone(),
                args: cut(&self.mask(&call.input.to_string())),
            })?;
            let (workspace, job) = (self.input.workspace, self.input.job);
            let hide = self.masker.get().map(Redactor::secrets).unwrap_or_default();
            let result = tool::call_hiding(
                self.ctx,
                &call.name,
                &call.input,
                grant,
                workspace,
                job,
                &hide,
            );
            // The engine logs a `ToolRun` from this file; a tool is not a process block.
            let _ = fs::remove_file(workspace.join(plugin::REPORT_FILE));
            if self.live.killed() {
                return Err(STOPPED.to_owned());
            }
            let (ok, content) = match result {
                Ok(Value::String(s)) => (true, s),
                Ok(v) => (true, v.to_string()),
                Err(e) => (false, e),
            };
            self.emit(EventKind::AiToolResult {
                tool: call.name.clone(),
                ok,
                summary: cut(&self.mask(&content)),
            })?;
            answers.push(Message::Tool {
                id: call.id.clone(),
                content,
            });
        }
        Ok(answers)
    }

    /// The turn of a `cli` model that keeps (G12 items 40 to 43): goes on in the session of the
    /// last turn when it can, and keeps the list of sessions in place of the words.
    fn converse_cli(
        &self,
        cfg: &Config,
        k: Keeping,
        system: String,
        prompt: String,
        started: Instant,
    ) -> Result<String, String> {
        let options = self.options();
        let can_resume = !options.resume_args.is_empty();
        let mut resume = k.history.last().map(|t| t.session.clone());
        let mut prev_total = k.history.last().map_or(0.0, |t| t.total_usd);
        let mut event = k.resumed.map(|n| ("resume", "", n));
        let answer = loop {
            let left = cfg.timeout.saturating_sub(started.elapsed());
            if left.is_zero() {
                return Err(format!("hết giờ ({} giây)", cfg.timeout.as_secs()));
            }
            let request = Request {
                // A session already has the system part; only the new prompt goes.
                system: if resume.is_some() {
                    String::new()
                } else {
                    system.clone()
                },
                messages: vec![Message::User(prompt.clone())],
                tools: vec![],
                timeout: left.min(self.call_timeout()),
            };
            match self.ask_session(request, resume.clone(), prev_total) {
                Ok(answer) => break answer,
                // The CLI no longer has the session: run again as a new one (item 41).
                Err(e) if resume.is_some() && e.contains("không còn phiên cũ") => {
                    resume = None;
                    prev_total = 0.0;
                    event = Some(("fresh", "session_missing", 0));
                }
                Err(e) => return Err(e),
            }
        };
        if let Some((action, reason, turns)) = event {
            self.keep_event(action, &k.key, turns, reason)?;
        }
        self.emit(EventKind::AiFinal { steps: 1 })?;
        let history = if resume.is_some() { k.history } else { vec![] };
        let mut sessions = history;
        let note = match (&answer.session, can_resume) {
            (_, false) => Some("no_resume".to_owned()),
            (None, true) => Some("no_session".to_owned()),
            _ => None,
        };
        if let Some(session) = answer.session.clone() {
            sessions.push(keep::CliTurn {
                job: self.input.job.to_owned(),
                session,
                total_usd: answer.total_usd.unwrap_or(prev_total),
            });
        }
        // The ping needs a session to go on in and numbers of the cache from the CLI (item 44).
        let warm = self.warm_after(cfg, answer.usage).map(|w| {
            if answer.session.is_none() {
                keepwarm::Warm {
                    state: "off".to_owned(),
                    reason: "cli_no_cache".to_owned(),
                    ..keepwarm::Warm::default()
                }
            } else {
                w
            }
        });
        let conv = Conversation {
            key: k.key.clone(),
            model: self.def.id.clone(),
            tools_hash: keep::tools_hash(&cfg.tools),
            keep_hours: cfg.keep_hours,
            updated_ms: keep::clock(self.ctx).now_ms(),
            last_job: self.input.job.to_owned(),
            turns: vec![],
            cold_write_usd: 0.0,
            keepwarm: warm,
            sessions,
            note,
        };
        let bytes = self.encode(&conv)?;
        keep::write(&self.keep_path(&k.key), &bytes)
            .map_err(|e| format!("không lưu được hội thoại: {e}"))?;
        Ok(answer.reply.text)
    }

    /// Longest one call to the model of this module: its `call_timeout_s` (at most an hour), else 120 s.
    fn call_timeout(&self) -> Duration {
        match self.options().call_timeout_s {
            Some(s) => Duration::from_secs(s.clamp(1, 3600)),
            None => CALL_TIMEOUT,
        }
    }

    /// The options of the model of this module.
    fn options(&self) -> ModelOptions {
        let models = self.ctx.service::<Models>("ai.models");
        models
            .and_then(|m| m.load_options().remove(&self.def.id))
            .unwrap_or_default()
    }

    /// One run of a `cli` model in a session, logged as `AiCall`, `AiCache` and, when the CLI
    /// reports the money of the session, `AiCliCost` with the rise since `prev_total`.
    fn ask_session(
        &self,
        request: Request,
        resume: Option<String>,
        prev_total: f64,
    ) -> Result<provider::CliAnswer, String> {
        let at = Instant::now();
        let answer = self.call(move |p| p.complete_session(&request, resume.as_deref()))?;
        let reply = &answer.reply;
        self.emit(EventKind::AiCall {
            model: self.def.id.clone(),
            tokens_in: reply.tokens_in,
            tokens_out: reply.tokens_out,
            price_in: self.def.price_in,
            price_out: self.def.price_out,
            duration_ms: at.elapsed().as_millis() as u64,
        })?;
        let mut usage = answer.usage;
        if usage.input + usage.write + usage.read == 0 {
            usage.input = reply.tokens_in;
        }
        let p = self.prices();
        self.emit(EventKind::AiCache {
            input: usage.input,
            cache_write: usage.write,
            cache_write_1h: usage.write_1h,
            cache_read: usage.read,
            output: reply.tokens_out,
            price_cache_read: p.read,
            price_cache_write_5m: p.write_5m,
            price_cache_write_1h: p.write_1h,
        })?;
        if let Some(total) = answer.total_usd {
            self.emit(EventKind::AiCliCost {
                usd: (total - prev_total).max(0.0),
            })?;
        }
        Ok(answer)
    }

    /// One call, on its own thread (a call in flight cannot be aborted, plan.md §10): waits
    /// for a free slot of the model, then for the answer, and gives up at once on a cancel.
    fn complete(&self, request: Request) -> Result<(Response, CacheUsage), String> {
        self.call(move |p| p.complete_detailed(&request))
    }

    /// [`Agent::complete`] for any call of the provider.
    fn call<T: Send + 'static>(
        &self,
        call: impl FnOnce(Arc<dyn Provider>) -> Result<T, ProviderError> + Send + 'static,
    ) -> Result<T, String> {
        let is_stopped = || self.live.killed();
        let _slot = match &self.limits {
            Some(l) => Some(
                l.acquire(&self.def.id, self.def.max_parallel, is_stopped)
                    .ok_or(STOPPED)?,
            ),
            None => None,
        };
        let (tx, rx) = mpsc::channel();
        let provider = Arc::clone(&self.provider);
        thread::spawn(move || drop(tx.send(call(provider))));
        loop {
            match rx.recv_timeout(POLL) {
                Ok(answer) => return answer.map_err(|e| e.to_string()),
                Err(RecvTimeoutError::Timeout) if is_stopped() => return Err(STOPPED.to_owned()),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err("the model call failed".into()),
            }
        }
    }

    /// One call, logged as an `AiCall`, and an `AiCache` after it for a module that keeps or
    /// whose answer reported cache numbers (G12 items 26, 28; Analyze 2).
    fn ask(&self, request: Request) -> Result<(Response, CacheUsage), String> {
        let at = Instant::now();
        let (reply, usage) = self.complete(request)?;
        self.emit(EventKind::AiCall {
            model: self.def.id.clone(),
            tokens_in: reply.tokens_in,
            tokens_out: reply.tokens_out,
            price_in: self.def.price_in,
            price_out: self.def.price_out,
            duration_ms: at.elapsed().as_millis() as u64,
        })?;
        let keeping = self.masker.get().is_some();
        if keeping || usage.read + usage.write > 0 {
            let p = self.prices();
            self.emit(EventKind::AiCache {
                input: usage.input,
                cache_write: usage.write,
                cache_write_1h: usage.write_1h,
                cache_read: usage.read,
                output: reply.tokens_out,
                price_cache_read: p.read,
                price_cache_write_5m: p.write_5m,
                price_cache_write_1h: p.write_1h,
            })?;
        }
        Ok((reply, usage))
    }

    /// The cache prices of the model: set ones, else the input price (item 27).
    fn prices(&self) -> CachePrices {
        *self.prices.get_or_init(|| {
            let models = self.ctx.service::<Models>("ai.models");
            let options = models.and_then(|m| m.load_options().remove(&self.def.id));
            options.unwrap_or_default().cache_prices(self.def.price_in)
        })
    }

    /// What the cache write of `usage` cost, in USD.
    fn write_usd(&self, usage: &CacheUsage) -> f64 {
        let p = self.prices();
        let hour = usage.write_1h as f64;
        let five = usage.write.saturating_sub(usage.write_1h) as f64;
        (five * p.write_5m + hour * p.write_1h) / 1e6
    }

    fn emit(&self, kind: EventKind) -> Result<(), String> {
        let event = Event::now(self.input.job, &self.block, kind);
        events::record(self.ctx, &self.dir, &event).map_err(|e| e.to_string())
    }
}

/// `text` cut to [`CUT`] bytes on a character boundary, with `...` where it was cut.
fn cut(text: &str) -> String {
    if text.len() <= CUT {
        return text.to_owned();
    }
    let end = (0..=CUT)
        .rev()
        .find(|&n| text.is_char_boundary(n))
        .unwrap_or(0);
    format!("{}...", &text[..end])
}

/// The skills joined in the order given; a skill needs the `ai.skills` folder.
pub(crate) fn system_prompt_of(ctx: &Context, skills: &[String]) -> Result<String, String> {
    if skills.is_empty() {
        return Ok(String::new());
    }
    let dir = (ctx.service::<skill::SkillsDir>("ai.skills")).ok_or("chưa có thư mục skill")?;
    skill::system_prompt(&dir.0, skills)
}

/// The tools as the model is told of them.
pub(crate) fn tool_specs_of(ctx: &Context, names: &[String]) -> Result<Vec<ToolSpec>, String> {
    names
        .iter()
        .map(|name| {
            let def = tool::get(ctx, name).ok_or(format!("không có công cụ `{name}`"))?;
            let schema = match &def.input_schema {
                Value::Null => json!({ "type": "object" }),
                schema => schema.clone(),
            };
            Ok(ToolSpec {
                name: def.name.clone(),
                description: def.description.clone(),
                input_schema: schema,
            })
        })
        .collect()
}
