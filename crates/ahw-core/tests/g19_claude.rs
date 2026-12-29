//! G19 batch 2, the Claude Code bridge in the core (G19-21 to G19-36). Claude Code is faked by a
//! script, so no account and no quota is used.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ahw_core::ai::keepwarm::{Schedule, schedule};
use ahw_core::ai::provider::ImagePart;
use ahw_core::assistant::agent::{Agent, TurnEnd};
use ahw_core::assistant::ask::ASK_USER;
use ahw_core::assistant::confirm::{Confirmer, Decision};
use ahw_core::assistant::hub::{ChatFlow, FlowAccess, FlowHub};
use ahw_core::assistant::inbox::Inbox;
use ahw_core::assistant::rest::Rest;
use ahw_core::assistant::session::{SessionEvent as E, SessionLog};
use ahw_core::assistant::tools::Tools;
use ahw_core::assistant::{AssistantSettings, Level};
use ahw_core::claude::guard::{Guard, check};
use ahw_core::claude::warm::{Heat, heat};
use ahw_core::claude::{Cli, Engine, Mode, Pipe, switch_engine, version_ok};
use serde_json::{Value, json};

use crate::agent_rig;
use crate::fake_model;
use crate::tool_rig;
use agent_rig::{Chat, chat};
use fake_model::FakeModel;
use tool_rig::{ToolRig, rig};

static NO: AtomicBool = AtomicBool::new(false);

/// What the fake Claude Code does: given a line from the app, the lines it answers with.
type Script = dyn Fn(&Value) -> Vec<Value> + Send + Sync;

#[derive(Default)]
pub(crate) struct Seen {
    /// The command line of every process opened.
    runs: Vec<(Vec<String>, PathBuf)>,
    /// Every line the app wrote, parsed.
    pub(crate) lines: Vec<Value>,
}

pub(crate) struct FakeCli {
    script: Arc<Script>,
    /// What it says by itself, not as an answer.
    said: Arc<Mutex<VecDeque<String>>>,
    pub(crate) seen: Arc<Mutex<Seen>>,
}

struct FakePipe {
    script: Arc<Script>,
    said: Arc<Mutex<VecDeque<String>>>,
    seen: Arc<Mutex<Seen>>,
    out: VecDeque<String>,
}

impl Cli for FakeCli {
    fn open(&self, args: &[String], cwd: &Path) -> Result<Box<dyn Pipe>, String> {
        let mut seen = self.seen.lock().unwrap();
        seen.runs.push((args.to_vec(), cwd.to_owned()));
        Ok(Box::new(FakePipe {
            script: Arc::clone(&self.script),
            said: Arc::clone(&self.said),
            seen: Arc::clone(&self.seen),
            out: VecDeque::new(),
        }))
    }
}

impl Pipe for FakePipe {
    fn send(&mut self, line: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        self.seen.lock().unwrap().lines.push(v.clone());
        if v["type"] == "control_request" && v["request"]["subtype"] == "initialize" {
            self.out.push_back(
                json!({"type": "control_response", "response":
                    {"subtype": "success", "request_id": v["request_id"], "response": {}}})
                .to_string(),
            );
        }
        self.out
            .extend((self.script)(&v).iter().map(Value::to_string));
        Ok(())
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        let said = self.said.lock().unwrap().pop_front();
        match self.out.pop_front().or(said) {
            Some(l) => Ok(Some(l)),
            None => {
                std::thread::sleep(wait.min(Duration::from_millis(10)));
                Ok(None)
            }
        }
    }
}

pub(crate) fn fake(script: impl Fn(&Value) -> Vec<Value> + Send + Sync + 'static) -> Arc<FakeCli> {
    Arc::new(FakeCli {
        script: Arc::new(script),
        said: Arc::default(),
        seen: Arc::default(),
    })
}

pub(crate) fn init(session: &str) -> Value {
    json!({"type": "system", "subtype": "init", "session_id": session, "model": "claude-test",
           "slash_commands": ["compact", "my-skill"], "permissionMode": "auto"})
}

pub(crate) fn say(text: &str) -> Value {
    json!({"type": "assistant", "parent_tool_use_id": null,
           "message": {"id": "m1", "role": "assistant", "content": [{"type": "text", "text": text}]}})
}

pub(crate) fn done(session: &str, total_cost: f64) -> Value {
    json!({"type": "result", "subtype": "success", "is_error": false, "session_id": session,
           "total_cost_usd": total_cost,
           "usage": {"input_tokens": 10, "output_tokens": 20, "cache_read_input_tokens": 1000,
                     "cache_creation_input_tokens": 5,
                     "cache_creation": {"ephemeral_1h_input_tokens": 5, "ephemeral_5m_input_tokens": 0}}})
}

pub(crate) fn is_user(v: &Value) -> bool {
    v["type"] == "user"
}

/// The `response.response` the app sent for control request `id`.
pub(crate) fn answer_of(v: &Value, id: &str) -> Option<Value> {
    (v["type"] == "control_response" && v["response"]["request_id"] == id)
        .then(|| v["response"]["response"].clone())
}

pub(crate) fn request(id: &str, body: Value) -> Value {
    json!({"type": "control_request", "request_id": id, "request": body})
}

fn engine(cli: &Arc<FakeCli>, dirs: &[&Path], mode: Mode) -> Engine {
    Engine {
        cli: cli.clone(),
        model: Some("sonnet".into()),
        effort: Some("high".into()),
        mode,
        dirs: dirs.iter().map(|d| d.to_path_buf()).collect(),
    }
}

pub(crate) struct Run {
    pub(crate) agent: Arc<Agent>,
    pub(crate) log: SessionLog,
    pub(crate) confirmer: Arc<Confirmer>,
}

pub(crate) fn run_on(r: &ToolRig, cli: &Arc<FakeCli>, mode: Mode) -> Run {
    let model = FakeModel::from_value(json!({"steps": [{"text": "unused"}]}));
    let Chat { agent, log } = chat(r, &model, 100_000, AssistantSettings::default());
    let confirmer = Arc::new(Confirmer::default());
    let wf = r.dir.path().join("workflows/wf");
    let agent = agent
        .with_confirmer(Arc::clone(&confirmer))
        .with_claude(engine(cli, &[&wf], mode));
    Run {
        agent: Arc::new(agent),
        log,
        confirmer,
    }
}

impl Seen {
    pub(crate) fn opened(&self) -> usize {
        self.runs.len()
    }
}

impl FakeCli {
    pub(crate) fn push(&self, v: &Value) {
        self.said.lock().unwrap().push_back(v.to_string());
    }

    /// The command line of the last process.
    pub(crate) fn args(&self) -> Vec<String> {
        self.seen.lock().unwrap().runs.last().unwrap().0.clone()
    }
}

impl Run {
    /// The same agent with its work in `folder`.
    pub(crate) fn in_folder(mut self, cli: &Arc<FakeCli>, folder: &Path) -> Self {
        let agent = Arc::into_inner(self.agent).unwrap();
        self.agent = Arc::new(agent.with_claude(engine(cli, &[folder], Mode::Auto)));
        self
    }

    pub(crate) fn with_rest(mut self, rest: &Arc<Rest>) -> Self {
        let agent = Arc::into_inner(self.agent).unwrap();
        self.agent = Arc::new(agent.with_rest(Arc::clone(rest)));
        self
    }

    /// The agent of a chat whose user may write while it works.
    pub(crate) fn with_inbox(mut self, inbox: &Arc<Inbox>) -> Self {
        let agent = Arc::into_inner(self.agent).unwrap();
        self.agent = Arc::new(agent.with_inbox(Arc::clone(inbox)));
        self
    }
}

pub(crate) fn events(log: &SessionLog) -> Vec<E> {
    log.events().unwrap().into_iter().map(|l| l.event).collect()
}

fn has_pair(args: &[String], flag: &str, value: &str) -> bool {
    args.windows(2).any(|w| w[0] == flag && w[1] == value)
}

pub(crate) fn wait_card(c: &Confirmer) -> ahw_core::assistant::confirm::Card {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(card) = c.pending().into_iter().next() {
            return card;
        }
        assert!(Instant::now() < until, "no card");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn g19_21_the_command_line_says_mode_model_effort_and_folders() {
    let r = rig();
    let cli = fake(|v| {
        if is_user(v) {
            vec![init("s-1"), say("hi"), done("s-1", 0.01)]
        } else {
            vec![]
        }
    });
    let run = run_on(&r, &cli, Mode::Auto);
    run.agent.run_turn("hello", None, &NO).unwrap();
    let seen = cli.seen.lock().unwrap();
    let (args, cwd) = &seen.runs[0];
    let wf = r.dir.path().join("workflows/wf");
    assert_eq!(cwd, &wf);
    assert!(args.contains(&"-p".to_owned()) && args.contains(&"--verbose".to_owned()));
    for (flag, value) in [
        ("--input-format", "stream-json"),
        ("--output-format", "stream-json"),
        ("--permission-prompt-tool", "stdio"),
        ("--permission-mode", "auto"),
        ("--model", "sonnet"),
        ("--effort", "high"),
    ] {
        assert!(has_pair(args, flag, value), "{flag} {value}: {args:?}");
    }
    assert!(!args.iter().any(|a| a == "--resume"));
    assert_eq!(seen.lines[0]["request"]["subtype"], "initialize");
    assert_eq!(
        (
            Mode::Ask.flag(),
            Mode::AcceptEdits.flag(),
            Mode::Plan.flag(),
            Mode::Auto.flag()
        ),
        ("default", "acceptEdits", "plan", "auto")
    );
    assert_eq!(Mode::default(), Mode::Auto);
}

#[test]
fn g19_22_the_reply_and_its_cost_are_logged_and_the_next_turn_resumes() {
    let r = rig();
    let turns = Arc::new(Mutex::new(0));
    let count = Arc::clone(&turns);
    let cli = fake(move |v| {
        if !is_user(v) {
            return vec![];
        }
        let mut n = count.lock().unwrap();
        *n += 1;
        let total = if *n == 1 { 0.01 } else { 0.03 };
        vec![init("s-1"), say(&format!("answer {n}")), done("s-1", total)]
    });
    let run = run_on(&r, &cli, Mode::Ask);
    let first = run.agent.run_turn_report("one", None, &NO);
    assert_eq!(first.end, TurnEnd::Normal);
    assert_eq!(first.result.unwrap().text, "answer 1");
    run.agent.run_turn("two", None, &NO).unwrap();
    let all = events(&run.log);
    let replies: Vec<(String, u64, u64, f64)> = all
        .iter()
        .filter_map(|e| match e {
            E::Assistant {
                text,
                tokens_in,
                tokens_out,
                cost,
            } => Some((text.clone(), *tokens_in, *tokens_out, *cost)),
            _ => None,
        })
        .collect();
    assert_eq!(replies[0].0, "answer 1");
    assert_eq!((replies[0].1, replies[0].2), (1015, 20));
    assert!((replies[0].3 - 0.01).abs() < 1e-9 && (replies[1].3 - 0.02).abs() < 1e-9);
    assert!(all.iter().any(|e| matches!(e,
        E::ClaudeSession { session, ttl_min: 60, .. } if session == "s-1")));
    let seen = cli.seen.lock().unwrap();
    assert!(has_pair(&seen.runs[1].0, "--resume", "s-1"));
    assert_eq!(seen.runs[0].1, seen.runs[1].1);
}

/// The work Claude Code says is running behind the turn.
fn behind(ids: &[&str]) -> Value {
    let tasks: Vec<Value> = (ids.iter())
        .map(|id| json!({"task_id": id, "task_type": "local_agent"}))
        .collect();
    json!({"type": "system", "subtype": "background_tasks_changed", "tasks": tasks})
}

/// G19-241: the process of a turn ends with it, and with the process its agents: three checks of
/// orders were cut off on 26/12/2026.
#[test]
fn g19_241_a_turn_waits_for_the_work_it_left_running() {
    let r = rig();
    let cli = fake(|v| {
        if !is_user(v) {
            return vec![];
        }
        vec![
            init("s-1"),
            behind(&["a", "b"]),
            say("checks are running"),
            done("s-1", 0.01),
            behind(&["b"]),
            init("s-1"),
            say("a is right"),
            // The other ends while Claude Code still answers.
            behind(&[]),
            done("s-1", 0.02),
            init("s-1"),
            say("b is right"),
            done("s-1", 0.03),
        ]
    });
    let run = run_on(&r, &cli, Mode::Auto);
    let out = run.agent.run_turn("check", None, &NO).unwrap();
    assert_eq!(out.text, "checks are running\n\na is right\n\nb is right");
    let all = events(&run.log);
    let (mut texts, mut tokens, mut cost) = (Vec::new(), 0, 0.0);
    for e in &all {
        if let E::Assistant {
            text,
            tokens_in,
            cost: c,
            ..
        } = e
        {
            texts.push(text.as_str());
            tokens += tokens_in;
            cost += c;
        }
    }
    assert_eq!(texts, ["checks are running", "a is right", "b is right"]);
    assert_eq!(tokens, 3 * 1015);
    assert!((cost - 0.03).abs() < 1e-9);
    // Said once, not after each of them.
    let notes = |e: &&E| matches!(e, E::SystemNote { text } if text.contains("chạy nền"));
    assert_eq!(all.iter().filter(notes).count(), 1);
}

/// G19-242: the user can stop the wait, and what ended without an answer does not hold the turn.
#[test]
fn g19_242_the_wait_for_work_left_running_ends() {
    let r = rig();
    let cli = fake(|v| match is_user(v) {
        true => vec![
            init("s-1"),
            behind(&["a"]),
            say("running"),
            done("s-1", 0.01),
        ],
        false => vec![],
    });
    let run = run_on(&r, &cli, Mode::Auto);
    let stop = Arc::new(AtomicBool::new(false));
    let worker = {
        let (agent, stop) = (Arc::clone(&run.agent), Arc::clone(&stop));
        std::thread::spawn(move || agent.run_turn_report("check", None, &stop))
    };
    std::thread::sleep(Duration::from_millis(500));
    assert!(!worker.is_finished(), "it did not wait");
    stop.store(true, Ordering::SeqCst);
    assert_eq!(worker.join().unwrap().end, TurnEnd::Stopped);

    let cli = fake(|v| match is_user(v) {
        true => vec![
            init("s-1"),
            behind(&["a"]),
            say("running"),
            done("s-1", 0.01),
            behind(&[]),
        ],
        false => vec![],
    });
    let run = run_on(&r, &cli, Mode::Auto);
    let from = Instant::now();
    let out = run.agent.run_turn("check", None, &NO).unwrap();
    assert_eq!(out.text, "running");
    assert!(from.elapsed() < Duration::from_secs(15));
}

#[test]
fn g19_23_tools_of_claude_code_appear_in_the_chat() {
    let r = rig();
    let cli = fake(|v| {
        if !is_user(v) {
            return vec![];
        }
        vec![
            init("s-1"),
            json!({"type": "assistant", "message": {"id": "m1", "content": [
                {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "dir"}}]}}),
            json!({"type": "user", "message": {"content": [
                {"type": "tool_result", "tool_use_id": "t1", "content": "two files", "is_error": false}]}}),
            say("done"),
            done("s-1", 0.0),
        ]
    });
    let run = run_on(&r, &cli, Mode::Auto);
    run.agent.run_turn("list", None, &NO).unwrap();
    let all = events(&run.log);
    assert!(
        all.iter()
            .any(|e| matches!(e, E::ToolCall { id, tool, .. } if id == "t1" && tool == "Bash"))
    );
    assert!(all.iter().any(|e| matches!(e,
        E::ToolResult { id, ok: true, summary } if id == "t1" && summary == "two files")));
}

fn permission_script() -> Arc<FakeCli> {
    fake(|v| {
        if is_user(v) {
            return vec![
                init("s-1"),
                request(
                    "p1",
                    json!({"subtype": "can_use_tool", "tool_name": "Bash",
                    "tool_use_id": "t9", "input": {"command": "del old.txt"}}),
                ),
            ];
        }
        match answer_of(v, "p1") {
            Some(a) => vec![say(a["behavior"].as_str().unwrap_or("?")), done("s-1", 0.0)],
            None => vec![],
        }
    })
}

#[test]
fn g19_24_a_permission_request_is_a_card_and_the_answer_goes_back() {
    for (decision, behavior, end) in [
        (Decision::Allow { secret: None }, "allow", TurnEnd::Normal),
        (Decision::Deny, "deny", TurnEnd::Refused),
    ] {
        let r = rig();
        let cli = permission_script();
        let run = run_on(&r, &cli, Mode::Ask);
        let worker = {
            let agent = Arc::clone(&run.agent);
            std::thread::spawn(move || agent.run_turn_report("delete it", None, &NO))
        };
        let card = wait_card(&run.confirmer);
        assert_eq!(card.tool, "Bash");
        assert!(card.summary.contains("del old.txt"), "{}", card.summary);
        assert!(run.confirmer.decide(&card.id, decision));
        let report = worker.join().unwrap();
        assert_eq!(report.result.unwrap().text, behavior);
        assert_eq!(report.end, end);
        if behavior == "allow" {
            let seen = cli.seen.lock().unwrap();
            let a = seen.lines.iter().find_map(|v| answer_of(v, "p1")).unwrap();
            assert_eq!(a["updatedInput"]["command"], "del old.txt");
        }
    }
}

#[test]
fn g19_25_a_question_of_claude_code_is_the_question_card() {
    let r = rig();
    let cli = fake(|v| {
        if is_user(v) {
            return vec![
                init("s-1"),
                request(
                    "q1",
                    json!({"subtype": "can_use_tool", "tool_name": "AskUserQuestion",
                    "tool_use_id": "t2", "input": {"questions": [
                        {"question": "Where?", "header": "Place", "multiSelect": false,
                         "options": [{"label": "A", "description": "a"}, {"label": "B"}]},
                        {"question": "What?", "header": "Check", "multiSelect": true,
                         "options": [{"label": "C"}, {"label": "D"}]}]}}),
                ),
            ];
        }
        match answer_of(v, "q1") {
            Some(_) => vec![say("noted"), done("s-1", 0.0)],
            None => vec![],
        }
    });
    let run = run_on(&r, &cli, Mode::Auto);
    let worker = {
        let agent = Arc::clone(&run.agent);
        std::thread::spawn(move || agent.run_turn_report("ask me", None, &NO))
    };
    let card = wait_card(&run.confirmer);
    assert_eq!(card.tool, ASK_USER);
    assert_eq!(card.args["questions"][0]["title"], "Place");
    assert_eq!(card.args["questions"][1]["multi"], true);
    let answers = vec![vec!["B".to_owned()], vec!["C".to_owned(), "D".to_owned()]];
    assert!(run.confirmer.decide(&card.id, Decision::Answer(answers)));
    worker.join().unwrap().result.unwrap();
    let seen = cli.seen.lock().unwrap();
    let a = seen.lines.iter().find_map(|v| answer_of(v, "q1")).unwrap();
    assert_eq!(a["behavior"], "allow");
    assert_eq!(a["updatedInput"]["answers"]["Where?"], "B");
    assert_eq!(a["updatedInput"]["answers"]["What?"], "C, D");
    assert!(a["updatedInput"]["questions"].is_array());
}

/// Claude Code calls AHW's tool `name` through the control protocol, then ends the turn with
/// the text of the tool's answer.
pub(crate) fn calls_ahw(name: &'static str, args: Value) -> Arc<FakeCli> {
    fake(move |v| {
        if is_user(v) {
            return vec![
                init("s-1"),
                request(
                    "c1",
                    json!({"subtype": "mcp_message", "server_name": "ahw",
                    "message": {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                        "params": {"name": name, "arguments": args}}}),
                ),
            ];
        }
        match answer_of(v, "c1") {
            Some(a) => {
                let r = &a["mcp_response"]["result"];
                let text = r["content"][0]["text"].as_str().unwrap_or_default();
                vec![say(&format!("{}|{text}", r["isError"])), done("s-1", 0.0)]
            }
            None => vec![],
        }
    })
}

#[test]
fn g19_26_claude_code_gets_the_tools_of_ahw() {
    let r = rig();
    let cli = fake(|v| {
        if is_user(v) {
            return vec![
                init("s-1"),
                request(
                    "l1",
                    json!({"subtype": "mcp_message", "server_name": "ahw",
                    "message": {"jsonrpc": "2.0", "id": 7, "method": "tools/list"}}),
                ),
            ];
        }
        match answer_of(v, "l1") {
            Some(a) => {
                let tools = a["mcp_response"]["result"]["tools"].as_array().unwrap();
                let names: Vec<_> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
                assert!(tools[0]["inputSchema"].is_object());
                vec![say(&names.join(",")), done("s-1", 0.0)]
            }
            None => vec![],
        }
    });
    let run = run_on(&r, &cli, Mode::Auto);
    let text = run.agent.run_turn("tools?", None, &NO).unwrap().text;
    for name in ["add_block", "run", "delete_workflow"] {
        assert!(text.contains(name), "{name}: {text}");
    }
    let seen = cli.seen.lock().unwrap();
    assert!(
        seen.runs[0]
            .0
            .iter()
            .any(|a| a.contains("\"sdk\"") && a.contains("ahw"))
    );

    // A change goes through the chat's draft, merged when the turn ends.
    let mut r = rig();
    let session = r.dir.path().join("assistant/sessions/s1");
    std::fs::create_dir_all(&session).unwrap();
    let hub = FlowHub::new(r.ctx.clone(), Default::default());
    let flow: Arc<dyn FlowAccess> = Arc::new(ChatFlow::open(hub, &session, "s1", "c").unwrap());
    r.tools = Arc::new(
        Tools::new(r.ctx.clone(), r.dir.path(), r.host.clone()).with_flow(Arc::clone(&flow)),
    );
    let cli = calls_ahw(
        "add_block",
        json!({"workflow": "wf", "kind": "manual_input"}),
    );
    let model = FakeModel::from_value(json!({"steps": [{"text": "unused"}]}));
    let Chat { agent, log } = chat(&r, &model, 100_000, AssistantSettings::default());
    let agent = agent
        .with_flow(flow)
        .with_claude(engine(&cli, &[], Mode::Auto));
    let text = agent.run_turn("add one", None, &NO).unwrap().text;
    assert!(text.starts_with("false|"), "{text}");
    let file = std::fs::read_to_string(r.dir.path().join("workflows/wf/workflow.json")).unwrap();
    let blocks = serde_json::from_str::<Value>(&file).unwrap()["blocks"].clone();
    assert_eq!(blocks.as_array().unwrap().len(), 3, "{file}");
    assert!(
        events(&log)
            .iter()
            .any(|e| matches!(e, E::ToolCall { tool, .. } if tool == "add_block"))
    );
}

#[test]
fn g19_27_deleting_a_workflow_asks_even_in_auto() {
    let r = rig();
    let cli = calls_ahw("delete_workflow", json!({"workflow": "wf"}));
    let run = run_on(&r, &cli, Mode::Auto);
    assert_eq!(
        r.tools.level("delete_workflow", &json!({"workflow": "wf"})),
        Ok(Level::Ask)
    );
    let worker = {
        let agent = Arc::clone(&run.agent);
        std::thread::spawn(move || agent.run_turn_report("delete wf", None, &NO))
    };
    let card = wait_card(&run.confirmer);
    assert_eq!(card.tool, "delete_workflow");
    assert!(run.confirmer.decide(&card.id, Decision::Deny));
    let report = worker.join().unwrap();
    assert_eq!(report.end, TurnEnd::Refused);
    assert!(report.result.unwrap().text.starts_with("true|"));
    assert!(r.dir.path().join("workflows/wf/workflow.json").exists());
}

#[test]
fn g19_28_plan_mode_refuses_the_tools_that_change() {
    let r = rig();
    let cli = calls_ahw(
        "add_block",
        json!({"workflow": "wf", "kind": "manual_input"}),
    );
    let run = run_on(&r, &cli, Mode::Plan);
    let before = std::fs::read_to_string(r.dir.path().join("workflows/wf/workflow.json")).unwrap();
    let text = run.agent.run_turn("add one", None, &NO).unwrap().text;
    assert!(text.starts_with("true|"), "{text}");
    assert_eq!(
        std::fs::read_to_string(r.dir.path().join("workflows/wf/workflow.json")).unwrap(),
        before
    );
}

#[test]
fn g19_29_the_guard_asks_outside_the_folders_and_before_deleting_or_sending() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("AHWorkflow");
    let work = dir.path().join("work");
    let dirs = vec![work.clone()];
    let g = |tool: &str, input: Value| check(tool, &input, &work, &dirs, &data);
    let inside = work.join("a.txt");
    let outside = dir.path().join("other/a.txt");
    for tool in ["Read", "Edit", "Write"] {
        assert_eq!(g(tool, json!({"file_path": inside})), Guard::Pass, "{tool}");
        assert!(
            matches!(g(tool, json!({"file_path": outside})), Guard::Ask(_)),
            "{tool}"
        );
    }
    assert!(matches!(
        g("Read", json!({"file_path": work.join("../other/a.txt")})),
        Guard::Ask(_)
    ));
    assert!(matches!(
        g("Grep", json!({"pattern": "x", "path": outside})),
        Guard::Ask(_)
    ));
    assert_eq!(g("Grep", json!({"pattern": "x"})), Guard::Pass);
    // A workflow file changes only through AHW's tools and their draft.
    let wf = data.join("workflows/x/workflow.json");
    assert!(matches!(
        g("Write", json!({"file_path": wf})),
        Guard::Deny(_)
    ));
    assert!(matches!(
        g("Edit", json!({"file_path": wf})),
        Guard::Deny(_)
    ));
    for command in ["cargo test", "python make.py a.txt", "git status", "dir"] {
        assert_eq!(
            g("Bash", json!({"command": command})),
            Guard::Pass,
            "{command}"
        );
    }
    for command in [
        "rm -rf build",
        "del a.txt",
        "Remove-Item a.txt",
        "rmdir /s /q build",
        "git push origin main",
        "git reset --hard",
        "curl -X POST https://example.invalid -d x",
        "type C:\\Windows\\win.ini",
        "cat ../../secret.txt",
    ] {
        for tool in ["Bash", "PowerShell"] {
            assert!(
                matches!(g(tool, json!({"command": command})), Guard::Ask(_)),
                "{tool}: {command}"
            );
        }
    }
    assert!(matches!(
        g("mcp__teams__send_message", json!({})),
        Guard::Ask(_)
    ));
    assert!(matches!(
        g("mcp__files__delete_item", json!({})),
        Guard::Ask(_)
    ));
    assert_eq!(g("mcp__cad__draw_line", json!({})), Guard::Pass);
    assert_eq!(g("mcp__ahw__delete_workflow", json!({})), Guard::Pass);
}

#[test]
fn g19_30_the_hook_answers_with_the_guard_and_an_edit_shows_its_diff() {
    let r = rig();
    let file = r.dir.path().join("workflows/wf/note.log");
    let path = file.clone();
    let cli = fake(move |v| {
        if is_user(v) {
            return vec![
                init("s-1"),
                request(
                    "h1",
                    json!({"subtype": "hook_callback", "callback_id": "h0", "tool_use_id": "t1",
                    "input": {"tool_name": "Edit", "tool_input":
                        {"file_path": path, "old_string": "line two", "new_string": "line 2"}}}),
                ),
            ];
        }
        if answer_of(v, "h1").is_some() {
            return vec![request(
                "h2",
                json!({"subtype": "hook_callback", "callback_id": "h0", "tool_use_id": "t2",
                    "input": {"tool_name": "Bash", "tool_input": {"command": "rm note.log"}}}),
            )];
        }
        if answer_of(v, "h2").is_some() {
            return vec![say("ok"), done("s-1", 0.0)];
        }
        vec![]
    });
    let run = run_on(&r, &cli, Mode::Auto);
    run.agent.run_turn("edit", None, &NO).unwrap();
    let seen = cli.seen.lock().unwrap();
    let hooks = &seen.lines[0]["request"]["hooks"]["PreToolUse"][0];
    assert_eq!(hooks["hookCallbackIds"][0], "h0");
    let first = seen.lines.iter().find_map(|v| answer_of(v, "h1")).unwrap();
    assert_eq!(first, json!({}));
    let second = seen.lines.iter().find_map(|v| answer_of(v, "h2")).unwrap();
    assert_eq!(second["hookSpecificOutput"]["permissionDecision"], "ask");
    let lines = events(&run.log)
        .into_iter()
        .find_map(|e| match e {
            E::Diff { id, lines, .. } if id == "t1" => Some(lines),
            _ => None,
        })
        .expect("a diff");
    assert!(lines.contains(&"-line two".to_owned()), "{lines:?}");
    assert!(lines.contains(&"+line 2".to_owned()), "{lines:?}");
}

/// G31 item 33: while a goal runs, the file that decides whether it is met cannot be written.
#[test]
fn g31_33_the_hook_refuses_to_write_the_file_of_a_running_goal() {
    use ahw_core::assistant::muc_tieu;
    let r = rig();
    let dir = r.dir.path().join("workflows/wf");
    std::fs::write(dir.join("kiem.ps1"), "exit 1").unwrap();
    let edit = |id: &str, file: &str| {
        request(
            id,
            json!({"subtype": "hook_callback", "callback_id": "h0", "tool_use_id": id,
            "input": {"tool_name": "Write", "tool_input": {"file_path": dir.join(file), "content": "exit 0"}}}),
        )
    };
    let (kept, other) = (edit("h1", "kiem.ps1"), edit("h2", "khac.ps1"));
    let cli = fake(move |v| {
        if is_user(v) {
            vec![init("s-1"), kept.clone()]
        } else if answer_of(v, "h1").is_some() {
            vec![other.clone()]
        } else if answer_of(v, "h2").is_some() {
            vec![say("ok"), done("s-1", 0.0)]
        } else {
            vec![]
        }
    });
    let run = run_on(&r, &cli, Mode::Auto);
    let args =
        json!({ "want": "x", "check_kind": "file", "check": "ra.csv", "files": ["kiem.ps1"] });
    let goal = muc_tieu::offer(r.dir.path(), run.log.id(), &args, 10).unwrap();
    muc_tieu::begin(r.dir.path(), run.log.id(), goal, &dir, 0).unwrap();
    run.agent.run_turn("x", None, &NO).unwrap();
    let seen = cli.seen.lock().unwrap();
    let answer = |id: &str| seen.lines.iter().find_map(|v| answer_of(v, id)).unwrap();
    let said = answer("h1")["hookSpecificOutput"].clone();
    assert_eq!(said["permissionDecision"], "deny", "{said}");
    assert!(said.to_string().contains("goal_stop"), "{said}");
    assert_eq!(answer("h2"), json!({}), "other files are free");
}

/// The PO's rule of 25/12/2026: only Auto reads outside the folders without a card.
#[test]
fn g19_30b_a_read_outside_the_folders_asks_in_every_mode_but_auto() {
    let far = tempfile::tempdir().unwrap();
    let path = far.path().join("a.txt");
    for (mode, asks) in [
        (Mode::Auto, false),
        (Mode::Ask, true),
        (Mode::AcceptEdits, true),
        (Mode::Plan, true),
    ] {
        let r = rig();
        let path = path.clone();
        let cli = fake(move |v| {
            if is_user(v) {
                return vec![
                    init("s-1"),
                    request(
                        "h1",
                        json!({"subtype": "hook_callback", "callback_id": "h0", "tool_use_id": "t1",
                        "input": {"tool_name": "Read", "tool_input": {"file_path": path}}}),
                    ),
                ];
            }
            if answer_of(v, "h1").is_some() {
                return vec![say("ok"), done("s-1", 0.0)];
            }
            vec![]
        });
        run_on(&r, &cli, mode)
            .agent
            .run_turn("read", None, &NO)
            .unwrap();
        let seen = cli.seen.lock().unwrap();
        let answer = seen.lines.iter().find_map(|v| answer_of(v, "h1")).unwrap();
        let asked = answer["hookSpecificOutput"]["permissionDecision"] == "ask";
        assert_eq!(asked, asks, "{mode:?}: {answer}");
    }
}

#[test]
fn g19_31_stop_interrupts_the_turn() {
    let r = rig();
    let cli = fake(|v| {
        if is_user(v) {
            vec![init("s-1")]
        } else {
            vec![]
        }
    });
    let run = run_on(&r, &cli, Mode::Auto);
    let cancel = Arc::new(AtomicBool::new(false));
    let worker = {
        let (agent, cancel) = (Arc::clone(&run.agent), Arc::clone(&cancel));
        std::thread::spawn(move || agent.run_turn_report("slow", None, &cancel))
    };
    std::thread::sleep(Duration::from_millis(100));
    cancel.store(true, Ordering::SeqCst);
    let report = worker.join().unwrap();
    assert_eq!(report.end, TurnEnd::Stopped);
    let seen = cli.seen.lock().unwrap();
    assert!(
        seen.lines
            .iter()
            .any(|v| v["request"]["subtype"] == "interrupt")
    );
}

#[test]
fn g19_32_pictures_go_with_the_message() {
    let r = rig();
    let cli = fake(|v| {
        if is_user(v) {
            vec![init("s-1"), say("seen"), done("s-1", 0.0)]
        } else {
            vec![]
        }
    });
    let model = FakeModel::from_value(json!({"steps": [{"text": "unused"}]}));
    let Chat { agent, .. } = chat(&r, &model, 100_000, AssistantSettings::default());
    let agent = agent
        .with_claude(engine(&cli, &[], Mode::Auto))
        .with_images(vec![ImagePart {
            media_type: "image/png".into(),
            data: "iVBORw0KGgo=".into(),
        }]);
    agent.run_turn("what is this", None, &NO).unwrap();
    let seen = cli.seen.lock().unwrap();
    let user = seen.lines.iter().find(|v| is_user(v)).unwrap();
    let content = user["message"]["content"].as_array().unwrap();
    assert!(
        content
            .iter()
            .any(|c| c["type"] == "image" && c["source"]["data"] == "iVBORw0KGgo=")
    );
    assert!(
        content
            .iter()
            .any(|c| c["type"] == "text" && c["text"].as_str().unwrap().contains("what is this"))
    );
    // Without folders the chat works in the data folder.
    assert_eq!(seen.runs[0].1, r.dir.path());
}

#[test]
fn g19_33_failures_and_limit_warnings_are_said_in_the_chat() {
    let r = rig();
    let cli = fake(|v| {
        if !is_user(v) {
            return vec![];
        }
        vec![
            init("s-1"),
            json!({"type": "rate_limit_event", "rate_limit_info": {"status": "allowed_warning", "utilization": 0.9}}),
            json!({"type": "result", "subtype": "error_during_execution", "is_error": true,
                   "session_id": "s-1", "result": "credit balance is too low"}),
        ]
    });
    let run = run_on(&r, &cli, Mode::Auto);
    let report = run.agent.run_turn_report("go", None, &NO);
    assert_eq!(report.end, TurnEnd::Failed);
    let all = events(&run.log);
    assert!(
        all.iter()
            .any(|e| matches!(e, E::SystemNote { text } if text.contains("hạn mức")))
    );
    assert!(
        all.iter()
            .any(|e| matches!(e, E::Error { text } if text.contains("credit balance")))
    );
    assert!(version_ok("2.1.337 (Claude Code)"));
    assert!(version_ok("2.2.0"));
    assert!(!version_ok("2.1.336 (Claude Code)"));
    assert!(!version_ok("not a version"));
}

#[test]
fn g19_34_switching_the_engine_hands_over_a_summary() {
    let r = rig();
    let cli = fake(|v| {
        if is_user(v) {
            vec![init("s-2"), say("from claude"), done("s-2", 0.0)]
        } else {
            vec![]
        }
    });
    let run = run_on(&r, &cli, Mode::Auto);
    run.log
        .append(&E::User {
            text: "make a gear".into(),
        })
        .unwrap();
    run.log
        .append(&E::Assistant {
            text: "made it".into(),
            tokens_in: 1,
            tokens_out: 1,
            cost: 0.0,
        })
        .unwrap();
    switch_engine(&run.log, "claude").unwrap();
    assert!(run.log.history().unwrap().is_empty() || run.log.compacted().unwrap().1.is_empty());
    run.agent.run_turn("now change it", None, &NO).unwrap();
    {
        let seen = cli.seen.lock().unwrap();
        assert!(!seen.runs[0].0.iter().any(|a| a == "--resume"));
        let user = seen.lines.iter().find(|v| is_user(v)).unwrap().to_string();
        assert!(
            user.contains("make a gear") && user.contains("made it"),
            "{user}"
        );
        assert!(user.contains("now change it"));
    }
    // Back to an AHW model: it gets the summary, not Claude Code's own messages.
    switch_engine(&run.log, "ahw").unwrap();
    let (summary, messages) = run.log.compacted().unwrap();
    assert!(summary.unwrap().contains("from claude"));
    assert!(messages.is_empty());
    assert!(
        events(&run.log)
            .iter()
            .any(|e| matches!(e, E::Engine { engine } if engine == "ahw"))
    );
}

#[test]
fn g19_35_a_chat_is_hot_until_its_cache_runs_out() {
    let session = |at_ms: u64, ttl_min: u64| E::ClaudeSession {
        session: "s".into(),
        cwd: "c".into(),
        model: "sonnet".into(),
        at_ms,
        ttl_min,
        total_cost: 0.0,
    };
    let now = 10_000_000_000u64;
    let min = 60_000u64;
    assert_eq!(
        heat(&[session(now - 10 * min, 60)], Some("sonnet"), now),
        Heat::Hot { left_min: 50 }
    );
    assert_eq!(
        heat(&[session(now - 61 * min, 60)], Some("sonnet"), now),
        Heat::Cold
    );
    assert_eq!(
        heat(&[session(now - 6 * min, 5)], Some("sonnet"), now),
        Heat::Cold
    );
    assert_eq!(
        heat(&[session(now - min, 60)], Some("opus"), now),
        Heat::Cold
    );
    assert_eq!(
        heat(&[session(now - min, 0)], Some("sonnet"), now),
        Heat::None
    );
    assert_eq!(heat(&[], Some("sonnet"), now), Heat::None);
    let switched = [
        session(now - min, 60),
        E::Summary {
            upto: 0,
            text: "s".into(),
            tokens_in: 0,
            tokens_out: 0,
            cost: 0.0,
        },
    ];
    assert_eq!(heat(&switched, Some("sonnet"), now), Heat::Cold);
}

#[test]
fn g19_36_keeping_warm_pings_every_50_minutes_and_stops() {
    let min = 60_000u64;
    let t = 10_000_000_000u64;
    // (now, last call, last real turn, ttl, hours, errors)
    let s = |now, last, turn, ttl, errors| schedule(now, last, turn, ttl, 8, errors);
    assert_eq!(s(t + 49 * min, t, t, 60, 0), Schedule::Wait);
    assert_eq!(s(t + 50 * min, t, t, 60, 0), Schedule::Ping);
    assert_eq!(s(t + 61 * min, t, t, 60, 0), Schedule::Stop("cold"));
    assert_eq!(s(t + 50 * min, t, t, 5, 0), Schedule::Stop("short_ttl"));
    assert_eq!(s(t + 50 * min, t, t, 60, 2), Schedule::Stop("errors"));
    let late = t + 8 * 60 * min;
    assert_eq!(
        s(late, late - 50 * min, t, 60, 0),
        Schedule::Stop("expired")
    );

    // A ping forks the session, so nothing is added to it.
    let r = rig();
    let cli = fake(|v| {
        if is_user(v) {
            vec![init("s-9"), say("OK"), done("s-9", 0.0)]
        } else {
            vec![]
        }
    });
    let read = engine(&cli, &[], Mode::Auto)
        .ping("s-1", r.dir.path())
        .unwrap();
    assert_eq!(read, 1000);
    let seen = cli.seen.lock().unwrap();
    let args = &seen.runs[0].0;
    assert!(has_pair(args, "--resume", "s-1"));
    assert!(args.contains(&"--fork-session".to_owned()));
    assert!(args.contains(&"--no-session-persistence".to_owned()));
}

#[test]
fn g19_37_claude_starts_on_auto_and_warm_keeping_has_its_limits() {
    let d = AssistantSettings::default();
    assert_eq!(d.claude_mode, Mode::Auto);
    assert!(d.claude_effort.is_none() && d.claude_dirs.is_empty());
    assert_eq!((d.warm_hours, d.warm_max), (8, 5));
}

#[test]
fn g19_a_total_that_started_again_is_the_cost_of_the_turn() {
    let r = rig();
    let turns = Arc::new(Mutex::new(0));
    let cli = fake(move |v| {
        if !is_user(v) {
            return vec![];
        }
        let mut n = turns.lock().unwrap();
        *n += 1;
        let total = if *n == 1 { 0.05 } else { 0.02 };
        vec![init("s-1"), say("ok"), done("s-1", total)]
    });
    let run = run_on(&r, &cli, Mode::Ask);
    run.agent.run_turn("one", None, &NO).unwrap();
    run.agent.run_turn("two", None, &NO).unwrap();
    let costs: Vec<f64> = events(&run.log)
        .iter()
        .filter_map(|e| match e {
            E::Assistant { cost, .. } => Some(*cost),
            _ => None,
        })
        .collect();
    assert!((costs[1] - 0.02).abs() < 1e-9, "{costs:?}");
}
