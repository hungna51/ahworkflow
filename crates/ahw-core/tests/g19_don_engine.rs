//! G19 batch 3: what an order session changes in a turn on Claude Code. Claude Code is faked.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ahw_core::ai::provider::ToolSpec;
use ahw_core::assistant::confirm::Confirmer;
use ahw_core::assistant::session::{SessionEvent as E, SessionLog};
use ahw_core::assistant::{AssistantSettings, Level};
use ahw_core::claude::{Cli, Engine, Mode, OrderSession, OrderTool, Pipe};
use serde_json::{Value, json};

use crate::agent_rig;
use crate::fake_model;
use crate::tool_rig;
use agent_rig::{Chat, chat};
use fake_model::FakeModel;
use tool_rig::{ToolRig, rig};

static NO: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Seen {
    args: Vec<String>,
    env: Vec<(String, String)>,
    lines: Vec<Value>,
}

/// Claude Code that, on the user's message, sends `requests` and ends the turn.
struct FakeCli {
    requests: Vec<Value>,
    seen: Arc<Mutex<Seen>>,
    takes_env: bool,
}

struct FakePipe {
    requests: Vec<Value>,
    seen: Arc<Mutex<Seen>>,
    out: VecDeque<String>,
}

impl FakeCli {
    fn pipe(&self, args: &[String]) -> Result<Box<dyn Pipe>, String> {
        self.seen.lock().unwrap().args = args.to_vec();
        Ok(Box::new(FakePipe {
            requests: self.requests.clone(),
            seen: Arc::clone(&self.seen),
            out: VecDeque::new(),
        }))
    }
}

impl Cli for FakeCli {
    fn open(&self, args: &[String], _cwd: &Path) -> Result<Box<dyn Pipe>, String> {
        self.pipe(args)
    }

    fn open_with_env(
        &self,
        args: &[String],
        cwd: &Path,
        env: &[(String, String)],
    ) -> Result<Box<dyn Pipe>, String> {
        if !self.takes_env && !env.is_empty() {
            return Err("no env".into());
        }
        self.seen.lock().unwrap().env = env.to_vec();
        self.open(args, cwd)
    }
}

impl Pipe for FakePipe {
    fn send(&mut self, line: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        self.seen.lock().unwrap().lines.push(v.clone());
        if v["request"]["subtype"] == "initialize" {
            self.out.push_back(
                json!({"type": "control_response", "response":
                    {"subtype": "success", "request_id": "init", "response": {}}})
                .to_string(),
            );
        }
        if v["type"] == "user" {
            self.out.extend(self.requests.iter().map(Value::to_string));
            self.out.push_back(
                json!({"type": "result", "is_error": false, "session_id": "s", "result": "ok"})
                    .to_string(),
            );
        }
        Ok(())
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        let line = self.out.pop_front();
        if line.is_none() {
            std::thread::sleep(wait.min(Duration::from_millis(10)));
        }
        Ok(line)
    }
}

fn request(id: &str, body: Value) -> Value {
    json!({"type": "control_request", "request_id": id, "request": body})
}

fn mcp(id: &str, method: &str, params: Value) -> Value {
    request(
        id,
        json!({"subtype": "mcp_message", "message":
            {"jsonrpc": "2.0", "id": 1, "method": method, "params": params}}),
    )
}

struct Run {
    log: SessionLog,
    seen: Arc<Mutex<Seen>>,
    called: Arc<Mutex<Vec<String>>>,
    result: Result<(), String>,
}

/// One turn of an order session (`order`: whether it is one) that gets `requests`.
fn turn(r: &ToolRig, requests: Vec<Value>, order: bool, takes_env: bool) -> Run {
    turn_in(
        r,
        requests,
        order,
        takes_env,
        vec![r.dir.path().to_path_buf()],
    )
}

fn turn_in(
    r: &ToolRig,
    requests: Vec<Value>,
    order: bool,
    takes_env: bool,
    dirs: Vec<PathBuf>,
) -> Run {
    turn_with(r, requests, order, takes_env, dirs, None)
}

fn turn_with(
    r: &ToolRig,
    requests: Vec<Value>,
    order: bool,
    takes_env: bool,
    dirs: Vec<PathBuf>,
    effort: Option<&str>,
) -> Run {
    let model = FakeModel::from_value(json!({"steps": [{"text": "unused"}]}));
    let Chat { agent, log } = chat(r, &model, 100_000, AssistantSettings::default());
    let seen: Arc<Mutex<Seen>> = Arc::default();
    let called: Arc<Mutex<Vec<String>>> = Arc::default();
    let cli = Arc::new(FakeCli {
        requests,
        seen: Arc::clone(&seen),
        takes_env,
    });
    let mut agent = agent
        .with_confirmer(Arc::new(Confirmer::default()))
        .with_claude(Engine {
            cli,
            model: None,
            effort: effort.map(str::to_owned),
            mode: Mode::Auto,
            dirs,
        });
    if order {
        let calls = Arc::clone(&called);
        agent = agent.with_order(OrderSession {
            env: vec![("AHW_TEAMS_DATA".into(), "C:/empty".into())],
            tools: vec![OrderTool {
                spec: ToolSpec {
                    name: "gui_check".into(),
                    description: "gửi check".into(),
                    input_schema: json!({"type": "object", "properties":
                        {"text": {"type": "string"}}, "required": ["text"]}),
                },
                level: Level::Direct,
            }],
            call: Arc::new(move |name, args| {
                calls.lock().unwrap().push(format!("{name} {args}"));
                Ok(json!("đã ghi vào sổ gửi"))
            }),
        });
    }
    let result = agent
        .run_turn("làm đơn", None, &NO)
        .map(drop)
        .map_err(|e| e.to_string());
    Run {
        log,
        seen,
        called,
        result,
    }
}

fn answer(seen: &Seen, id: &str) -> Value {
    seen.lines
        .iter()
        .find(|v| v["response"]["request_id"] == id)
        .map(|v| v["response"]["response"].clone())
        .unwrap_or_else(|| panic!("no answer for {id}"))
}

#[test]
fn an_order_session_uses_the_stricter_guard() {
    let r = rig();
    let hook = request(
        "h",
        json!({"subtype": "hook_callback", "input": {"tool_name": "Bash",
            "tool_input": {"command": "teams-plugin tool gui-tin"}}}),
    );
    let ask = request(
        "p",
        json!({"subtype": "can_use_tool", "tool_name": "mcp__mail__send",
            "input": {}}),
    );
    let run = turn(&r, vec![hook.clone(), ask], true, true);
    run.result.unwrap();
    let seen = run.seen.lock().unwrap();
    assert_eq!(
        answer(&seen, "h")["hookSpecificOutput"]["permissionDecision"],
        "deny"
    );
    assert_eq!(answer(&seen, "p")["behavior"], "deny");
    drop(seen);
    // Without an order the usual guard has it: it asks, it does not refuse.
    let run = turn(&r, vec![hook], false, true);
    let seen = run.seen.lock().unwrap();
    assert_eq!(
        answer(&seen, "h")["hookSpecificOutput"]["permissionDecision"],
        "ask"
    );
}

#[test]
fn an_order_session_gets_its_environment_or_does_not_start() {
    let r = rig();
    let run = turn(&r, vec![], true, true);
    run.result.unwrap();
    assert_eq!(
        run.seen.lock().unwrap().env,
        [("AHW_TEAMS_DATA".to_owned(), "C:/empty".to_owned())]
    );
    let run = turn(&r, vec![], true, false);
    assert!(run.result.is_err());
    assert!(run.seen.lock().unwrap().lines.is_empty());
}

#[test]
fn an_order_session_always_has_the_strict_mcp_config() {
    let r = rig();
    for order in [true, false] {
        let run = turn(&r, vec![], order, true);
        let args = run.seen.lock().unwrap().args.clone();
        assert_eq!(args.iter().any(|a| a == "--strict-mcp-config"), order);
    }
}

/// The plugin `context-mode` puts every result over 4 KB away and points at its own tool, which
/// a session with the strict configuration does not have: the AI would be blind to it.
#[test]
fn g23_14_an_order_session_reads_long_results_itself() {
    let r = rig();
    let dirs = vec![r.dir.path().to_path_buf()];
    for (effort, order, wanted) in [
        (
            None,
            true,
            json!({"enabledPlugins": {"context-mode@context-mode": false}}),
        ),
        (
            Some("max+ultracode"),
            true,
            json!({"ultracode": true, "enabledPlugins": {"context-mode@context-mode": false}}),
        ),
        (Some("max+ultracode"), false, json!({"ultracode": true})),
        (None, false, json!(null)),
    ] {
        let run = turn_with(&r, vec![], order, true, dirs.clone(), effort);
        run.result.unwrap();
        let args = run.seen.lock().unwrap().args.clone();
        let given: Vec<Value> = (args.windows(2))
            .filter(|w| w[0] == "--settings")
            .map(|w| serde_json::from_str(&w[1]).unwrap())
            .collect();
        // One flag only: Claude Code would keep the last of two.
        assert!(given.len() <= 1, "{given:?}");
        assert_eq!(given.first().cloned().unwrap_or_default(), wanted);
    }
}

#[test]
fn an_order_session_has_only_its_tools_and_its_executor() {
    let r = rig();
    let run = turn(
        &r,
        vec![
            mcp("l", "tools/list", json!({})),
            mcp(
                "a",
                "tools/call",
                json!({"name": "gui_check", "arguments": {"text": "xong"}}),
            ),
            mcp(
                "b",
                "tools/call",
                json!({"name": "list_workflows", "arguments": {}}),
            ),
        ],
        true,
        true,
    );
    run.result.unwrap();
    let seen = run.seen.lock().unwrap();
    let tools = answer(&seen, "l")["mcp_response"]["result"]["tools"].clone();
    let names: Vec<&str> = tools
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(names, ["gui_check"]);
    assert_eq!(
        answer(&seen, "a")["mcp_response"]["result"]["isError"],
        false
    );
    assert_eq!(
        answer(&seen, "b")["mcp_response"]["result"]["isError"],
        true
    );
    assert_eq!(
        *run.called.lock().unwrap(),
        [r#"gui_check {"text":"xong"}"#]
    );
    // Both calls are written to the chat like any tool of AHW.
    let results: Vec<bool> = run
        .log
        .events()
        .unwrap()
        .into_iter()
        .filter_map(|l| match l.event {
            E::ToolResult { ok, .. } => Some(ok),
            _ => None,
        })
        .collect();
    assert_eq!(results, [true, false]);
}

#[test]
fn the_real_claude_code_gets_the_extra_environment() {
    if !cfg!(windows) {
        return;
    }
    let cli = ahw_core::claude::SystemCli::new(PathBuf::from("cmd.exe"));
    let env = [("AHW_TEAMS_DATA".to_owned(), "C:/empty".to_owned())];
    let args = ["/c".to_owned(), "echo %AHW_TEAMS_DATA%".to_owned()];
    let mut pipe = cli
        .open_with_env(&args, &std::env::temp_dir(), &env)
        .unwrap();
    let line = pipe.recv(Duration::from_secs(10)).unwrap();
    assert_eq!(line.as_deref(), Some("C:/empty"));
}

#[test]
fn an_order_session_without_a_folder_does_not_start() {
    let r = rig();
    for dirs in [vec![], vec![PathBuf::new()]] {
        let run = turn_in(&r, vec![], true, true, dirs);
        assert!(run.result.is_err());
        assert!(run.seen.lock().unwrap().args.is_empty());
    }
}
