//! G5d2 M5: the flow tools of a chat go through `FlowAccess` (AD-24 to AD-27).
//! See `docs/specs/G5-khung-plugin-tro-ly/g5d2-tests.md`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ahw_core::actions::{ActionLog, Filter};
use ahw_core::ai::models::{ModelDef, ModelKind, Models};
use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::agent::{Agent, TurnEnd};
use ahw_core::assistant::hub::{ChatFlow, FlowAccess, FlowHub};
use ahw_core::assistant::merge::Writer;
use ahw_core::assistant::session::SessionLog;
use ahw_core::assistant::tools::{Host, Tools};
use ahw_core::command::{Command as C, Editor, add_model};
use ahw_core::host;
use ahw_core::store::EngineLock;
use ahw_core::types::PortTypes;
use serde_json::{Value, json};

#[path = "support/agent_rig.rs"]
mod agent_rig;
#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/tool_rig.rs"]
mod tool_rig;
use fake_model::FakeModel;
use tool_rig::{FakeHost, ToolRig, rig};

static NO: AtomicBool = AtomicBool::new(false);

/// A `Host` that counts how often a tool asks for an engine.
struct SpyHost {
    inner: Arc<FakeHost>,
    engines: AtomicUsize,
}

impl Host for SpyHost {
    fn engine(&self, workflow: &str) -> Result<Arc<host::Host>, String> {
        self.engines.fetch_add(1, Ordering::SeqCst);
        self.inner.engine(workflow)
    }
    fn open_workflow(&self, workflow: &str) -> Result<(), String> {
        self.inner.open_workflow(workflow)
    }
}

struct Fx {
    r: ToolRig,
    hub: Arc<FlowHub>,
    spy: Arc<SpyHost>,
}

struct Cx {
    flow: Arc<ChatFlow>,
    tools: Arc<Tools>,
    session: PathBuf,
}

impl Fx {
    fn new() -> Self {
        let r = rig();
        let m2 = ModelDef {
            id: "m2".into(),
            name: "M2".into(),
            kind: ModelKind::OpenAi,
            model_id: "y".into(),
            endpoint: String::new(),
            key_env: "AHW_TOOL_RIG_NEVER_SET".into(),
            price_in: 1.0,
            price_out: 2.0,
            context_tokens: 1000,
            max_parallel: 1,
        };
        add_model(&Models::open(r.dir.path().join("models.json")), m2).unwrap();
        let hub = FlowHub::new(r.ctx.clone(), PortTypes::default());
        let spy = Arc::new(SpyHost {
            inner: Arc::clone(&r.host),
            engines: AtomicUsize::new(0),
        });
        Self { r, hub, spy }
    }

    fn dir(&self, wf: &str) -> PathBuf {
        self.r.dir.path().join("workflows").join(wf)
    }

    fn session(&self, id: &str) -> PathBuf {
        self.r.dir.path().join("assistant/sessions").join(id)
    }

    fn flow(&self, id: &str) -> Arc<ChatFlow> {
        let dir = self.session(id);
        fs::create_dir_all(&dir).unwrap();
        Arc::new(ChatFlow::open(self.hub.clone(), &dir, id, &format!("Cuộc {id}")).unwrap())
    }

    fn tools(&self, flow: &Arc<ChatFlow>) -> Arc<Tools> {
        Arc::new(
            Tools::new(
                self.r.ctx.clone(),
                self.r.dir.path(),
                Arc::clone(&self.spy) as Arc<dyn Host>,
            )
            .with_env(|_| None)
            .with_remover(self.r.removed.clone())
            .with_flow(Arc::clone(flow) as Arc<dyn FlowAccess>),
        )
    }

    fn chat(&self, id: &str) -> Cx {
        let flow = self.flow(id);
        Cx {
            tools: self.tools(&flow),
            flow,
            session: self.session(id),
        }
    }

    fn live(&self, wf: &str) -> ahw_core::model::Workflow {
        self.hub.live(&self.dir(wf)).unwrap()
    }

    /// Every file of a folder with its bytes.
    fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(root, &p, out);
                } else {
                    let key = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                    out.insert(key, fs::read(&p).unwrap_or_default());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(dir, dir, &mut out);
        out
    }

    fn action_lines(&self) -> usize {
        ActionLog::open(self.r.dir.path())
            .read(&Filter::default())
            .len()
    }
}

impl Cx {
    fn call(&self, name: &str, wf: &str, mut args: Value) -> Result<Value, String> {
        args["workflow"] = json!(wf);
        self.tools.call(name, &args)
    }

    fn draft_file(&self) -> PathBuf {
        self.session.join("draft.json")
    }
}

fn ids(v: &Value) -> Vec<String> {
    v["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn ad24_every_edit_tool_works_on_the_draft_and_the_live_workflow_stays_put() {
    let fx = Fx::new();
    let (wf, smart) = (fx.dir("wf"), fx.dir("smart"));
    let (c1, c2) = (fx.chat("c1"), fx.chat("c2"));
    let before = (Fx::tree(&wf), Fx::tree(&smart));
    let live_rev = (fx.live("wf").revision, fx.live("smart").revision);

    let added = c1
        .call(
            "add_block",
            "wf",
            json!({"kind": "process", "title": "Xử lý"}),
        )
        .unwrap();
    let id = added["block"].as_str().unwrap().to_owned();
    c1.call(
        "move_block",
        "wf",
        json!({"block": id, "x": 500.0, "y": 40.0}),
    )
    .unwrap();
    c1.call("rename_block", "wf", json!({"block": id, "title": "Mới"}))
        .unwrap();
    let extra = c1
        .call("add_block", "wf", json!({"kind": "process"}))
        .unwrap()["block"]
        .as_str()
        .unwrap()
        .to_owned();
    c1.call("remove_block", "wf", json!({"block": extra}))
        .unwrap();
    c1.call(
        "disconnect",
        "smart",
        json!({"from": "a.text", "to": "b.in"}),
    )
    .unwrap();
    c1.call("connect", "smart", json!({"from": "a.text", "to": "b.in"}))
        .unwrap();
    c1.call(
        "set_block_config",
        "smart",
        json!({"block": "b", "config": {"prompt": "đã sửa"}}),
    )
    .unwrap();
    c1.call(
        "assign_model",
        "smart",
        json!({"block": "b", "model": "m2"}),
    )
    .unwrap();

    // Nothing of the live workflows moved: no file, no revision, no log line.
    assert_eq!((Fx::tree(&wf), Fx::tree(&smart)), before);
    assert_eq!(
        (fx.live("wf").revision, fx.live("smart").revision),
        live_rev
    );
    assert_eq!(fx.action_lines(), 0, "the log is written at the merge");
    assert!(c1.draft_file().exists());

    // The chat that edited reads its draft; another chat reads the live workflow.
    let own = c1.call("get_workflow", "wf", json!({})).unwrap();
    let other = c2.call("get_workflow", "wf", json!({})).unwrap();
    assert!(ids(&own).contains(&id), "{own}");
    assert!(!ids(&other).contains(&id), "{other}");
    let own = c1.call("get_workflow", "smart", json!({})).unwrap();
    let other = c2.call("get_workflow", "smart", json!({})).unwrap();
    assert_eq!(own["blocks"][1]["config"]["model"], "m2");
    assert_eq!(other["blocks"][1]["config"]["model"], "m1");
    let own = c1.call("get_status", "wf", json!({})).unwrap();
    let other = c2.call("get_status", "wf", json!({})).unwrap();
    assert!(ids(&own).contains(&id), "{own}");
    assert!(!ids(&other).contains(&id), "{other}");
}

#[test]
fn ad24_open_workflow_sets_the_target_and_makes_no_draft() {
    let fx = Fx::new();
    let c = fx.chat("c1");
    c.call("open_workflow", "smart", json!({})).unwrap();
    assert_eq!(*fx.r.host.opened.lock().unwrap(), ["smart"]);
    assert!(c.flow.pending().is_empty());
    assert!(!c.draft_file().exists());
}

#[test]
fn ad24_changing_the_target_merges_the_old_draft_or_keeps_it_and_says_why() {
    let fx = Fx::new();
    let (wf, c) = (fx.dir("wf"), fx.chat("c1"));
    c.call("add_block", "wf", json!({"kind": "process"}))
        .unwrap();
    let out = c.call("open_workflow", "smart", json!({})).unwrap();
    assert_eq!(out["opened"], "smart");
    assert_eq!(fx.live("wf").blocks.len(), 3, "the old draft was merged");
    assert!(c.flow.pending().is_empty());
    assert!(!c.draft_file().exists());

    // A merge that is blocked: the draft waits, the target still changes, the answer says why.
    c.call("add_block", "wf", json!({"kind": "process"}))
        .unwrap();
    let lock = EngineLock::acquire(&wf).unwrap();
    let out = c.call("open_workflow", "smart", json!({})).unwrap();
    drop(lock);
    assert_eq!(out["opened"], "smart");
    let kept = out["draft_kept"].to_string();
    assert!(
        kept.contains("wf") && kept.contains("tiến trình khác"),
        "{kept}"
    );
    assert_eq!(fx.live("wf").blocks.len(), 3);
    assert_eq!(c.flow.pending().len(), 1);
    assert!(c.draft_file().exists());
}

/// A model that edits `wf` through the tools and then does `then`.
fn script(then: Value) -> Value {
    json!({"steps": [
        {"tool": {"name": "add_block", "input": {"workflow": "wf", "kind": "process"}}},
        then]})
}

struct Run {
    agent: Agent,
    log: SessionLog,
    flow: Arc<ChatFlow>,
}

fn agent_on(fx: &Fx, fake: &FakeModel, settings: AssistantSettings) -> Run {
    let flow = fx.flow("s1");
    let def = agent_rig::def(&fake.url, 100_000);
    let provider = Arc::new(ahw_core::ai::provider::OpenAi::from_def(&def, |_| None).unwrap());
    let log = SessionLog::open(fx.session("s1")).unwrap();
    let agent = Agent::new(
        fx.r.ctx.clone(),
        fx.r.dir.path(),
        fx.tools(&flow),
        def,
        provider,
        settings,
        log.clone(),
    )
    .with_flow(Arc::clone(&flow) as Arc<dyn FlowAccess>);
    Run { agent, log, flow }
}

impl Run {
    fn kinds(&self) -> Vec<String> {
        self.log
            .events()
            .unwrap()
            .iter()
            .map(|l| {
                serde_json::to_value(&l.event).unwrap()["kind"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect()
    }
}

#[test]
fn ad25_a_normal_end_merges_the_draft_and_the_chat_rests() {
    let fx = Fx::new();
    let fake = FakeModel::from_value(script(json!({"text": "xong"})));
    let run = agent_on(&fx, &fake, AssistantSettings::default());
    let rev = fx.live("wf").revision;
    let report = run.agent.run_turn_report("thêm một khối", None, &NO);
    assert_eq!(report.result.unwrap().text, "xong");
    assert_eq!(report.end, TurnEnd::Normal);
    assert!(!report.draft_left);
    assert!(!run.agent.has_draft());
    assert_eq!(fx.live("wf").blocks.len(), 3);
    assert_eq!(fx.live("wf").revision, rev + 1, "one merge, one revision");
    assert!(!fx.session("s1").join("draft.json").exists());
    assert!(run.kinds().contains(&"system_note".to_owned()));
}

#[test]
fn ad25_stop_error_and_a_refused_card_keep_the_draft_and_it_merges_or_goes_on_request() {
    // Stop: the second call of the model is slow; the user stops while it waits.
    let fx = Fx::new();
    let fake = FakeModel::from_value(script(json!({"delay_ms": 5000, "text": "chậm"})));
    let run = Arc::new(agent_on(&fx, &fake, AssistantSettings::default()));
    let stop = Arc::new(AtomicBool::new(false));
    let worker = {
        let (run, stop) = (Arc::clone(&run), Arc::clone(&stop));
        std::thread::spawn(move || run.agent.run_turn_report("thêm", None, &stop))
    };
    let draft = fx.session("s1").join("draft.json");
    let until = Instant::now() + Duration::from_secs(10);
    while !draft.exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    stop.store(true, Ordering::SeqCst);
    let report = worker.join().unwrap();
    assert_eq!(report.end, TurnEnd::Stopped);
    assert!(report.draft_left, "the flag for an unmerged draft is on");
    assert!(run.agent.has_draft());
    assert!(draft.exists());
    assert_eq!(fx.live("wf").blocks.len(), 2, "not merged");

    // A new message goes on with that very draft; its normal end merges both edits once.
    let again = FakeModel::from_value(json!({"steps": [
        {"tool": {"name": "rename_block", "input": {"workflow": "wf", "block": "process-1", "title": "Tiếp"}}},
        {"text": "xong"}]}));
    let second = agent_on(&fx, &again, AssistantSettings::default());
    assert!(second.flow.workflow(&fx.dir("wf")).unwrap().blocks.len() == 3);
    let rev = fx.live("wf").revision;
    let report = second.agent.run_turn_report("đặt tên", None, &NO);
    assert_eq!(report.end, TurnEnd::Normal);
    let live = fx.live("wf");
    assert_eq!(live.revision, rev + 1);
    assert_eq!(live.blocks[2].title, "Tiếp");
    assert!(!draft.exists());

    // Error: the turn runs out of steps.
    let fx = Fx::new();
    let fake = FakeModel::from_value(json!({"steps": [
        {"tool": {"name": "add_block", "input": {"workflow": "wf", "kind": "process"}}}]}));
    let settings = AssistantSettings {
        max_steps: 2,
        ..Default::default()
    };
    let run = agent_on(&fx, &fake, settings);
    let report = run.agent.run_turn_report("lặp", None, &NO);
    assert_eq!(report.end, TurnEnd::Failed);
    assert!(report.result.is_err());
    assert!(report.draft_left);
    assert_eq!(fx.live("wf").blocks.len(), 2);
    let draft = fx.session("s1").join("draft.json");
    assert!(draft.exists());
    // "Gộp" puts it into the live workflow.
    run.flow.merge_now(&fx.dir("wf")).unwrap().unwrap();
    assert_eq!(fx.live("wf").blocks.len(), 4);
    assert!(!draft.exists());

    // A card the user refused: the turn ends as refused and the draft waits.
    let fx = Fx::new();
    let fake = FakeModel::from_value(json!({"steps": [
        {"tool": {"name": "add_block", "input": {"workflow": "wf", "kind": "process"}}},
        {"tool": {"name": "purge", "input": {"days": 7}}},
        {"text": "không được rồi"}]}));
    let run = agent_on(&fx, &fake, AssistantSettings::default());
    let report = run.agent.run_turn_report("thêm rồi dọn", None, &NO);
    assert_eq!(report.end, TurnEnd::Refused);
    assert!(report.draft_left);
    assert_eq!(fx.live("wf").blocks.len(), 2);
    // "Bỏ nháp": the live workflow stays as it was.
    assert!(run.flow.discard(&fx.dir("wf")));
    assert_eq!(fx.live("wf").blocks.len(), 2);
    assert!(!run.agent.has_draft());
}

#[test]
fn ad26_a_tool_that_acts_on_the_live_workflow_merges_the_draft_first() {
    let fx = Fx::new();
    for tool in ["run", "create_job", "step", "pause_block", "resume_block"] {
        let c = fx.chat(&format!("c-{tool}"));
        let title = format!("trước {tool}");
        c.call("rename_block", "wf", json!({"block": "a", "title": title}))
            .unwrap();
        assert_ne!(fx.live("wf").blocks[0].title, title);
        let out = c
            .call(tool, "wf", json!({"block": "a", "text": "hi"}))
            .unwrap();
        assert_eq!(fx.live("wf").blocks[0].title, title, "{tool} merged first");
        assert!(c.flow.pending().is_empty(), "{tool}");
        assert!(!c.draft_file().exists(), "{tool}");
        if tool == "create_job" {
            // The job is made by the revision after the merge.
            let job = out["jobs"][0].as_str().unwrap();
            let pinned =
                fs::read_to_string(fx.dir("wf").join("runs").join(job).join("revision")).unwrap();
            assert_eq!(pinned.trim(), fx.live("wf").revision.to_string());
        }
        if tool == "run" {
            fx.r.host.engine_of("wf").stop().unwrap();
        }
    }
}

#[test]
fn ad26_a_blocked_merge_stops_the_tool_with_the_reason_and_makes_no_job() {
    let fx = Fx::new();
    let wf = fx.dir("wf");
    let c = fx.chat("c1");
    c.call("rename_block", "wf", json!({"block": "a", "title": "x"}))
        .unwrap();
    let lock = EngineLock::acquire(&wf).unwrap();
    for tool in ["run", "create_job", "step", "pause_block", "resume_block"] {
        let err = c
            .call(tool, "wf", json!({"block": "a", "text": "hi"}))
            .unwrap_err();
        assert!(err.contains("tiến trình khác"), "{tool}: {err}");
    }
    drop(lock);
    assert_eq!(fx.spy.engines.load(Ordering::SeqCst), 0, "Host not called");
    assert!(!wf.join("runs").exists(), "no job was made");
    assert!(c.draft_file().exists(), "the draft stays");
    assert_eq!(fx.live("wf").blocks[0].title, "");

    // A chat without a draft acts straight away, as in d1.
    let plain = fx.chat("c2");
    let out = plain
        .call("create_job", "wf", json!({"block": "a", "text": "hi"}))
        .unwrap();
    assert_eq!(out["jobs"].as_array().unwrap().len(), 1);
    assert!(fx.spy.engines.load(Ordering::SeqCst) > 0);
}

#[test]
fn ad26_a_draft_with_an_ai_block_asks_before_it_makes_a_job() {
    let fx = Fx::new();
    let c = fx.chat("c1");
    let args = json!({"workflow": "wf", "block": "a"});
    assert_eq!(
        c.tools.level("create_job", &args).unwrap(),
        ahw_core::assistant::Level::Direct
    );
    c.call("add_block", "wf", json!({"kind": "ai"})).unwrap();
    assert_eq!(
        c.tools.level("create_job", &args).unwrap(),
        ahw_core::assistant::Level::Ask,
        "the draft has an ai block even though the live workflow has none"
    );
}

fn attach_editor(fx: &Fx, wf: &str) -> Arc<Mutex<Editor>> {
    let dir = fx.dir(wf);
    let ed = Arc::new(Mutex::new(
        Editor::open(&dir, fx.r.ctx.clone(), PortTypes::default()).unwrap(),
    ));
    fx.hub.attach(&dir, Arc::clone(&ed));
    ed
}

#[test]
fn ad27_undo_and_redo_of_a_chat_touch_only_its_draft() {
    let fx = Fx::new();
    let ed = attach_editor(&fx, "wf");
    // The user's own work is in the live history.
    fx.hub
        .edit(
            &fx.dir("wf"),
            Writer::User,
            C::RenameBlock {
                id: "a".into(),
                title: "của tôi".into(),
            },
        )
        .unwrap();
    let (rev, label) = {
        let e = ed.lock().unwrap();
        (
            e.workflow().revision,
            e.history().undo_label().map(str::to_owned),
        )
    };
    let wf_file = Fx::tree(&fx.dir("wf"));

    let c1 = fx.chat("c1");
    c1.call("add_block", "wf", json!({"kind": "process"}))
        .unwrap();
    assert_eq!(c1.call("undo", "wf", json!({})).unwrap()["undone"], true);
    assert_eq!(
        ids(&c1.call("get_workflow", "wf", json!({})).unwrap()).len(),
        2
    );
    assert_eq!(c1.call("redo", "wf", json!({})).unwrap()["redone"], true);
    assert_eq!(
        ids(&c1.call("get_workflow", "wf", json!({})).unwrap()).len(),
        3
    );

    // A chat with no draft is refused and the live history is as it was.
    let c2 = fx.chat("c2");
    for tool in ["undo", "redo"] {
        let err = c2.call(tool, "wf", json!({})).unwrap_err();
        assert!(err.contains("cuộc này chưa sửa luồng việc nào"), "{err}");
    }
    {
        let e = ed.lock().unwrap();
        assert_eq!(e.workflow().revision, rev);
        assert_eq!(e.history().undo_label().map(str::to_owned), label);
        assert!(!e.history().can_redo());
    }
    assert_eq!(Fx::tree(&fx.dir("wf")), wf_file);
    assert_eq!(fx.live("wf").blocks[0].title, "của tôi");

    // Once the draft is merged, undo of the chat is refused again; the merge itself is one
    // step of the live history, which only the user's Undo reverses.
    c1.flow.merge_now(&fx.dir("wf")).unwrap().unwrap();
    let err = c1.call("undo", "wf", json!({})).unwrap_err();
    assert!(err.contains("cuộc này chưa sửa luồng việc nào"), "{err}");
    let e = ed.lock().unwrap();
    assert_eq!(e.workflow().revision, rev + 1);
    assert!(e.history().undo_label().unwrap().contains("gộp 1 thay đổi"));
}
