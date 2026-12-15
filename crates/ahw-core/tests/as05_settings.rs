//! G5d1 D1: `assistant/settings.json` (AS-05).

use std::fs;

use ahw_core::assistant::{AssistantSettings, Level};

#[test]
fn as05_defaults_when_missing_and_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let d = AssistantSettings::load(dir.path()).unwrap();
    assert_eq!(d, AssistantSettings::default());
    assert_eq!(
        (d.language.as_str(), d.bubble, d.max_steps),
        ("vi", true, 15)
    );
    assert!(d.model.is_none() && d.skills.is_empty() && d.levels.is_empty());

    let s = AssistantSettings {
        model: Some("m1".into()),
        language: "user".into(),
        bubble: false,
        max_steps: 7,
        skills: vec!["review".into()],
        ..d
    };
    s.save(dir.path()).unwrap();
    assert!(dir.path().join("assistant/settings.json").is_file());
    assert!(!dir.path().join("assistant/settings.json.tmp").exists());
    assert_eq!(AssistantSettings::load(dir.path()).unwrap(), s);
}

#[test]
fn as05_levels_change_but_always_ask_tools_cannot_be_lowered() {
    let dir = tempfile::tempdir().unwrap();
    AssistantSettings::set_level(dir.path(), "run", Level::Ask).unwrap();
    AssistantSettings::set_level(dir.path(), "add_block", Level::Direct).unwrap();
    let s = AssistantSettings::load(dir.path()).unwrap();
    assert_eq!(s.levels["run"], Level::Ask);
    assert_eq!(s.levels["add_block"], Level::Direct);

    let path = dir.path().join("assistant/settings.json");
    let before = fs::read(&path).unwrap();
    for tool in [
        "purge",
        "delete_workflow",
        "delete_workspace",
        "install_plugin",
        "remove_plugin",
        "set_key",
        "delete_key",
    ] {
        let err = AssistantSettings::set_level(dir.path(), tool, Level::Direct).unwrap_err();
        assert!(err.to_string().contains(tool), "{err}");
        assert_eq!(
            fs::read(&path).unwrap(),
            before,
            "file unchanged for {tool}"
        );
    }
    // Keeping an always-ask tool at Ask is fine.
    AssistantSettings::set_level(dir.path(), "purge", Level::Ask).unwrap();
}
