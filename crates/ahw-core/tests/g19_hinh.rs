//! G19 batch 2b, the core: pictures in `ask_user` (spec 13a) and the text tool protocol of
//! `cli` models. Tests G19-51 to G19-63 of `plan-dot-2b.md`.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ahw_core::ai::models::{ModelDef, ModelKind};
use ahw_core::ai::provider::{Cli, Message, Provider, ProviderError, Request, Response};
use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::agent::{Agent, TurnEnd};
use ahw_core::assistant::ask::{self, ASK_USER};
use ahw_core::assistant::confirm::{Card, Confirmer, Decision};
use ahw_core::assistant::prompt::ScreenContext;
use ahw_core::assistant::session::{SessionEvent as E, SessionLog};
use ahw_core::claude::{Cli as ClaudeCli, Engine, Mode, Pipe};
use serde_json::{Value, json};

use crate::agent_rig;
use crate::fake_model;
use crate::tool_rig;
use agent_rig::{Chat, chat};
use fake_model::FakeModel;
use tool_rig::{ToolRig, rig};

static NO: AtomicBool = AtomicBool::new(false);

/// A one pixel PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x62, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

fn one_question(image: Value, option_image: Value) -> Value {
    let mut q = json!({"title": "Lỗ", "question": "Lỗ nào sai?",
        "options": [{"label": "A"}, {"label": "B"}]});
    if !image.is_null() {
        q["image"] = image;
    }
    if !option_image.is_null() {
        q["options"][0]["image"] = option_image;
    }
    json!({"questions": [q]})
}

fn ask_step(input: Value) -> Value {
    json!({"tool": {"name": ASK_USER, "input": input}})
}

fn wait_card(c: &Confirmer) -> Card {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(card) = c.pending().into_iter().next() {
            return card;
        }
        assert!(Instant::now() < until, "no card");
        std::thread::sleep(Duration::from_millis(10));
    }
}

struct Asked {
    card: Card,
    events: Vec<E>,
    log: SessionLog,
    result: String,
}

/// Runs one `ask_user` call with `input`, answers the card "A" and gives what was seen.
fn ask_with(
    r: &ToolRig,
    input: Value,
    settings: AssistantSettings,
    screen: Option<ScreenContext>,
) -> Asked {
    let fake = FakeModel::from_value(json!({"steps": [ask_step(input), {"text": "ok"}]}));
    let confirmer = Arc::new(Confirmer::default());
    let Chat { agent, log } = chat(r, &fake, 100_000, settings);
    let agent = agent
        .with_confirmer(Arc::clone(&confirmer))
        .with_questions();
    let worker = std::thread::spawn(move || agent.run_turn_report("?", screen.as_ref(), &NO));
    let card = wait_card(&confirmer);
    assert!(confirmer.decide(&card.id, Decision::Answer(vec![vec!["A".into()]])));
    let report = worker.join().unwrap();
    assert_eq!(report.end, TurnEnd::Normal);
    let events: Vec<E> = log.events().unwrap().into_iter().map(|l| l.event).collect();
    // The last one: a rig that asks twice keeps both turns in one chat.
    let result = events
        .iter()
        .rev()
        .find_map(|e| match e {
            E::ToolResult {
                ok: true, summary, ..
            } => Some(summary.clone()),
            _ => None,
        })
        .expect("answered");
    Asked {
        card,
        events,
        log,
        result,
    }
}

fn ask(r: &ToolRig, input: Value) -> Asked {
    ask_with(r, input, AssistantSettings::default(), None)
}

fn image_of(card: &Card) -> Value {
    card.args["questions"][0]["image"].clone()
}

fn put(path: &Path, bytes: &[u8]) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
    path.to_owned()
}

fn by_path(path: &Path) -> Value {
    json!({"path": path, "alt": "hình thử"})
}

/// The card says at its place that the picture could not be opened.
fn refused(asked: &Asked, why: &str) {
    let image = image_of(&asked.card);
    assert!(image["file"].is_null(), "{why}: {image}");
    assert!(
        image["error"].as_str().is_some_and(|e| !e.is_empty()),
        "{why}: {image}"
    );
    assert_eq!(image["alt"], "hình thử", "{why}");
    assert!(
        asked.result.contains("Hình không mở được"),
        "{why}: {}",
        asked.result
    );
}

#[test]
fn g19_51_the_model_is_told_when_a_question_needs_a_picture() {
    let spec = ask::spec();
    for word in ["bản vẽ", "PHẢI", "khoanh", "mỗi lựa chọn"] {
        assert!(spec.description.contains(word), "{word}");
    }
    let q = &spec.input_schema["properties"]["questions"]["items"]["properties"];
    for image in [&q["image"], &q["options"]["items"]["properties"]["image"]] {
        for name in ["path", "page", "crop", "svg", "alt"] {
            assert!(image["properties"][name].is_object(), "{name}: {image}");
        }
    }
}

#[test]
fn g19_52_a_badly_formed_picture_is_an_error_and_no_picture_is_as_before() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#;
    for bad in [
        json!({"path": "a.png", "svg": svg, "alt": "x"}),
        json!({"alt": "x"}),
        json!({"svg": svg}),
        json!({"svg": svg, "alt": "  "}),
        json!({"path": "a.pdf", "alt": "x"}),
        json!({"path": "a.pdf", "page": 1, "crop": [0.5, 0, 0.8, 1], "alt": "x"}),
        json!({"path": "a.pdf", "page": 1, "crop": [0, 0, 0, 1], "alt": "x"}),
        json!({"svg": svg, "page": 1, "alt": "x"}),
    ] {
        let r = rig();
        let fake = FakeModel::from_value(
            json!({"steps": [ask_step(one_question(bad.clone(), Value::Null)), {"text": "ok"}]}),
        );
        let confirmer = Arc::new(Confirmer::default());
        let Chat { agent, log } = chat(&r, &fake, 100_000, AssistantSettings::default());
        let agent = agent
            .with_confirmer(Arc::clone(&confirmer))
            .with_questions();
        agent.run_turn("?", None, &NO).unwrap();
        assert!(confirmer.pending().is_empty());
        let failed = log
            .events()
            .unwrap()
            .into_iter()
            .any(|l| matches!(l.event, E::ToolResult { ok: false, .. }));
        assert!(failed, "{bad}");
    }
    let r = rig();
    let plain = one_question(Value::Null, Value::Null);
    let asked = ask(&r, plain.clone());
    assert_eq!(asked.card.args, plain);
    assert!(
        !(asked.events.iter()).any(|e| matches!(e, E::AskPictures { .. })),
        "{:?}",
        asked.events
    );
    assert_eq!(asked.result, "Lỗ: A");
}

#[test]
fn g19_53_a_picture_is_kept_with_the_chat() {
    let r = rig();
    let path = put(&r.dir.path().join("ve/khoanh.png"), PNG);
    let asked = ask(&r, one_question(by_path(&path), by_path(&path)));
    let image = image_of(&asked.card);
    assert!(
        image["path"].is_null() && image["error"].is_null(),
        "{image}"
    );
    assert_eq!(image["source"], "khoanh.png");
    let name = image["file"].as_str().unwrap().to_owned();
    assert_eq!(
        std::fs::read(asked.log.dir().join("files").join(&name)).unwrap(),
        PNG
    );
    let option = &asked.card.args["questions"][0]["options"][0]["image"];
    assert_ne!(option["file"].as_str().unwrap(), name);
    // The original is gone; the chat still has its copy.
    std::fs::remove_file(&path).unwrap();
    let url = asked.log.picture_url(&name).unwrap();
    assert!(url.starts_with("data:image/png;base64,iVBOR"), "{url}");
    assert!(asked.log.picture_url("../events.jsonl").is_none());
    let kept = asked
        .events
        .iter()
        .find_map(|e| match e {
            E::AskPictures { questions, .. } => Some(questions.clone()),
            _ => None,
        })
        .expect("kept");
    assert_eq!(kept[0]["image"]["file"], name.as_str());
}

#[test]
fn g19_54_a_picture_that_cannot_be_loaded_says_so_and_the_question_stays() {
    let outside = tempfile::tempdir().unwrap();
    let far = put(&outside.path().join("far.png"), PNG);
    let r = rig();
    let data = r.dir.path().to_owned();
    let climb = data
        .join("..")
        .join(outside.path().file_name().unwrap())
        .join("far.png");
    let hidden = put(&data.join(".env.d/shot.png"), PNG);
    let fake = put(&data.join("key.png"), b"sk-not-a-picture");
    let text = put(&data.join("notes.txt"), PNG);
    let mut big = PNG.to_vec();
    big.resize(5 * 1024 * 1024 + 1, 0);
    let big = put(&data.join("big.png"), &big);
    for (path, why) in [
        (far, "outside"),
        (climb, "climbs out"),
        (hidden, "hidden folder"),
        (fake, "not a picture"),
        (text, "wrong extension"),
        (big, "too big"),
        (data.join("none.png"), "missing"),
    ] {
        refused(&ask(&r, one_question(by_path(&path), Value::Null)), why);
    }
}

#[test]
fn g19_55_added_folders_and_the_open_workflow_are_allowed() {
    let extra = tempfile::tempdir().unwrap();
    let there = put(&extra.path().join("x.png"), PNG);
    let r = rig();
    let settings = AssistantSettings {
        claude_dirs: vec![extra.path().display().to_string()],
        ..AssistantSettings::default()
    };
    let asked = ask_with(
        &r,
        one_question(by_path(&there), Value::Null),
        settings,
        None,
    );
    assert!(
        image_of(&asked.card)["file"].is_string(),
        "{}",
        asked.card.args
    );

    put(&r.dir.path().join("workflows/wf/y.png"), PNG);
    let screen = ScreenContext {
        workflow: "wf".into(),
        ..ScreenContext::default()
    };
    let asked = ask_with(
        &r,
        one_question(by_path(Path::new("y.png")), Value::Null),
        AssistantSettings::default(),
        Some(screen),
    );
    assert!(
        image_of(&asked.card)["file"].is_string(),
        "{}",
        asked.card.args
    );
}

#[test]
fn g19_237_a_picture_in_a_folder_granted_for_the_orders_is_shown() {
    let granted = tempfile::tempdir().unwrap();
    let there = put(&granted.path().join("AB-7/ai/hoi_Q1.png"), PNG);
    let r = rig();
    refused(
        &ask(&r, one_question(by_path(&there), Value::Null)),
        "not granted yet",
    );
    ahw_core::donai::settings::Settings::update(r.dir.path(), |s| {
        s.folders.push(ahw_core::claude::guard::Folder {
            path: granted.path().to_owned(),
            write: false,
        });
    })
    .unwrap();
    let asked = ask(&r, one_question(by_path(&there), Value::Null));
    assert!(
        image_of(&asked.card)["file"].is_string(),
        "{}",
        asked.card.args
    );
}

#[cfg(windows)]
#[test]
fn g19_56_a_link_that_leads_out_is_refused() {
    let outside = tempfile::tempdir().unwrap();
    put(&outside.path().join("far.png"), PNG);
    let r = rig();
    let link = r.dir.path().join("link");
    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&link)
        .arg(outside.path())
        .output()
        .unwrap();
    assert!(made.status.success(), "no junction");
    let asked = ask(
        &r,
        one_question(by_path(&link.join("far.png")), Value::Null),
    );
    refused(&asked, "junction");
}

#[test]
fn g19_57_a_drawn_svg_is_marked_as_an_illustration_and_an_active_one_is_refused() {
    let r = rig();
    let good =
        r##"<svg viewBox="0 0 10 10"><defs><circle id="c" r="2"/></defs><use href="#c"/></svg>"##;
    let asked = ask(
        &r,
        one_question(
            json!({"svg": good, "alt": "hình thử", "label": "tấm trái"}),
            Value::Null,
        ),
    );
    let image = image_of(&asked.card);
    assert_eq!(image["source"], "Hình minh hoạ · tấm trái");
    assert!(image["svg"].is_null(), "{image}");
    let name = image["file"].as_str().unwrap();
    let kept = std::fs::read_to_string(asked.log.dir().join("files").join(name)).unwrap();
    // Without a namespace an <img> draws nothing.
    assert!(
        kept.contains("xmlns=\"http://www.w3.org/2000/svg\""),
        "{kept}"
    );
    let url = asked.log.picture_url(name).unwrap();
    assert!(url.starts_with("data:image/svg+xml;base64,"), "{url}");

    let huge = format!("<svg>{}</svg>", " ".repeat(200 * 1024));
    for bad in [
        "<svg><script>alert(1)</script></svg>",
        "<svg><svg:script/></svg>",
        "<svg><ForeignObject/></svg>",
        r#"<svg><image href="https://x.test/a.png"/></svg>"#,
        r#"<svg><image xlink:href = 'file:///C:/a.png'/></svg>"#,
        r#"<svg><rect style="fill:url(https://x.test/a)"/></svg>"#,
        r#"<svg><style>@import "a.css";</style></svg>"#,
        r#"<!DOCTYPE svg [<!ENTITY a "b">]><svg/>"#,
        "just words",
        huge.as_str(),
    ] {
        let asked = ask(
            &r,
            one_question(json!({"svg": bad, "alt": "hình thử"}), Value::Null),
        );
        refused(&asked, &bad[..bad.len().min(60)]);
    }
}

/// A one page PDF of 200 x 100 points with a filled square.
#[cfg(windows)]
fn pdf() -> Vec<u8> {
    let stream = "0 0 0 rg 10 10 50 50 re f";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{stream}\nendstream",
            stream.len()
        ),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut at = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        at.push(out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(b"xref\n0 5\n0000000000 65535 f \n");
    for a in at {
        out.extend(format!("{a:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").bytes());
    out
}

#[cfg(windows)]
#[test]
fn g19_58_a_pdf_page_is_drawn_and_cropped() {
    let r = rig();
    let path = put(&r.dir.path().join("ban-ve.pdf"), &pdf());
    let size = |page: Value| {
        let asked = ask(&r, one_question(page, Value::Null));
        let image = image_of(&asked.card);
        assert_eq!(image["source"], "ban-ve.pdf, trang 1", "{image}");
        let name = image["file"].as_str().unwrap();
        let bytes = std::fs::read(asked.log.dir().join("files").join(name)).unwrap();
        assert_eq!(&bytes[1..4], b"PNG");
        let n = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as f64;
        (n(16), n(20))
    };
    let (w, h) = size(json!({"path": path, "page": 1, "alt": "hình thử"}));
    assert!((w / h - 2.0).abs() < 0.02 && w >= 600.0, "{w}x{h}");
    let (w, h) = size(
        json!({"path": path, "page": 1, "crop": [0.0, 0.0, 0.25, 1.0],
        "alt": "hình thử"}),
    );
    assert!((w / h - 0.5).abs() < 0.02, "{w}x{h}");
    let asked = ask(
        &r,
        one_question(
            json!({"path": path, "page": 2, "alt": "hình thử"}),
            Value::Null,
        ),
    );
    refused(&asked, "no page 2");
}

/// Claude Code faked: the lines it answers each line of the app with.
type Script = dyn Fn(&Value) -> Vec<Value> + Send + Sync;

struct FakeCc {
    script: Arc<Script>,
    args: Arc<Mutex<Vec<String>>>,
}

struct FakePipe {
    script: Arc<Script>,
    out: VecDeque<String>,
}

impl ClaudeCli for FakeCc {
    fn open(&self, args: &[String], _: &Path) -> Result<Box<dyn Pipe>, String> {
        *self.args.lock().unwrap() = args.to_vec();
        Ok(Box::new(FakePipe {
            script: Arc::clone(&self.script),
            out: VecDeque::new(),
        }))
    }
}

impl Pipe for FakePipe {
    fn send(&mut self, line: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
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
        let line = self.out.pop_front();
        if line.is_none() {
            std::thread::sleep(wait.min(Duration::from_millis(10)));
        }
        Ok(line)
    }
}

fn claude_tools(r: &ToolRig, questions: bool, call: Value) -> (String, Vec<String>, Vec<Card>) {
    let script = move |v: &Value| -> Vec<Value> {
        let mcp = |id: &str, message: Value| {
            json!({"type": "control_request", "request_id": id, "request":
                {"subtype": "mcp_message", "server_name": "ahw", "message": message}})
        };
        let done = json!({"type": "result", "is_error": false, "session_id": "s", "usage": {}});
        if v["type"] == "user" {
            return vec![mcp(
                "l",
                json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
            )];
        }
        if v["response"]["request_id"] == "l" {
            let tools = &v["response"]["response"]["mcp_response"]["result"]["tools"];
            let names: Vec<&str> = (tools.as_array().unwrap().iter())
                .filter_map(|t| t["name"].as_str())
                .collect();
            if !names.contains(&ASK_USER) {
                return vec![done];
            }
            return vec![mcp(
                "c",
                json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
                    "params": {"name": ASK_USER, "arguments": call}}),
            )];
        }
        if v["response"]["request_id"] == "c" {
            return vec![done];
        }
        vec![]
    };
    let args = Arc::default();
    let cli = Arc::new(FakeCc {
        script: Arc::new(script),
        args: Arc::clone(&args),
    });
    let fake = FakeModel::from_value(json!({"steps": [{"text": "unused"}]}));
    let confirmer = Arc::new(Confirmer::default());
    let Chat { agent, .. } = chat(r, &fake, 100_000, AssistantSettings::default());
    let mut agent: Agent = agent
        .with_confirmer(Arc::clone(&confirmer))
        .with_claude(Engine {
            cli,
            model: None,
            effort: None,
            mode: Mode::Auto,
            dirs: vec![],
        });
    if questions {
        agent = agent.with_questions();
    }
    let worker = std::thread::spawn(move || agent.run_turn("?", None, &NO));
    let mut cards = Vec::new();
    while !worker.is_finished() {
        for card in confirmer.pending() {
            confirmer.decide(&card.id, Decision::Answer(vec![vec!["A".into()]]));
            cards.push(card);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    worker.join().unwrap().unwrap();
    let args: Vec<String> = args.lock().unwrap().clone();
    let at = args.iter().position(|a| a == "--append-system-prompt");
    (args[at.unwrap() + 1].clone(), args, cards)
}

#[test]
fn g19_59_claude_code_can_ask_with_pictures() {
    let r = rig();
    let path = put(&r.dir.path().join("a.png"), PNG);
    let (system, _, cards) = claude_tools(&r, true, one_question(by_path(&path), Value::Null));
    assert!(system.contains("mcp__ahw__ask_user"), "{system}");
    assert!(!system.contains('\n'), "a batch file takes one line");
    assert_eq!(cards.len(), 1);
    assert!(image_of(&cards[0])["file"].is_string(), "{}", cards[0].args);
    let (system, _, cards) = claude_tools(&rig(), false, one_question(Value::Null, Value::Null));
    assert!(!system.contains(ASK_USER) && cards.is_empty(), "{system}");
}

/// A `cli` model that answers its script and keeps what it was asked.
struct Script2 {
    replies: Mutex<VecDeque<String>>,
    seen: Mutex<Vec<Request>>,
}

impl Provider for Script2 {
    fn complete(&self, req: &Request) -> Result<Response, ProviderError> {
        self.seen.lock().unwrap().push(req.clone());
        let text = self.replies.lock().unwrap().pop_front();
        Ok(Response {
            text: text.unwrap_or_else(|| "hết".into()),
            tokens_in: 3,
            tokens_out: 2,
            ..Response::default()
        })
    }
}

fn cli_def() -> ModelDef {
    ModelDef {
        kind: ModelKind::Cli,
        endpoint: "somecli".into(),
        ..agent_rig::def("http://unused", 100_000)
    }
}

struct CliChat {
    agent: Agent,
    log: SessionLog,
    model: Arc<Script2>,
    confirmer: Arc<Confirmer>,
}

fn cli_chat(r: &ToolRig, replies: &[&str], settings: AssistantSettings) -> CliChat {
    let model = Arc::new(Script2 {
        replies: Mutex::new(replies.iter().map(|s| (*s).to_owned()).collect()),
        seen: Mutex::default(),
    });
    let log = SessionLog::open(r.dir.path().join("assistant/sessions/s1")).unwrap();
    let confirmer = Arc::new(Confirmer::default());
    let provider: Arc<dyn Provider> = model.clone();
    let agent = Agent::new(
        r.ctx.clone(),
        r.dir.path(),
        Arc::clone(&r.tools),
        cli_def(),
        provider,
        settings,
        log.clone(),
    )
    .with_confirmer(Arc::clone(&confirmer))
    .with_questions();
    CliChat {
        agent,
        log,
        model,
        confirmer,
    }
}

impl CliChat {
    /// Everything request `i` sent, as one text.
    fn prompt(&self, i: usize) -> String {
        let req = &self.model.seen.lock().unwrap()[i];
        let mut out = req.system.clone();
        for m in &req.messages {
            match m {
                Message::User(t)
                | Message::UserParts { text: t, .. }
                | Message::Assistant { text: t, .. } => out.push_str(t),
                Message::Tool { content, .. } => out.push_str(content),
            }
        }
        out
    }

    fn results(&self) -> Vec<(bool, String)> {
        (self.log.events().unwrap().into_iter())
            .filter_map(|l| match l.event {
                E::ToolResult { ok, summary, .. } => Some((ok, summary)),
                _ => None,
            })
            .collect()
    }
}

fn block(name: &str, args: Value) -> String {
    format!(
        "```ahw-tool\n{}\n```",
        json!({"name": name, "arguments": args})
    )
}

#[test]
fn g19_60_a_block_of_a_cli_model_runs_the_tool_and_its_result_goes_back() {
    let r = rig();
    let first = format!("Để xem.\n{}", block("list_workflows", json!({})));
    let c = cli_chat(&r, &[&first, "Có hai."], AssistantSettings::default());
    let out = c.agent.run_turn("có gì?", None, &NO).unwrap();
    assert_eq!(out.text, "Có hai.");
    {
        let seen = c.model.seen.lock().unwrap();
        assert!(seen.iter().all(|q| q.tools.is_empty()), "no native tools");
    }
    let asked = c.prompt(0);
    for part in [
        "ahw-tool",
        "list_workflows",
        "delete_workflow",
        ASK_USER,
        "có gì?",
    ] {
        assert!(asked.contains(part), "{part}");
    }
    let (ok, summary) = c.results().remove(0);
    assert!(ok && summary.contains("smart"), "{summary}");
    let again = c.prompt(1);
    assert!(
        again.contains("smart") && again.contains("Để xem."),
        "{again}"
    );
    let said: Vec<String> = (c.log.events().unwrap().into_iter())
        .filter_map(|l| match l.event {
            E::Assistant { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(said, ["Để xem.", "Có hai."], "the blocks are not shown");
}

#[test]
fn g19_61_a_tool_that_asks_still_shows_its_card_for_a_cli_model() {
    let r = rig();
    // The level comes from the tool table: deleting always asks.
    let first = block("delete_workflow", json!({"workflow": "wf"}));
    let c = cli_chat(&r, &[&first, "Thôi."], AssistantSettings::default());
    let CliChat {
        agent,
        confirmer,
        log,
        ..
    } = c;
    let worker = std::thread::spawn(move || agent.run_turn_report("xóa wf", None, &NO));
    let card = wait_card(&confirmer);
    assert_eq!(card.tool, "delete_workflow");
    assert!(confirmer.decide(&card.id, Decision::Deny));
    assert_eq!(worker.join().unwrap().end, TurnEnd::Refused);
    assert!(r.dir.path().join("workflows/wf/workflow.json").is_file());
    assert!(
        (log.events().unwrap().iter()).any(|l| matches!(l.event, E::ToolResult { ok: false, .. }))
    );
}

#[test]
fn g19_62_bad_json_is_a_tool_error_and_only_the_exact_block_counts() {
    let r = rig();
    let bad = "```ahw-tool\n{\"name\": \"list_workflows\", oops\n```";
    let c = cli_chat(&r, &[bad, "xin lỗi"], AssistantSettings::default());
    assert_eq!(c.agent.run_turn("?", None, &NO).unwrap().text, "xin lỗi");
    let (ok, summary) = c.results().remove(0);
    assert!(!ok && summary.contains("JSON"), "{summary}");

    let call = r#"{"name": "list_workflows", "arguments": {}}"#;
    for text in [
        format!("```json\n{call}\n```"),
        format!("```ahw-tools\n{call}\n```"),
        format!("````markdown\n```ahw-tool\n{call}\n```\n````"),
        format!("Ví dụ:\n\n    ```ahw-tool\n    {call}\n    ```"),
        format!("viết ```ahw-tool {call}``` giữa dòng"),
    ] {
        let r = rig();
        let c = cli_chat(&r, &[&text], AssistantSettings::default());
        assert_eq!(c.agent.run_turn("?", None, &NO).unwrap().text, text);
        assert!(c.results().is_empty(), "{text}");
    }
    // A CLI that only copies what it was sent calls nothing.
    let r = rig();
    let c = cli_chat(&r, &[], AssistantSettings::default());
    c.agent.run_turn("?", None, &NO).unwrap();
    let echo = c.prompt(0);
    // The rig is held, or its folder is gone before the turn.
    let other = rig();
    let c = cli_chat(&other, &[&echo], AssistantSettings::default());
    c.agent.run_turn("?", None, &NO).unwrap();
    assert!(c.results().is_empty());
    // The one-line form.
    let r = rig();
    let line = format!("```ahw-tool {call}```");
    let c = cli_chat(&r, &[&line, "ok"], AssistantSettings::default());
    c.agent.run_turn("?", None, &NO).unwrap();
    assert!(c.results()[0].0);
}

#[test]
fn g19_63_a_request_without_tools_reaches_a_cli_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let def = ModelDef {
        kind: ModelKind::Cli,
        endpoint: format!("\"{}\" cli plain", env!("CARGO_BIN_EXE_ahw-test-plugin")),
        ..agent_rig::def("http://unused", 100_000)
    };
    let cli = Cli::from_def(&def, dir.path()).unwrap();
    let reply = cli
        .complete(&Request {
            system: "SYS".into(),
            messages: vec![
                Message::User("một".into()),
                Message::Assistant {
                    text: "hai".into(),
                    tool_calls: vec![],
                },
            ],
            tools: vec![],
            timeout: Duration::from_secs(30),
        })
        .unwrap();
    assert_eq!(reply.text, "SYS\n\nmột\n\nhai");
    assert!(reply.tool_calls.is_empty());
}
