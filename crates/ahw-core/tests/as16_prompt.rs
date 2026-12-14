//! G5d1 D3: the system prompt, skills and screen context (AS-16).

use std::fs;
use std::sync::atomic::AtomicBool;

use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::prompt::ScreenContext;
use serde_json::json;

#[path = "support/agent_rig.rs"]
mod agent_rig;
#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/tool_rig.rs"]
mod tool_rig;
use agent_rig::{bodies, chat};
use fake_model::FakeModel;
use tool_rig::rig;

static NO: AtomicBool = AtomicBool::new(false);

fn skill(r: &tool_rig::ToolRig, name: &str, text: &str) {
    let dir = r.dir.path().join("assistant/skills").join(name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("SKILL.md"), text).unwrap();
}

fn say(skills: &[&str], language: &str) -> AssistantSettings {
    AssistantSettings {
        skills: skills.iter().map(|s| (*s).to_owned()).collect(),
        language: language.into(),
        ..Default::default()
    }
}

#[test]
fn as16_prompt_has_base_enabled_skills_and_language_and_rereads_skills() {
    let r = rig();
    skill(&r, "alpha", "ALPHA-ONE");
    skill(&r, "beta", "BETA-TEXT");
    let fake = FakeModel::from_value(json!({"steps": [{"text": "a"}]}));
    let c = chat(&r, &fake, 100_000, say(&["alpha"], "vi"));
    c.agent.run_turn("one", None, &NO).unwrap();
    skill(&r, "alpha", "ALPHA-TWO");
    c.agent.run_turn("two", None, &NO).unwrap();
    let b = bodies(&fake);
    assert!(
        b[0].contains("AHWorkflow") && b[0].contains("tiếng Việt") && b[0].contains("ALPHA-ONE")
    );
    assert!(!b[0].contains("BETA-TEXT"), "only enabled skills");
    assert!(
        b[1].contains("ALPHA-TWO") && !b[1].contains("ALPHA-ONE"),
        "read again each turn"
    );

    let user_lang = FakeModel::from_value(json!({"steps": [{"text": "a"}]}));
    chat(&r, &user_lang, 100_000, say(&[], "user"))
        .agent
        .run_turn("x", None, &NO)
        .unwrap();
    assert!(bodies(&user_lang)[0].contains("ngôn ngữ người dùng"));
}

#[test]
fn as16_bad_skills_are_errors_that_name_the_skill_and_nothing_is_sent() {
    let r = rig();
    skill(&r, "big", &"x".repeat(21 * 1024));
    for name in ["missing", "big", "../evil", "a/b"] {
        let fake = FakeModel::from_value(json!({"steps": [{"text": "a"}]}));
        let c = chat(&r, &fake, 100_000, say(&[name], "vi"));
        let err = c.agent.run_turn("hi", None, &NO).unwrap_err().to_string();
        assert!(err.contains(name), "{name}: {err}");
        assert!(fake.requests().is_empty(), "{name}");
    }
}

#[test]
fn as16_screen_context_is_its_own_message_each_turn_and_not_in_the_history() {
    let r = rig();
    let fake = FakeModel::from_value(json!({"steps": [{"text": "a"}]}));
    let c = chat(&r, &fake, 100_000, AssistantSettings::default());
    let screen = |sel: &str| ScreenContext {
        workflow: "wf-open".into(),
        selected: sel.into(),
        failing: (0..12).map(|n| format!("bad{n}")).collect(),
    };
    c.agent
        .run_turn("one", Some(&screen("SEL-ONE")), &NO)
        .unwrap();
    c.agent
        .run_turn("two", Some(&screen("SEL-TWO")), &NO)
        .unwrap();
    let b = bodies(&fake);
    assert!(b[0].contains("wf-open") && b[0].contains("SEL-ONE") && b[0].contains("bad9"));
    assert!(!b[0].contains("bad10"), "at most 10 failing blocks");
    assert!(
        b[1].contains("SEL-TWO") && !b[1].contains("SEL-ONE"),
        "an old context is not sent again"
    );
    assert!(b[1].contains("one"), "the earlier messages are");

    let history = c.log.history().unwrap();
    assert!(!format!("{history:?}").contains("SEL-"));
    assert_eq!(c.kinds().iter().filter(|k| *k == "context").count(), 2);
}
