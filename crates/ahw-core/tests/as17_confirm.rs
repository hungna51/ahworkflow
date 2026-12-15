//! G5d1 D4: the confirmation card (AS-17 to AS-20).

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ahw_core::assistant::agent::{Agent, AgentError};
use ahw_core::assistant::confirm::{Confirmer, Decision};
use ahw_core::assistant::session::SessionEvent as E;
use ahw_core::assistant::{AssistantSettings, Redactor};
use serde_json::json;

#[path = "support/agent_rig.rs"]
mod agent_rig;
#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/tool_rig.rs"]
mod tool_rig;
use agent_rig::{Chat, bodies, chat_with};
use fake_model::FakeModel;
use tool_rig::rig;

static NO: AtomicBool = AtomicBool::new(false);

fn purge(days: u64) -> serde_json::Value {
    json!({"tool": {"name": "purge", "input": {"days": days}}})
}

fn with_confirmer(c: Chat, confirmer: &Arc<Confirmer>) -> Chat {
    let Chat { agent, log } = c;
    Chat {
        agent: agent.with_confirmer(Arc::clone(confirmer)),
        log,
    }
}

fn start(r: &tool_rig::ToolRig, fake: &FakeModel, confirmer: &Arc<Confirmer>) -> Arc<Chat> {
    let c = chat_with(
        r,
        fake,
        100_000,
        AssistantSettings::default(),
        Arc::default(),
    );
    Arc::new(with_confirmer(c, confirmer))
}

/// Answers every card as it appears, after `delay`, with `decision`; records the cards.
fn answer_cards(
    confirmer: &Arc<Confirmer>,
    decision: Decision,
    delay: Duration,
) -> Arc<Mutex<Vec<String>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (c, s) = (Arc::clone(confirmer), Arc::clone(&seen));
    std::thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end {
            for card in c.pending() {
                s.lock().unwrap().push(card.summary.clone());
                std::thread::sleep(delay);
                c.decide(&card.id, decision.clone());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    seen
}

#[test]
fn as17_an_asking_tool_waits_for_the_user_and_the_log_has_both_confirms() {
    let r = rig();
    r.old_job("j1");
    let fake = FakeModel::from_value(json!({"steps": [purge(7), {"text": "đã dọn"}]}));
    let confirmer = Arc::new(Confirmer::default());
    let c = start(&r, &fake, &confirmer);
    let worker = {
        let c = Arc::clone(&c);
        std::thread::spawn(move || c.agent.run_turn("dọn dữ liệu cũ hơn 7 ngày", None, &NO))
    };
    // The loop is stopped at the card: nothing has run.
    let until = Instant::now() + Duration::from_secs(5);
    while confirmer.pending().is_empty() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    let card = confirmer.pending().remove(0);
    assert_eq!(card.tool, "purge");
    assert!(
        card.summary.contains("1 job") && card.summary.contains('7'),
        "{}",
        card.summary
    );
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        r.removed.0.lock().unwrap().is_empty(),
        "not run before the answer"
    );
    assert!(!worker.is_finished());
    assert!(confirmer.decide(&card.id, Decision::Allow { secret: None }));
    worker.join().unwrap().unwrap();
    assert!(confirmer.pending().is_empty());
    assert!(!r.removed.0.lock().unwrap().is_empty());
    assert_eq!(
        c.kinds(),
        [
            "user",
            "tool_call",
            "confirm",
            "confirm",
            "tool_result",
            "assistant"
        ]
    );
    let states: Vec<String> = c
        .events()
        .into_iter()
        .filter_map(|e| match e {
            E::Confirm { state, .. } => Some(state),
            _ => None,
        })
        .collect();
    assert_eq!(states, ["asked", "approved"]);
}

#[test]
fn as18_denied_or_timed_out_means_not_run_and_the_model_is_told() {
    let r = rig();
    r.old_job("j1");
    let fake = FakeModel::from_value(json!({"steps": [purge(7), {"text": "được rồi"}]}));
    let confirmer = Arc::new(Confirmer::default());
    let c = start(&r, &fake, &confirmer);
    answer_cards(&confirmer, Decision::Deny, Duration::ZERO);
    assert_eq!(c.agent.run_turn("dọn", None, &NO).unwrap().text, "được rồi");
    assert!(r.removed.0.lock().unwrap().is_empty());
    assert!(bodies(&fake)[1].contains("không được phép"));
    assert!(c.kinds().contains(&"confirm".to_owned()));

    // No answer: half a second, then the same as a refusal.
    let r = rig();
    r.old_job("j1");
    let fake = FakeModel::from_value(json!({"steps": [purge(7), {"text": "thôi"}]}));
    let slow = Arc::new(Confirmer::with_timeout(Duration::from_millis(500)));
    let c = start(&r, &fake, &slow);
    let started = Instant::now();
    c.agent.run_turn("dọn", None, &NO).unwrap();
    assert!(started.elapsed() < Duration::from_secs(3));
    assert!(r.removed.0.lock().unwrap().is_empty());
    assert!(bodies(&fake)[1].contains("không được phép"));
    assert!(matches!(&c.events()[3], E::Confirm { state, .. } if state == "timeout"));

    // No confirmer at all (a run with no one there): refused, said so.
    let r = rig();
    r.old_job("j1");
    let fake = FakeModel::from_value(json!({"steps": [purge(7), {"text": "ok"}]}));
    let c = chat_with(
        &r,
        &fake,
        100_000,
        AssistantSettings::default(),
        Arc::default(),
    );
    c.agent.run_turn("dọn", None, &NO).unwrap();
    assert!(r.removed.0.lock().unwrap().is_empty());
}

#[test]
fn as19_allowed_runs_once_with_the_args_of_the_card_and_each_call_asks_again() {
    let r = rig();
    r.old_job("j1");
    r.old_job("j2");
    let fake = FakeModel::from_value(json!({"steps": [
        {"tool": {"name": "purge", "input": {"days": 7}}},
        {"tool": {"name": "purge", "input": {"days": 30}}},
        {"text": "xong"}]}));
    let confirmer = Arc::new(Confirmer::default());
    let c = start(&r, &fake, &confirmer);
    let seen = answer_cards(
        &confirmer,
        Decision::Allow { secret: None },
        Duration::from_millis(50),
    );
    c.agent.run_turn("dọn hai lần", None, &NO).unwrap();
    let cards = seen.lock().unwrap().clone();
    assert_eq!(cards.len(), 2, "one card per call: {cards:?}");
    assert!(
        cards[0].contains("7 ngày") && cards[1].contains("30 ngày"),
        "{cards:?}"
    );
    let calls: Vec<_> = c
        .events()
        .into_iter()
        .filter_map(|e| match e {
            E::ToolCall { args, .. } => Some(args),
            _ => None,
        })
        .collect();
    assert_eq!(calls, [json!({"days": 7}), json!({"days": 30})]);
    // The first purge ran once (its two jobs went to the remover once each).
    let removed = r.removed.0.lock().unwrap().clone();
    let mut unique = removed.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(
        removed.len(),
        unique.len(),
        "no path removed twice: {removed:?}"
    );
    let log = std::fs::read_to_string(r.dir.path().join("actions.jsonl")).unwrap();
    assert!(log.contains("\"assistant\"") && log.contains("purge"));
}

#[test]
fn as20_set_key_takes_the_key_from_the_user_and_it_reaches_nothing_else() {
    const KEY: &str = "sk-typed-by-user-9f8e7d";
    let r = rig();
    let fake = FakeModel::from_value(json!({"steps": [
        {"tool": {"name": "set_key", "input": {"model": "m1"}}}, {"text": "đã đặt"}]}));
    let redactor = Arc::new(Redactor::new([KEY]));
    let confirmer = Arc::new(Confirmer::default());
    let c = with_confirmer(
        chat_with(&r, &fake, 100_000, AssistantSettings::default(), redactor),
        &confirmer,
    );
    let Chat { agent, log } = c;
    let agent: Arc<Agent> = Arc::new(agent);
    let worker = {
        let a = Arc::clone(&agent);
        std::thread::spawn(move || a.run_turn("đặt khóa cho m1", None, &NO))
    };
    let until = Instant::now() + Duration::from_secs(5);
    while confirmer.pending().is_empty() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    let card = confirmer.pending().remove(0);
    assert!(card.wants_secret && !card.summary.contains(KEY));
    confirmer.decide(
        &card.id,
        Decision::Allow {
            secret: Some(KEY.into()),
        },
    );
    worker.join().unwrap().unwrap();

    // It went into the store, and into no file or request.
    use ahw_core::secrets::{SecretStore, key_name};
    assert_eq!(r.store.get(&key_name("m1")).unwrap().as_deref(), Some(KEY));
    let set_key = r
        .tools
        .specs()
        .into_iter()
        .find(|t| t.spec.name == "set_key")
        .unwrap();
    assert_eq!(
        set_key.spec.input_schema["properties"]
            .as_object()
            .unwrap()
            .len(),
        1
    );
    for b in bodies(&fake) {
        assert!(!b.contains(KEY));
    }
    let chat_log =
        std::fs::read_to_string(r.dir.path().join("assistant/sessions/s1/events.jsonl")).unwrap();
    let actions = std::fs::read_to_string(r.dir.path().join("actions.jsonl")).unwrap();
    assert!(!chat_log.contains(KEY) && !actions.contains(KEY));
    assert!(actions.contains("set_key") && actions.contains("assistant"));
    drop(log);
}

#[test]
fn as20_without_a_secret_set_key_does_nothing() {
    let r = rig();
    let err = r
        .tools
        .call("set_key", &json!({"model": "m1"}))
        .unwrap_err();
    assert!(err.contains("người dùng"), "{err}");
}

#[test]
fn a_stop_while_waiting_ends_the_turn() {
    let r = rig();
    r.old_job("j1");
    let fake = FakeModel::from_value(json!({"steps": [purge(7), {"text": "x"}]}));
    let confirmer = Arc::new(Confirmer::default());
    let c = start(&r, &fake, &confirmer);
    let cancel = Arc::new(AtomicBool::new(false));
    let (c2, f) = (Arc::clone(&c), Arc::clone(&cancel));
    let worker = std::thread::spawn(move || c2.agent.run_turn("dọn", None, &f));
    std::thread::sleep(Duration::from_millis(400));
    cancel.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(worker.join().unwrap(), Err(AgentError::Cancelled)));
    assert!(confirmer.pending().is_empty());
    assert!(r.removed.0.lock().unwrap().is_empty());
}
