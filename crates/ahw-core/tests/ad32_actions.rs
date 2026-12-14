//! G5d2 M7: the action log of merges and conflicts, the assistant's cost split by chat, and
//! keys that never leak (AD-32 to AD-34). See `docs/specs/G5-khung-plugin-tro-ly/g5d2-tests.md`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ahw_core::actions::{Action, ActionLog, Actor};
use ahw_core::ai::provider::OpenAi;
use ahw_core::assistant::agent::Agent;
use ahw_core::assistant::confirm::Decision;
use ahw_core::assistant::hub::FlowHub;
use ahw_core::assistant::merge::Writer;
use ahw_core::assistant::pool::{ChatPool, ChatState, MakeAgent};
use ahw_core::assistant::session::{SessionEvent as E, Sessions};
use ahw_core::assistant::tools::Tools;
use ahw_core::assistant::{AssistantSettings, Redactor};
use ahw_core::command::Command as C;
use ahw_core::report::{AssistantCost, assistant_cost, render_assistant_cost};
use ahw_core::types::PortTypes;
use serde_json::{Value, json};

#[path = "support/agent_rig.rs"]
mod agent_rig;
#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/tool_rig.rs"]
mod tool_rig;
use fake_model::FakeModel;
use tool_rig::{KEY, ToolRig, rig};

fn wait(what: &str, mut ready: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(15);
    while !ready() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn idle(pool: &ChatPool, id: &str) -> bool {
    pool.list()
        .unwrap()
        .iter()
        .any(|c| c.id == id && c.state == ChatState::Idle)
}

fn says(text: &str) -> FakeModel {
    FakeModel::from_value(json!({"steps": [{"text": text}]}))
}

/// Each chat's agent runs on the fake model filed under the chat's name, at `(price in, price out)`.
fn maker(
    r: &ToolRig,
    models: HashMap<String, (String, f64, f64)>,
    redactor: Arc<Redactor>,
) -> MakeAgent {
    let (ctx, data) = (r.ctx.clone(), r.dir.path().to_owned());
    let (host, removed) = (Arc::clone(&r.host), Arc::clone(&r.removed));
    Arc::new(move |parts| {
        let (url, price_in, price_out) = models.get(&parts.name).expect("a model for the chat");
        let mut def = agent_rig::def(url, 100_000);
        (def.price_in, def.price_out) = (*price_in, *price_out);
        let provider = Arc::new(OpenAi::from_def(&def, |_| None).unwrap());
        let tools = Tools::new(ctx.clone(), &data, host.clone())
            .with_remover(removed.clone())
            .with_env(|_| None)
            .with_plugins(Arc::new(ahw_core::plugins::PluginManager::new(
                ahw_core::context::Context::new(),
                &data,
            )))
            .with_flow(Arc::clone(&parts.flow));
        Ok(Agent::new(
            ctx.clone(),
            &data,
            Arc::new(tools),
            def,
            provider,
            AssistantSettings::default(),
            parts.log.clone(),
        )
        .with_flow(parts.flow)
        .with_confirmer(parts.confirmer)
        .with_redactor(Arc::clone(&redactor)))
    })
}

fn pool(r: &ToolRig, models: HashMap<String, (String, f64, f64)>) -> (ChatPool, Arc<FlowHub>) {
    let redactor = Arc::new(Redactor::new([KEY]));
    let hub = FlowHub::new(r.ctx.clone(), PortTypes::default());
    let pool = ChatPool::new(
        Sessions::new(r.dir.path()),
        hub.clone(),
        maker(r, models, Arc::clone(&redactor)),
    )
    .with_redactor(redactor);
    (pool, hub)
}

fn on(fake: &FakeModel) -> (String, f64, f64) {
    (fake.url.clone(), 2.0, 8.0)
}

fn blk(id: &str, config: Value) -> Value {
    json!({"id": id, "kind": "process",
        "inputs": [{"name": "in", "type": "text"}],
        "outputs": [{"name": "out", "type": "text"}], "config": config})
}

/// Workflow `p` with blocks `x` and `y`; `y` already holds a key the user typed in.
fn workflow(r: &ToolRig) -> PathBuf {
    let dir = r.dir.path().join("workflows/p");
    fs::create_dir_all(&dir).unwrap();
    let wf = json!({"schema_version": 1, "name": "p",
        "blocks": [blk("x", json!({})), blk("y", json!({"api": KEY}))]});
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
    dir
}

fn set(block: &str, config: Value) -> C {
    C::SetBlockConfig {
        id: block.into(),
        config,
    }
}

/// Every line of `actions.jsonl` as JSON, oldest first.
fn lines(r: &ToolRig) -> Vec<Value> {
    fs::read_to_string(r.dir.path().join("actions.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn of_command(r: &ToolRig, command: &str) -> Vec<Value> {
    lines(r)
        .into_iter()
        .filter(|l| l["command"] == command)
        .collect()
}

#[test]
fn ad32_with_chat_adds_by_assistant_and_chat_and_a_user_line_keeps_every_byte() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("actions.jsonl");
    let log = ActionLog::open(dir.path());
    let user = Action {
        time_ms: 5,
        ..Action::now(Actor::User, "add_block", "workflow/w", "thêm khối")
    };
    log.record(&user).unwrap();
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "{\"time_ms\":5,\"by\":\"user\",\"command\":\"add_block\",\"target\":\"workflow/w\",\"summary\":\"thêm khối\",\"ok\":true}\n",
        "a user line has no `chat`, byte for byte as before"
    );

    // The same action through a chat: the log decides who and which chat.
    log.with_chat("c1").record(&user).unwrap();
    log.with_chat("c2").note(&user);
    let mut text = fs::read_to_string(&file).unwrap();
    let rows: Vec<Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(
        (rows[1]["by"].clone(), rows[1]["chat"].clone()),
        (json!("assistant"), json!("c1"))
    );
    assert_eq!(
        (rows[2]["by"].clone(), rows[2]["chat"].clone()),
        (json!("assistant"), json!("c2"))
    );
    assert!(rows[0].get("chat").is_none());

    // A line written before `chat` existed still reads.
    text.push_str("{\"time_ms\":1,\"by\":\"assistant\",\"command\":\"old\",\"target\":\"t\",\"summary\":\"s\",\"ok\":true}\n");
    fs::write(&file, text).unwrap();
    let read = log.read(&Default::default());
    assert_eq!(read.len(), 4);
    assert_eq!(
        (read[0].command.as_str(), read[0].chat.clone()),
        ("old", None)
    );
    assert_eq!(read[1].chat.as_deref(), Some("c2"));
}

#[test]
fn ad32_a_merge_writes_one_merge_line_per_chat_and_each_conflict_one_more() {
    let r = rig();
    let dir = workflow(&r);
    let fake = says("xong");
    let models = ["A", "B", "C", "D"]
        .iter()
        .map(|n| (n.to_string(), on(&fake)))
        .collect();
    let (pool, hub) = pool(&r, models);
    let ids: Vec<String> = ["A", "B", "C", "D"]
        .iter()
        .map(|n| pool.new_chat(n).unwrap())
        .collect();
    let [a, b, c, d] = [&ids[0], &ids[1], &ids[2], &ids[3]];

    // Two chats change two different blocks: two merges, no conflict.
    pool.flow(a)
        .unwrap()
        .apply(&dir, set("x", json!({"k": "a1"})))
        .unwrap();
    pool.flow(b)
        .unwrap()
        .apply(&dir, set("y", json!({"api": KEY, "k": "b1"})))
        .unwrap();
    assert!(
        lines(&r).is_empty(),
        "editing a draft writes nothing (AD-24)"
    );
    pool.merge(a, &dir).unwrap().unwrap();
    pool.merge(b, &dir).unwrap().unwrap();
    let merges = of_command(&r, "merge");
    assert_eq!(merges.len(), 2, "{merges:?}");
    for (line, chat) in merges.iter().zip([a, b]) {
        assert_eq!(line["by"], "assistant");
        assert_eq!(line["chat"], json!(chat));
        assert_eq!(line["target"], "workflow/p");
        assert_eq!(line["ok"], true);
        assert_eq!(
            line["result"],
            json!({"n_changes": 1, "conflicts": 0, "renamed": []})
        );
        assert_eq!(
            line["rev_after"].as_u64(),
            line["rev_before"].as_u64().map(|n| n + 1)
        );
    }
    assert_ne!(merges[0]["chat"], merges[1]["chat"]);
    assert!(of_command(&r, "conflict").is_empty());
    assert!(
        of_command(&r, "merge_draft").is_empty(),
        "one line per merge, not two"
    );

    // C changes what A changed: C comes later and wins, so A is the loser.
    pool.flow(c)
        .unwrap()
        .apply(&dir, set("x", json!({"k": "c1"})))
        .unwrap();
    // The draft of C was made after A merged, so edit live again to give C something to clash with.
    hub.edit(&dir, Writer::Chat(a.clone()), set("x", json!({"k": "a2"})))
        .unwrap();
    let merged = pool.merge(c, &dir).unwrap().unwrap();
    assert_eq!(merged.conflicts.len(), 1);
    let conflicts = of_command(&r, "conflict");
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    assert_eq!(conflicts[0]["by"], "assistant");
    assert_eq!(conflicts[0]["chat"], json!(c));
    assert_eq!(conflicts[0]["result"]["winner"], json!(c));
    assert_eq!(conflicts[0]["result"]["loser"], json!(a));
    assert_eq!(of_command(&r, "merge").len(), 3);
    assert_eq!(of_command(&r, "merge")[2]["result"]["conflicts"], 1);

    // Against the user's own edit the user wins, and the line says `user`.
    pool.flow(d)
        .unwrap()
        .apply(&dir, set("x", json!({"k": "d1"})))
        .unwrap();
    hub.edit(&dir, Writer::User, set("x", json!({"k": "u1"})))
        .unwrap();
    pool.merge(d, &dir).unwrap().unwrap();
    let conflicts = of_command(&r, "conflict");
    assert_eq!(conflicts.len(), 2);
    assert_eq!(conflicts[1]["chat"], json!(d));
    assert_eq!(conflicts[1]["result"]["winner"], "user");
    assert_eq!(conflicts[1]["result"]["loser"], json!(d));
    for line in &conflicts {
        let text = line.to_string();
        for value in ["a1", "a2", "c1", "d1", "u1"] {
            assert!(
                !text.contains(value),
                "a conflict line keeps no values: {text}"
            );
        }
    }
}

#[test]
fn ad33_three_parallel_chats_cost_the_sum_of_each_and_the_report_splits_by_chat() {
    let r = rig();
    let step = |tin: u64, tout: u64| {
        FakeModel::from_value(
            json!({"steps": [{"text": "xong", "tokens_in": tin, "tokens_out": tout, "delay_ms": 150}]}),
        )
    };
    // (tokens in, tokens out, price in, price out) per million tokens.
    let plan = [
        ("A", 1000u64, 500u64, 1.0f64, 2.0f64),
        ("B", 2000, 100, 5.0, 10.0),
        ("C", 300, 300, 0.5, 0.25),
    ];
    let fakes: Vec<FakeModel> = plan.iter().map(|p| step(p.1, p.2)).collect();
    let models = plan
        .iter()
        .zip(&fakes)
        .map(|(p, f)| (p.0.to_owned(), (f.url.clone(), p.3, p.4)))
        .collect();
    let (pool, _hub) = pool(&r, models);
    let ids: Vec<String> = plan.iter().map(|p| pool.new_chat(p.0).unwrap()).collect();
    for (id, p) in ids.iter().zip(&plan) {
        pool.start_turn(id, &format!("việc của {}", p.0), None)
            .unwrap();
    }
    for id in &ids {
        wait("a chat to finish", || idle(&pool, id));
    }
    // A summary of a long chat costs too.
    let sessions = Sessions::new(r.dir.path());
    sessions
        .open(&ids[0])
        .unwrap()
        .append(&E::Summary {
            upto: 1,
            text: "s".into(),
            tokens_in: 10,
            tokens_out: 5,
            cost: 0.25,
        })
        .unwrap();

    let usd = |p: &(&str, u64, u64, f64, f64)| (p.1 as f64 * p.3 + p.2 as f64 * p.4) / 1e6;
    let report = assistant_cost(&sessions).unwrap();
    assert_eq!(report.chats.len(), 3);
    let mut sum = 0.0;
    for (id, p) in ids.iter().zip(&plan) {
        let chat = report.chats.iter().find(|c| &c.id == id).unwrap();
        let want = usd(p) + if p.0 == "A" { 0.25 } else { 0.0 };
        assert!(
            (chat.cost.usd - want).abs() < 1e-12,
            "{}: {} vs {want}",
            p.0,
            chat.cost.usd
        );
        assert_eq!(
            chat.name,
            format!("việc của {}", p.0),
            "named by its first message"
        );
        sum += want;
    }
    assert!(
        (report.total.usd - sum).abs() < 1e-12,
        "{} vs {sum}",
        report.total.usd
    );
    assert_eq!(report.total.tokens_in, 1000 + 2000 + 300 + 10);
    assert_eq!(report.total.tokens_out, 500 + 100 + 300 + 5);

    let text = render_assistant_cost(&report);
    assert!(text.starts_with("Trợ lý:"), "{text}");
    for (id, p) in ids.iter().zip(&plan) {
        assert!(
            text.contains(id) && text.contains(&format!("việc của {}", p.0)),
            "{text}"
        );
    }

    // Each turn keeps the price it was logged at, so reading again gives the same report.
    assert_eq!(assistant_cost(&sessions).unwrap(), report);

    // A report without the split (made before the chats were told apart) still prints.
    let old = AssistantCost {
        total: report.total,
        chats: Vec::new(),
    };
    let text = render_assistant_cost(&old);
    assert!(
        text.starts_with("Trợ lý:") && text.lines().count() == 1,
        "{text}"
    );
}

/// Every file under `root` that holds `needle`, except the workflow `own`: its `workflow.json`
/// and the copies of it in `state/revisions` are the user's own data and keep what the user typed.
fn leaks(root: &Path, needle: &str, own: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut todo = vec![root.to_owned()];
    while let Some(dir) = todo.pop() {
        for e in fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else if p != own.join("workflow.json")
                && !p.starts_with(own.join("state/revisions"))
                && fs::read(&p)
                    .is_ok_and(|b| b.windows(needle.len()).any(|w| w == needle.as_bytes()))
            {
                found.push(p);
            }
        }
    }
    found
}

#[test]
fn ad34_a_key_never_reaches_a_file_a_log_a_card_a_note_or_a_request() {
    let r = rig();
    let dir = workflow(&r);
    let own = dir.clone(); // `y.api`, the user's own value, lives in its files
    let call = |name: &str, input: Value| json!({"tool": {"name": name, "input": input}});
    // A: the model repeats the key in a tool call, reads the workflow back, and answers with it.
    let fa = FakeModel::from_value(json!({"steps": [
        call("set_block_config", json!({"workflow": "p", "block": "x", "config": {"k": KEY}})),
        call("get_workflow", json!({"workflow": "p"})),
        {"text": format!("đã đặt {KEY}")},
    ]}));
    // E: a tool that asks first, with the key in its arguments.
    let fe = FakeModel::from_value(json!({"steps": [
        call("purge", json!({"days": 7, "note": KEY})),
        {"text": "xong"},
    ]}));
    let fb = says("b");
    let models = HashMap::from([
        ("A".to_owned(), on(&fa)),
        ("B".to_owned(), on(&fb)),
        ("E".to_owned(), on(&fe)),
    ]);
    let (pool, _hub) = pool(&r, models);
    let (a, b, e) = (
        pool.new_chat("A").unwrap(),
        pool.new_chat("B").unwrap(),
        pool.new_chat("E").unwrap(),
    );

    // B holds a draft whose value is the key (set without the model) and whose copy of `y` has it too.
    pool.flow(&b)
        .unwrap()
        .apply(&dir, set("x", json!({"k": KEY})))
        .unwrap();
    assert!(
        leaks(r.dir.path(), KEY, &own).is_empty(),
        "draft.json: {:?}",
        leaks(r.dir.path(), KEY, &own)
    );

    // E waits at a card that carries the key.
    pool.start_turn(&e, &format!("dọn {KEY}"), None).unwrap();
    wait("the card", || !pool.pending_cards().is_empty());
    assert!(
        !format!("{:?}", pool.pending_cards()).contains(KEY),
        "the card shows the key"
    );
    assert!(pool.decide(&e, &pool.pending_cards()[0].card.id, Decision::Deny));
    wait("E", || idle(&pool, &e));

    // A runs and merges; then B merges over it and the conflict notes name both values.
    pool.start_turn(&a, &format!("đặt khóa {KEY} vào khối x"), None)
        .unwrap();
    wait("A", || idle(&pool, &a));
    pool.merge(&b, &dir).unwrap().unwrap();
    pool.take_notices();

    for body in agent_rig::bodies(&fa).iter().chain(&agent_rig::bodies(&fe)) {
        assert!(!body.contains(KEY), "a request to the model holds the key");
    }
    let found = leaks(r.dir.path(), KEY, &own);
    assert!(found.is_empty(), "the key is in {found:?}");
    // The notes of the conflict exist (so the check above saw them) and hide the value.
    let notes: Vec<String> = Sessions::new(r.dir.path())
        .open(&b)
        .unwrap()
        .events()
        .unwrap()
        .into_iter()
        .filter_map(|l| match l.event {
            E::SystemNote { text } => Some(text),
            _ => None,
        })
        .collect();
    assert!(
        notes
            .iter()
            .any(|n| n.contains("Xung đột") && n.contains("***")),
        "{notes:?}"
    );
}
