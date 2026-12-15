//! G5d2 M6: the chat pool (AD-28 to AD-31, AD-41).
//! See `docs/specs/G5-khung-plugin-tro-ly/g5d2-tests.md`.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ahw_core::ai::limits::Limits;
use ahw_core::ai::provider::OpenAi;
use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::agent::Agent;
use ahw_core::assistant::confirm::{self, Decision};
use ahw_core::assistant::hub::FlowHub;
use ahw_core::assistant::merge::Writer;
use ahw_core::assistant::pool::{
    ChatPool, ChatState, INTERRUPTED, MAX_RUNNING, MakeAgent, PoolError,
};
use ahw_core::assistant::session::{SessionEvent as E, Sessions};
use ahw_core::assistant::tools::Tools;
use ahw_core::command::Command as C;
use ahw_core::types::PortTypes;
use serde_json::{Value, json};

#[path = "support/agent_rig.rs"]
mod agent_rig;
#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/tool_rig.rs"]
mod tool_rig;
use fake_model::FakeModel;
use tool_rig::{ToolRig, rig};

fn purge() -> Value {
    json!({"tool": {"name": "purge", "input": {"days": 7}}})
}

fn slow(ms: u64) -> FakeModel {
    FakeModel::from_value(json!({"steps": [{"text": "xong", "delay_ms": ms}]}))
}

fn wait(what: &str, mut ready: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(15);
    while !ready() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Makes the agent of a chat on the fake model whose url is filed under the chat's name (or
/// `*`), each model with room for `max_parallel` calls.
fn maker(r: &ToolRig, urls: HashMap<String, String>, max_parallel: u32) -> MakeAgent {
    let (ctx, data) = (r.ctx.clone(), r.dir.path().to_owned());
    let (host, removed) = (Arc::clone(&r.host), Arc::clone(&r.removed));
    Arc::new(move |parts| {
        let url = urls
            .get(&parts.name)
            .or_else(|| urls.get("*"))
            .expect("a url");
        let mut def = agent_rig::def(url, 100_000);
        def.max_parallel = max_parallel;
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
        .with_confirmer(parts.confirmer))
    })
}

fn pool_with(r: &ToolRig, make: MakeAgent) -> (ChatPool, Arc<FlowHub>) {
    let hub = FlowHub::new(r.ctx.clone(), PortTypes::default());
    let pool = ChatPool::new(Sessions::new(r.dir.path()), hub.clone(), make);
    (pool, hub)
}

fn one(r: &ToolRig, fake: &FakeModel) -> (ChatPool, Arc<FlowHub>) {
    let urls = HashMap::from([("*".to_owned(), fake.url.clone())]);
    pool_with(r, maker(r, urls, 4))
}

fn events(r: &ToolRig, id: &str) -> Vec<E> {
    let log = Sessions::new(r.dir.path()).open(id).unwrap();
    log.events().unwrap().into_iter().map(|l| l.event).collect()
}

fn idle(pool: &ChatPool, id: &str) -> bool {
    let list = pool.list().unwrap();
    list.iter()
        .any(|c| c.id == id && c.state == ChatState::Idle)
}

fn state(pool: &ChatPool, id: &str) -> ChatState {
    pool.list()
        .unwrap()
        .into_iter()
        .find(|c| c.id == id)
        .unwrap()
        .state
}

fn has_assistant(r: &ToolRig, id: &str) -> bool {
    events(r, id)
        .iter()
        .any(|e| matches!(e, E::Assistant { .. }))
}

#[test]
fn ad28_three_run_at_once_the_fourth_is_handed_back_and_the_count_frees() {
    let r = rig();
    let fake = slow(700);
    let (pool, _) = one(&r, &fake);
    let ids: Vec<_> = (0..4)
        .map(|n| pool.new_chat(&format!("Cuộc {n}")).unwrap())
        .collect();
    for id in &ids[..3] {
        pool.start_turn(id, "chạy", None).unwrap();
    }
    let err = pool.start_turn(&ids[3], "tin bốn", None).unwrap_err();
    assert_eq!(err.to_string(), "đã đủ 3 cuộc đang chạy");
    match err {
        PoolError::Full { max, text } => {
            assert_eq!(
                (max, text.as_str()),
                (MAX_RUNNING, "tin bốn"),
                "the text comes back"
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(
        events(&r, &ids[3]).is_empty(),
        "nothing was written for the refused message"
    );
    assert!(
        ids[..3]
            .iter()
            .all(|id| state(&pool, id) == ChatState::Running)
    );

    wait("one of three to end", || {
        ids[..3].iter().any(|id| idle(&pool, id))
    });
    pool.start_turn(&ids[3], "tin bốn", None).unwrap();
    for id in &ids {
        wait("a turn to end", || idle(&pool, id));
        assert!(has_assistant(&r, id), "chat {id} ended with its answer");
    }
    assert_eq!(
        fake.peak_in_flight(),
        3,
        "three calls were in flight at once"
    );
}

#[test]
fn ad28_a_chat_waiting_for_a_card_counts_and_idle_chats_do_not() {
    let r = rig();
    let fake = FakeModel::from_value(json!({"steps": [purge()]}));
    let (pool, _) = one(&r, &fake);
    let ids: Vec<_> = (0..4)
        .map(|n| pool.new_chat(&format!("Cuộc {n}")).unwrap())
        .collect();
    for id in &ids[..3] {
        pool.start_turn(id, "dọn", None).unwrap();
    }
    wait("three cards", || {
        ids[..3]
            .iter()
            .all(|id| state(&pool, id) == ChatState::WaitingConfirm)
    });
    assert!(matches!(
        pool.start_turn(&ids[3], "nữa", None),
        Err(PoolError::Full { max: 3, .. })
    ));
    for id in &ids[..3] {
        assert!(pool.stop(id));
    }
    for id in &ids[..3] {
        wait("stop", || idle(&pool, id));
    }

    // Idle chats are not limited.
    let r = rig();
    let (pool, _) = one(&r, &slow(1));
    for n in 0..60 {
        pool.new_chat(&format!("Nghỉ {n}")).unwrap();
    }
    let list = pool.list().unwrap();
    assert_eq!(list.len(), 60);
    assert!(
        list.iter()
            .all(|c| c.state == ChatState::Idle && !c.has_draft)
    );
}

#[test]
fn ad29_stop_ends_one_chat_and_the_others_go_on() {
    let r = rig();
    let (slowest, fast) = (slow(8000), slow(900));
    let urls = HashMap::from([
        ("S".to_owned(), slowest.url.clone()),
        ("*".to_owned(), fast.url.clone()),
    ]);
    let (pool, _) = pool_with(&r, maker(&r, urls, 4));
    let s = pool.new_chat("S").unwrap();
    let others: Vec<_> = ["P", "Q"]
        .iter()
        .map(|n| pool.new_chat(n).unwrap())
        .collect();
    pool.start_turn(&s, "chậm", None).unwrap();
    for id in &others {
        pool.start_turn(id, "nhanh", None).unwrap();
    }
    std::thread::sleep(Duration::from_millis(300));
    let at = Instant::now();
    assert!(pool.stop(&s));
    wait("the stopped chat", || idle(&pool, &s));
    assert!(at.elapsed() < Duration::from_secs(2), "{:?}", at.elapsed());
    assert!(
        events(&r, &s).contains(&E::Cancelled),
        "the log has the cancel"
    );
    assert!(!pool.stop(&s), "nothing is left to stop");
    for id in &others {
        wait("an unstopped chat", || idle(&pool, id));
        let ev = events(&r, id);
        assert!(!ev.contains(&E::Cancelled), "{id} was not stopped");
        assert!(has_assistant(&r, id));
    }
}

#[test]
fn ad29_each_chat_has_its_own_card_decision_and_clock() {
    assert_eq!(
        confirm::TIMEOUT,
        Duration::from_secs(600),
        "ten minutes by default"
    );
    let r = rig();
    let script = json!({"steps": [purge(), {"text": "ok"}]});
    let (fx, fy) = (
        FakeModel::from_value(script.clone()),
        FakeModel::from_value(script),
    );
    let urls = HashMap::from([
        ("Cuộc X".to_owned(), fx.url.clone()),
        ("Cuộc Y".to_owned(), fy.url.clone()),
    ]);
    // The clock is the card's timeout: short here, so the test does not wait ten minutes.
    let pool = pool_with(&r, maker(&r, urls, 4))
        .0
        .with_confirm_timeout(Duration::from_millis(2400));
    let x = pool.new_chat("Cuộc X").unwrap();
    let y = pool.new_chat("Cuộc Y").unwrap();
    pool.start_turn(&x, "dọn x", None).unwrap();
    wait("card of x", || !pool.pending_cards().is_empty());
    std::thread::sleep(Duration::from_millis(1200));
    pool.start_turn(&y, "dọn y", None).unwrap();
    wait("two cards", || pool.pending_cards().len() == 2);

    let cards = pool.pending_cards();
    assert_eq!(cards.len(), 2);
    for c in &cards {
        assert_eq!(c.card.id, cards[0].card.id, "one call id in both chats");
        assert!(c.card.summary.contains("Dọn"), "{}", c.card.summary);
    }
    let names: Vec<_> = cards.iter().map(|c| c.chat_name.as_str()).collect();
    assert_eq!(names, ["Cuộc X", "Cuộc Y"]);
    assert_ne!(cards[0].chat, cards[1].chat);

    // X's card times out first and counts as a refusal; Y's card is still there.
    wait("x to time out", || idle(&pool, &x));
    let left = pool.pending_cards();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].chat, y, "y's clock runs on its own");
    let confirms: Vec<_> = events(&r, &x)
        .into_iter()
        .filter_map(|e| match e {
            E::Confirm { state, .. } => Some(state),
            _ => None,
        })
        .collect();
    assert_eq!(confirms, ["asked", "timeout"]);

    // Answering y's card with x's chat id does nothing; with y's it allows only y.
    assert!(!pool.decide(&x, &cards[0].card.id, Decision::Allow { secret: None }));
    assert!(pool.decide(&y, &cards[0].card.id, Decision::Allow { secret: None }));
    wait("y to end", || idle(&pool, &y));
    let confirms: Vec<_> = events(&r, &y)
        .into_iter()
        .filter_map(|e| match e {
            E::Confirm { state, .. } => Some(state),
            _ => None,
        })
        .collect();
    assert_eq!(confirms, ["asked", "approved"]);
}

#[test]
fn ad30_chats_share_the_model_limit_with_each_other_and_with_ai_blocks() {
    let r = rig();
    let fake = slow(500);
    let urls = HashMap::from([("*".to_owned(), fake.url.clone())]);
    let (pool, _) = pool_with(&r, maker(&r, urls, 2));
    let ids: Vec<_> = (0..3)
        .map(|n| pool.new_chat(&format!("C{n}")).unwrap())
        .collect();
    for id in &ids {
        pool.start_turn(id, "chạy", None).unwrap();
    }
    for id in &ids {
        wait("a chat to end", || idle(&pool, id));
        assert!(
            has_assistant(&r, id),
            "the third waited for a slot, it did not fail"
        );
    }
    assert_eq!(
        fake.peak_in_flight(),
        2,
        "never more than max_parallel at once"
    );

    // An `ai` block holds the only slot of a model: the chat waits for it, in the same count.
    let fake = slow(1);
    let urls = HashMap::from([("*".to_owned(), fake.url.clone())]);
    let (pool, _) = pool_with(&r, maker(&r, urls, 1));
    let limits = r.ctx.service::<Limits>("ai.limits").unwrap();
    let held = limits.acquire("fm", 1, || false).unwrap();
    let id = pool.new_chat("chờ").unwrap();
    pool.start_turn(&id, "chạy", None).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        fake.requests().is_empty(),
        "the call waits for the block's slot"
    );
    drop(held);
    wait("the chat to end", || idle(&pool, &id));
    assert_eq!(fake.requests().len(), 1);
}

fn blk(id: &str) -> Value {
    json!({"id": id, "kind": "process",
        "inputs": [{"name": "in", "type": "text"}],
        "outputs": [{"name": "out", "type": "text"}], "config": {}})
}

fn cfg(v: Value) -> C {
    C::SetBlockConfig {
        id: "x".into(),
        config: v,
    }
}

fn workflow(r: &ToolRig) -> PathBuf {
    let dir = r.dir.path().join("workflows/p");
    fs::create_dir_all(&dir).unwrap();
    let wf = json!({"schema_version": 1, "name": "p", "blocks": [blk("x"), blk("y")]});
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
    dir
}

fn notes(r: &ToolRig, id: &str) -> Vec<String> {
    events(r, id)
        .into_iter()
        .filter_map(|e| match e {
            E::SystemNote { text } => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn ad31_a_conflict_tells_both_chats_and_the_loser_on_its_next_turn() {
    let r = rig();
    let dir = workflow(&r);
    let (fa, fb) = (slow(1), slow(1));
    let urls = HashMap::from([
        ("A".to_owned(), fa.url.clone()),
        ("B".to_owned(), fb.url.clone()),
    ]);
    let (pool, hub) = pool_with(&r, maker(&r, urls, 4));
    let (a, b) = (pool.new_chat("A").unwrap(), pool.new_chat("B").unwrap());
    let c = pool.new_chat("C").unwrap();
    pool.flow(&a)
        .unwrap()
        .apply(&dir, cfg(json!({"k": "a1"})))
        .unwrap();
    pool.flow(&b)
        .unwrap()
        .apply(&dir, cfg(json!({"k": "b1"})))
        .unwrap();
    pool.flow(&c)
        .unwrap()
        .apply(&dir, cfg(json!({"k": "c1"})))
        .unwrap();

    assert!(pool.merge(&a, &dir).unwrap().unwrap().conflicts.is_empty());
    assert_eq!(
        pool.merge(&b, &dir).unwrap().unwrap().conflicts.len(),
        1,
        "B comes second and wins"
    );
    for id in [&a, &b] {
        let text = notes(&r, id).join("\n");
        for part in ["`x`", "`k`", "`a1`", "`b1`"] {
            assert!(text.contains(part), "chat {id} lacks {part}: {text}");
        }
    }
    assert_eq!(hub.live(&dir).unwrap().blocks[0].config, json!({"k": "b1"}));
    assert!(pool.take_notices().is_empty(), "no user in this conflict");

    // A's next turn carries one line in the screen context; the turn after it has none.
    pool.start_turn(&a, "tiếp", None).unwrap();
    wait("a", || idle(&pool, &a));
    pool.start_turn(&a, "nữa", None).unwrap();
    wait("a again", || idle(&pool, &a));
    let bodies = agent_rig::bodies(&fa);
    assert_eq!(bodies.len(), 2);
    let line = "đã đổi khối `x`, khóa `k` ở `p` từ `a1` thành `b1`";
    assert!(bodies[0].contains(line), "{}", bodies[0]);
    assert!(bodies[0].contains("Ngữ cảnh màn hình"));
    assert!(
        !bodies[1].contains(line),
        "the line is not part of the history"
    );
    assert!(
        !bodies[1].contains("Xung đột"),
        "a system note is never sent back"
    );

    // Against the user's edit the user wins: C hears it, and the notification bar too.
    hub.edit(&dir, Writer::User, cfg(json!({"k": "u1"})))
        .unwrap();
    let merged = pool.merge(&c, &dir).unwrap().unwrap();
    assert_eq!(merged.conflicts.len(), 1);
    assert_eq!(hub.live(&dir).unwrap().blocks[0].config, json!({"k": "u1"}));
    let text = notes(&r, &c).join("\n");
    assert!(
        text.contains("`k`") && text.contains("`u1`") && text.contains("`c1`"),
        "{text}"
    );
    let bar = pool.take_notices();
    assert_eq!(bar.len(), 1);
    assert_eq!(bar[0].chat, c);
    assert!(
        bar[0].text.contains("`k`") && bar[0].text.contains("`u1`"),
        "{}",
        bar[0].text
    );
    assert!(pool.take_notices().is_empty(), "taken once");
}

#[test]
fn ad41_recover_closes_a_cut_turn_keeps_the_draft_and_merges_nothing() {
    let r = rig();
    let dir = workflow(&r);
    let sessions = Sessions::new(r.dir.path());
    let first = slow(1);
    let (pool, _) = one(&r, &first);
    let (cut, tools, done) = (
        pool.new_chat("cắt").unwrap(),
        pool.new_chat("công cụ").unwrap(),
        pool.new_chat("xong").unwrap(),
    );
    let user = |t: &str| E::User { text: t.into() };
    let call = E::ToolCall {
        id: "c1".into(),
        tool: "get_workflow".into(),
        args: json!({}),
        level: "read".into(),
    };
    let answer = E::Assistant {
        text: "đây".into(),
        tokens_in: 1,
        tokens_out: 1,
        cost: 0.0,
    };
    let log = |id: &str, list: Vec<E>| {
        let log = sessions.open(id).unwrap();
        list.iter().for_each(|e| log.append(e).unwrap());
    };
    log(
        &cut,
        vec![
            user("sửa"),
            E::Assistant {
                text: "đang sửa".into(),
                tokens_in: 1,
                tokens_out: 1,
                cost: 0.0,
            },
            call.clone(),
        ],
    );
    log(
        &tools,
        vec![
            user("xem"),
            call,
            E::ToolResult {
                id: "c1".into(),
                ok: true,
                summary: "{}".into(),
            },
        ],
    );
    log(
        &done,
        vec![
            user("hỏi"),
            answer,
            E::SystemNote {
                text: "đã gộp".into(),
            },
        ],
    );
    pool.flow(&cut)
        .unwrap()
        .apply(&dir, cfg(json!({"k": 1})))
        .unwrap();
    let file = fs::read(dir.join("workflow.json")).unwrap();
    let before_done = events(&r, &done);
    drop(pool);

    // The app opens again: a new pool over the same folders.
    let (pool, hub) = one(&r, &first);
    let mut closed = pool.recover().unwrap();
    closed.sort();
    let mut want = vec![cut.clone(), tools.clone()];
    want.sort();
    assert_eq!(closed, want);
    for id in [&cut, &tools] {
        let last = events(&r, id).pop().unwrap();
        assert_eq!(
            last,
            E::Error {
                text: INTERRUPTED.into()
            },
            "chat {id}"
        );
    }
    assert_eq!(
        events(&r, &done),
        before_done,
        "a finished turn gets no error line"
    );

    let info = |id: &str| {
        pool.list()
            .unwrap()
            .into_iter()
            .find(|c| c.id == id)
            .unwrap()
    };
    assert_eq!(info(&cut).state, ChatState::Idle);
    assert!(info(&cut).has_draft, "the draft is still there");
    assert!(!info(&tools).has_draft);
    assert!(
        sessions
            .open(&cut)
            .unwrap()
            .dir()
            .join("draft.json")
            .is_file()
    );
    assert_eq!(
        fs::read(dir.join("workflow.json")).unwrap(),
        file,
        "nothing was merged"
    );
    assert_eq!(hub.live(&dir).unwrap().revision, 0);

    assert!(
        pool.recover().unwrap().is_empty(),
        "a second recover adds nothing"
    );
    let errors = events(&r, &cut)
        .iter()
        .filter(|e| matches!(e, E::Error { .. }))
        .count();
    assert_eq!(errors, 1);

    // The user merges when they choose.
    assert_eq!(pool.merge(&cut, &dir).unwrap().unwrap().n_changes, 1);
    assert_eq!(hub.live(&dir).unwrap().blocks[0].config, json!({"k": 1}));
}
