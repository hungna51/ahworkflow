//! G19 batch 1, the core of the assistant panel (G19-01 to G19-06).

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use ahw_core::ai::provider::ImagePart;
use ahw_core::assistant::agent::{Agent, TurnEnd};
use ahw_core::assistant::ask::ASK_USER;
use ahw_core::assistant::confirm::{Confirmer, Decision};
use ahw_core::assistant::session::SessionEvent as E;
use ahw_core::assistant::{AssistantSettings, PANEL_MIN_WIDTH};
use serde_json::{Value, json};

#[path = "support/agent_rig.rs"]
mod agent_rig;
#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/tool_rig.rs"]
mod tool_rig;
use agent_rig::{Chat, bodies, chat};
use fake_model::FakeModel;
use tool_rig::{ToolRig, rig};

static NO: AtomicBool = AtomicBool::new(false);

fn four_questions() -> Value {
    let q = |title: &str, multi: bool| {
        json!({"title": title, "question": format!("{title}?"), "multi": multi,
               "options": [{"label": "A", "description": "first"}, {"label": "B"}]})
    };
    json!({"questions": [q("Where", false), q("On fail", false), q("Check", true), q("Name", false)]})
}

fn ask_step(input: Value) -> Value {
    json!({"tool": {"name": ASK_USER, "input": input}})
}

/// An agent with the question tool on, and its confirmer.
fn asking(r: &ToolRig, fake: &FakeModel) -> (Arc<Chat>, Arc<Confirmer>) {
    let confirmer = Arc::new(Confirmer::default());
    let Chat { agent, log } = chat(r, fake, 100_000, AssistantSettings::default());
    let agent: Agent = agent
        .with_confirmer(Arc::clone(&confirmer))
        .with_questions();
    (Arc::new(Chat { agent, log }), confirmer)
}

fn wait_card(c: &Confirmer) -> ahw_core::assistant::confirm::Card {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(card) = c.pending().into_iter().next() {
            return card;
        }
        assert!(Instant::now() < until, "no card");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn result_of(c: &Chat) -> (bool, String) {
    c.events()
        .into_iter()
        .find_map(|e| match e {
            E::ToolResult { ok, summary, .. } => Some((ok, summary)),
            _ => None,
        })
        .expect("a tool result")
}

#[test]
fn g19_01_the_panel_is_shown_at_420_and_an_old_file_still_reads() {
    let d = AssistantSettings::default();
    assert_eq!(
        (d.panel_open, d.panel_width, PANEL_MIN_WIDTH),
        (true, 420, 320)
    );
    let dir = tempfile::tempdir().unwrap();
    let s = AssistantSettings {
        panel_open: false,
        panel_width: 500,
        ..AssistantSettings::default()
    };
    s.save(dir.path()).unwrap();
    assert_eq!(AssistantSettings::load(dir.path()).unwrap(), s);
    std::fs::write(
        dir.path().join("assistant/settings.json"),
        r#"{"bubble": false, "bubble_pos": [10, 20], "max_steps": 7}"#,
    )
    .unwrap();
    let old = AssistantSettings::load(dir.path()).unwrap();
    assert_eq!(
        (old.bubble, old.max_steps, old.panel_open, old.panel_width),
        (false, 7, true, 420)
    );
}

#[test]
fn g19_02_the_question_tool_is_only_offered_when_switched_on() {
    let r = rig();
    assert!(r.tools.specs().iter().all(|t| t.spec.name != ASK_USER));
    let fake = FakeModel::from_value(json!({"steps": [{"text": "hi"}]}));
    let plain = chat(&r, &fake, 100_000, AssistantSettings::default());
    plain.agent.run_turn("hi", None, &NO).unwrap();
    assert!(!bodies(&fake)[0].contains(ASK_USER));

    let r = rig();
    let fake = FakeModel::from_value(json!({"steps": [{"text": "hi"}]}));
    let (c, _) = asking(&r, &fake);
    c.agent.run_turn("hi", None, &NO).unwrap();
    assert!(bodies(&fake)[0].contains(ASK_USER));
}

#[test]
fn g19_03_the_answers_of_a_four_question_card_go_back_to_the_model() {
    let r = rig();
    let fake =
        FakeModel::from_value(json!({"steps": [ask_step(four_questions()), {"text": "noted"}]}));
    let (c, confirmer) = asking(&r, &fake);
    let worker = {
        let c = Arc::clone(&c);
        std::thread::spawn(move || c.agent.run_turn_report("add a check", None, &NO))
    };
    let card = wait_card(&confirmer);
    assert_eq!(card.tool, ASK_USER);
    assert_eq!(card.args["questions"].as_array().unwrap().len(), 4);
    let answers = vec![
        vec!["A".to_owned()],
        vec!["B".to_owned()],
        vec!["A".to_owned(), "B".to_owned()],
        vec!["my own words".to_owned()],
    ];
    assert!(confirmer.decide(&card.id, Decision::Answer(answers)));
    let report = worker.join().unwrap();
    assert_eq!(report.result.unwrap().text, "noted");
    assert_eq!(report.end, TurnEnd::Normal);
    let (ok, summary) = result_of(&c);
    assert!(ok);
    for part in ["Where", "On fail", "Check", "Name", "A, B", "my own words"] {
        assert!(summary.contains(part), "{part}: {summary}");
    }
    assert!(bodies(&fake)[1].contains("my own words"));
}

#[test]
fn g19_04_a_closed_card_is_a_refusal() {
    let r = rig();
    let fake =
        FakeModel::from_value(json!({"steps": [ask_step(four_questions()), {"text": "ok"}]}));
    let (c, confirmer) = asking(&r, &fake);
    let worker = {
        let c = Arc::clone(&c);
        std::thread::spawn(move || c.agent.run_turn_report("add a check", None, &NO))
    };
    let card = wait_card(&confirmer);
    assert!(confirmer.decide(&card.id, Decision::Deny));
    let report = worker.join().unwrap();
    assert_eq!(report.end, TurnEnd::Refused);
    assert!(!result_of(&c).0);
}

#[test]
fn g19_05_bad_questions_are_told_to_the_model_and_show_no_card() {
    for input in [
        json!({"questions": []}),
        json!({"questions": [{"title": "t", "question": "q", "options": [{"label": "only"}]}]}),
        json!({}),
    ] {
        let r = rig();
        let fake = FakeModel::from_value(json!({"steps": [ask_step(input), {"text": "ok"}]}));
        let (c, confirmer) = asking(&r, &fake);
        c.agent.run_turn("go", None, &NO).unwrap();
        assert!(!result_of(&c).0);
        assert!(confirmer.pending().is_empty());
    }
}

#[test]
fn g19_06_an_image_reaches_the_model_and_stays_in_the_history() {
    let r = rig();
    let fake = FakeModel::from_value(json!({"steps": [{"text": "seen"}, {"text": "again"}]}));
    let Chat { agent, log } = chat(&r, &fake, 100_000, AssistantSettings::default());
    let agent = agent.with_images(vec![ImagePart {
        media_type: "image/png".into(),
        data: "iVBORw0KGgo=".into(),
    }]);
    agent.run_turn("what is this", None, &NO).unwrap();
    assert!(bodies(&fake)[0].contains("data:image/png;base64,iVBORw0KGgo="));
    // The next turn has no new image, but the history still carries the old one.
    let next = chat(&r, &fake, 100_000, AssistantSettings::default());
    next.agent.run_turn("and now", None, &NO).unwrap();
    assert!(bodies(&fake)[1].contains("data:image/png;base64,iVBORw0KGgo="));
    // The log line names a file, not the bytes.
    let text = std::fs::read_to_string(log.dir().join("events.jsonl")).unwrap();
    assert!(!text.contains("iVBORw0KGgo="), "{text}");
}
