//! The control protocol over one Claude Code process: the command line, the `initialize`
//! handshake, the replies, AHW's tools as an in-process MCP server, and the warm ping.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{Cli, Engine, Mode, Pipe, ULTRA};
use crate::ai::provider::ToolSpec;
use crate::assistant::engines::{Info, claude_limits, claude_models};

pub(crate) const POLL: Duration = Duration::from_millis(50);
/// How long the process may take to answer `initialize`.
const START_TIMEOUT: Duration = Duration::from_secs(60);
const PING_TIMEOUT: Duration = Duration::from_secs(120);
const PING_TEXT: &str = "Trả lời đúng một chữ: OK";
const USAGE_TIMEOUT: Duration = Duration::from_secs(30);
pub(crate) const STRICT_MCP: &str = "--strict-mcp-config";
/// A plugin of the user's Claude Code that puts every tool result over 4 KB away and points at
/// its own MCP tool. The strict configuration leaves that tool out, so the AI would be blind.
const HIDES_RESULTS: &str = "context-mode@context-mode";
const TIMERS: &str = "CronCreate,CronDelete,CronList,ScheduleWakeup";
const MCP_CONFIG: &str = r#"{"mcpServers":{"ahw":{"type":"sdk","name":"ahw"}}}"#;

/// What a session was started with. A ping sends the same, or it would miss the cache.
#[derive(Clone, Default)]
pub(crate) struct Setup {
    pub system: String,
    pub tools: Vec<ToolSpec>,
    /// `--strict-mcp-config` and the extra environment of an order session.
    pub strict_mcp: bool,
    /// AHW keeps the times (G25): Claude Code's own timers end with its process.
    pub own_timer: bool,
    pub env: Vec<(String, String)>,
    /// Folders of an order session besides its own, so Claude Code does not ask for them.
    pub add_dirs: Vec<String>,
    /// A tool declared under another name, to the name AHW runs it by.
    pub aliases: HashMap<String, String>,
}

// shortcut: kept in memory, so a ping for a session of an earlier run of the app sends no
// tools and misses the cache; save it beside the chat if warm keeping must survive a restart.
static SETUPS: Mutex<Option<HashMap<String, Setup>>> = Mutex::new(None);

pub(crate) fn remember(session: &str, setup: &Setup) {
    let mut all = SETUPS.lock().unwrap_or_else(PoisonError::into_inner);
    all.get_or_insert_default()
        .insert(session.to_owned(), setup.clone());
}

fn recall(session: &str) -> Setup {
    let all = SETUPS.lock().unwrap_or_else(PoisonError::into_inner);
    all.as_ref()
        .and_then(|a| a.get(session).cloned())
        .unwrap_or_default()
}

impl Setup {
    /// What the setup adds to a command line.
    fn extra_args(&self) -> Vec<String> {
        let mut out: Vec<String> = (self.add_dirs.iter())
            .flat_map(|d| ["--add-dir".to_owned(), d.clone()])
            .collect();
        if self.strict_mcp {
            out.push(STRICT_MCP.to_owned());
        }
        if self.own_timer {
            out.extend(["--disallowedTools", TIMERS].map(str::to_owned));
        }
        out
    }
}

/// The command line. `resume` carries a session on.
pub(crate) fn args(
    engine: &Engine,
    cwd: &Path,
    resume: Option<&str>,
    setup: &Setup,
) -> Vec<String> {
    let mut out: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--permission-prompt-tool",
        "stdio",
        "--permission-mode",
        engine.mode.flag(),
    ]
    .map(str::to_owned)
    .into();
    let mut pair = |flag: &str, value: String| out.extend([flag.to_owned(), value]);
    // One `--settings` for all of them: Claude Code takes one.
    let mut settings = serde_json::Map::new();
    if let Some(m) = &engine.model {
        pair("--model", m.clone());
    }
    if let Some(e) = &engine.effort {
        let level = e.strip_suffix(ULTRA);
        pair("--effort", level.unwrap_or(e).to_owned());
        if level.is_some() {
            settings.insert("ultracode".into(), json!(true));
        }
    }
    if setup.strict_mcp {
        settings.insert("enabledPlugins".into(), json!({HIDES_RESULTS: false}));
    }
    if !settings.is_empty() {
        pair("--settings", Value::Object(settings).to_string());
    }
    for d in engine.dirs.iter().filter(|d| d.as_path() != cwd) {
        pair("--add-dir", d.to_string_lossy().into_owned());
    }
    if let Some(id) = resume {
        pair("--resume", id.to_owned());
    }
    pair("--mcp-config", MCP_CONFIG.to_owned());
    // AHW's own levels are enforced by the app.
    pair("--allowedTools", "mcp__ahw__*".to_owned());
    if !setup.system.is_empty() {
        pair("--append-system-prompt", setup.system.clone());
    }
    out.extend(setup.extra_args());
    out
}

/// One process and the lines read ahead of their turn.
pub(crate) struct Wire {
    pipe: Box<dyn Pipe>,
    backlog: VecDeque<Value>,
    /// The answer to `initialize`.
    hello: Value,
}

impl Wire {
    /// Starts the process and does the handshake, with the hook before every tool.
    pub fn open(
        engine: &Engine,
        args: &[String],
        env: &[(String, String)],
        cwd: &Path,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let mut wire = Self {
            pipe: engine.cli.open_with_env(args, cwd, env)?,
            backlog: VecDeque::new(),
            hello: Value::Null,
        };
        wire.send(
            &json!({"type": "control_request", "request_id": "init", "request": {
                "subtype": "initialize",
                "hooks": {"PreToolUse": [
                    {"matcher": null, "hookCallbackIds": ["h0"], "timeout": 600}
                ]},
            }}),
        )?;
        let started = Instant::now();
        let mut early = VecDeque::new();
        while !cancel.load(Ordering::SeqCst) {
            match wire.recv(POLL)? {
                Some(mut v) if v["type"] == "control_response" => {
                    if v["response"]["subtype"] == "error" {
                        let why = v["response"]["error"].as_str().unwrap_or("?");
                        return Err(format!("Claude Code không khởi động được: {why}"));
                    }
                    wire.hello = v["response"]["response"].take();
                    wire.backlog = early;
                    return Ok(wire);
                }
                Some(v) => early.push_back(v),
                None if started.elapsed() > START_TIMEOUT => {
                    return Err("Claude Code không trả lời khi khởi động".into());
                }
                None => {}
            }
        }
        Ok(wire)
    }

    pub fn send(&mut self, value: &Value) -> Result<(), String> {
        self.pipe.send(&value.to_string())
    }

    /// The next JSON line; anything else is skipped.
    pub fn recv(&mut self, wait: Duration) -> Result<Option<Value>, String> {
        if let Some(v) = self.backlog.pop_front() {
            return Ok(Some(v));
        }
        let line = self.pipe.recv(wait)?;
        Ok(line.and_then(|l| serde_json::from_str(&l).ok()))
    }

    /// The next line from the process itself, not one kept back.
    pub fn recv_new(&mut self, wait: Duration) -> Result<Option<Value>, String> {
        let line = self.pipe.recv(wait)?;
        Ok(line.and_then(|l| serde_json::from_str(&l).ok()))
    }

    /// Keeps a line read while waiting for something else.
    pub fn keep(&mut self, value: Value) {
        self.backlog.push_back(value);
    }

    pub fn user(&mut self, content: Vec<Value>) -> Result<(), String> {
        self.send(&json!({"type": "user", "parent_tool_use_id": null,
            "message": {"role": "user", "content": content}}))
    }

    /// A message in the middle of a turn. Claude Code tells by `id` (a UUID) when it reads it.
    pub fn late(&mut self, id: &str, content: Vec<Value>) -> Result<(), String> {
        self.send(
            &json!({"type": "user", "uuid": id, "parent_tool_use_id": null,
            "message": {"role": "user", "content": content}}),
        )
    }

    /// Ends one piece of work running behind the answers.
    pub fn stop_task(&mut self, id: &str) -> Result<(), String> {
        self.send(
            &json!({"type": "control_request", "request_id": format!("stop-{id}"),
            "request": {"subtype": "stop_task", "task_id": id}}),
        )
    }

    /// Takes back message `id`, if it is not read yet.
    pub fn take_back(&mut self, id: &str) -> Result<(), String> {
        self.send(
            &json!({"type": "control_request", "request_id": format!("back-{id}"),
            "request": {"subtype": "cancel_async_message", "message_uuid": id}}),
        )
    }

    pub fn respond(&mut self, request_id: &Value, response: Value) -> Result<(), String> {
        self.send(&json!({"type": "control_response", "response":
            {"subtype": "success", "request_id": request_id, "response": response}}))
    }

    pub fn refuse(&mut self, request_id: &Value, why: &str) -> Result<(), String> {
        self.send(&json!({"type": "control_response", "response":
            {"subtype": "error", "request_id": request_id, "error": why}}))
    }

    pub fn interrupt(&mut self) -> Result<(), String> {
        self.send(&json!({"type": "control_request", "request_id": "stop",
            "request": {"subtype": "interrupt"}}))
    }
}

/// The hook's answer: nothing, or `ask` / `deny` with why.
pub(crate) fn decision(what: &str, why: &str) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": "PreToolUse",
        "permissionDecision": what, "permissionDecisionReason": why}})
}

/// The name Claude Code shows the model for a tool called `name`.
pub(crate) fn shown(name: &str) -> String {
    let ok = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    name.chars().map(|c| if ok(c) { c } else { '_' }).collect()
}

/// Renames a tool the model could not tell from an earlier one (the tools of plugins may hold
/// any character). Gives the new names with the names they stand for.
pub(crate) fn distinct_names(tools: &mut [ToolSpec]) -> HashMap<String, String> {
    // A new name may not be one a later tool already has.
    let own: HashSet<String> = tools.iter().map(|t| shown(&t.name)).collect();
    let mut taken = HashSet::new();
    let mut aliases = HashMap::new();
    for tool in tools {
        let key = shown(&tool.name);
        if taken.insert(key.clone()) {
            continue;
        }
        let mut n = 2;
        let new = loop {
            let new = format!("{key}_{n}");
            if !own.contains(&new) && taken.insert(new.clone()) {
                break new;
            }
            n += 1;
        };
        aliases.insert(new.clone(), std::mem::replace(&mut tool.name, new));
    }
    aliases
}

pub(crate) fn text_result(ok: bool, text: &str) -> Value {
    json!({"content": [{"type": "text", "text": text}], "isError": !ok})
}

/// The `mcp_response` to the JSON-RPC `message`. `result` is that of a `tools/call`, which
/// the caller ran; other methods are answered here.
pub(crate) fn mcp(message: &Value, tools: &[ToolSpec], result: Option<Value>) -> Value {
    let method = message["method"].as_str().unwrap_or_default();
    let result = match method {
        "initialize" => Some(json!({
            "protocolVersion": message["params"]["protocolVersion"],
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "ahw", "version": env!("CARGO_PKG_VERSION")},
        })),
        "tools/list" => Some(json!({"tools": tools.iter().map(|t| json!({
            "name": t.name, "description": t.description, "inputSchema": t.input_schema,
        })).collect::<Vec<_>>()})),
        "tools/call" => result,
        "ping" => Some(json!({})),
        m if m.starts_with("notifications/") => Some(json!({})),
        _ => None,
    };
    let mut reply = json!({"jsonrpc": "2.0"});
    if let Some(id) = message.get("id") {
        reply["id"] = id.clone();
    }
    match result {
        Some(r) => reply["result"] = r,
        None => reply["error"] = json!({"code": -32601, "message": "method not found"}),
    }
    json!({"mcp_response": reply})
}

/// Asks Claude Code for its models and the usage limits (G19 items 66 and 68). No model runs,
/// nothing is saved, and the user's hooks and MCP servers do not start.
pub fn ask(cli: Arc<dyn Cli>, at_ms: u64) -> Result<Info, String> {
    let engine = Engine {
        cli,
        model: None,
        effort: None,
        mode: Mode::Ask,
        dirs: Vec::new(),
    };
    let args = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        STRICT_MCP,
        "--setting-sources=",
        "--no-session-persistence",
        "--disable-slash-commands",
    ]
    .map(str::to_owned);
    let cancel = AtomicBool::new(false);
    let mut wire = Wire::open(&engine, &args, &[], &std::env::temp_dir(), &cancel)?;
    wire.send(&json!({"type": "control_request", "request_id": "usage",
        "request": {"subtype": "get_usage"}}))?;
    let started = Instant::now();
    let mut limits = Vec::new();
    while started.elapsed() < USAGE_TIMEOUT {
        if let Some(v) = wire.recv(POLL)?
            && v["response"]["request_id"] == "usage"
        {
            limits = claude_limits(&v["response"]["response"]);
            break;
        }
    }
    Ok(Info {
        models: claude_models(&wire.hello),
        limits,
        at_ms,
    })
}

impl Engine {
    /// The warm ping of `session` (G19 item 63): a forked turn that is not saved, so the chat
    /// gets nothing. Every tool is refused. Returns the tokens read from the cache.
    pub fn ping(&self, session: &str, cwd: &Path) -> Result<u64, String> {
        let setup = recall(session);
        let mut line = args(self, cwd, Some(session), &setup);
        line.extend(["--fork-session", "--no-session-persistence"].map(str::to_owned));
        let cancel = AtomicBool::new(false);
        let mut wire = Wire::open(self, &line, &setup.env, cwd, &cancel)?;
        wire.user(vec![json!({"type": "text", "text": PING_TEXT})])?;
        let started = Instant::now();
        loop {
            if started.elapsed() > PING_TIMEOUT {
                return Err("Claude Code không trả lời kịp".into());
            }
            let Some(v) = wire.recv(POLL)? else {
                continue;
            };
            match v["type"].as_str() {
                Some("result") if v["is_error"] == true => {
                    return Err(v["result"].as_str().unwrap_or("lỗi").to_owned());
                }
                Some("result") => {
                    return Ok(v["usage"]["cache_read_input_tokens"].as_u64().unwrap_or(0));
                }
                Some("control_request") => {
                    let (id, request) = (&v["request_id"], &v["request"]);
                    let why = "tin giữ ấm không dùng công cụ";
                    match request["subtype"].as_str() {
                        Some("can_use_tool") => {
                            wire.respond(id, json!({"behavior": "deny", "message": why}))?;
                        }
                        Some("hook_callback") => wire.respond(id, decision("deny", why))?,
                        Some("mcp_message") => {
                            let result = Some(text_result(false, why));
                            wire.respond(id, mcp(&request["message"], &setup.tools, result))?;
                        }
                        _ => wire.refuse(id, "unsupported")?,
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn specs(names: &[&str]) -> Vec<ToolSpec> {
        names
            .iter()
            .map(|n| ToolSpec {
                name: (*n).into(),
                description: String::new(),
                input_schema: Value::Null,
            })
            .collect()
    }

    #[test]
    fn names_the_model_would_see_alike_are_told_apart() {
        let mut tools = specs(&["cad.draw", "cad_draw", "cad draw", "cad_draw_2", "run"]);
        let aliases = distinct_names(&mut tools);
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            ["cad.draw", "cad_draw_3", "cad_draw_4", "cad_draw_2", "run"]
        );
        assert_eq!(aliases["cad_draw_3"], "cad_draw");
        assert_eq!(aliases["cad_draw_4"], "cad draw");
        assert_eq!(aliases.len(), 2);
    }
}
