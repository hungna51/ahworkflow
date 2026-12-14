//! G5d1 D1: the chat log (AS-01, AS-02, AS-03).
//! See `docs/specs/G5-khung-plugin-tro-ly/g5d1-tests.md`.

use std::fs;

use ahw_core::ai::provider::{Message, ToolCall};
use ahw_core::assistant::session::{SessionEvent as E, SessionLog, Sessions, replay};
use serde_json::json;

fn call(id: &str) -> E {
    E::ToolCall {
        id: id.into(),
        tool: "pause_block".into(),
        args: json!({"block": "b"}),
        level: "direct".into(),
    }
}

fn result(id: &str) -> E {
    E::ToolResult {
        id: id.into(),
        ok: true,
        summary: "paused".into(),
    }
}

fn reply(text: &str) -> E {
    E::Assistant {
        text: text.into(),
        tokens_in: 10,
        tokens_out: 2,
        cost: 0.5,
    }
}

fn user(text: &str) -> E {
    E::User { text: text.into() }
}

#[test]
fn as01_one_line_per_event_append_only_and_replay_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let log = SessionLog::open(dir.path().join("s1")).unwrap();
    for e in [user("pause b"), call("t1"), result("t1"), reply("done")] {
        log.append(&e).unwrap();
    }
    let file = fs::read_to_string(dir.path().join("s1/events.jsonl")).unwrap();
    assert_eq!(file.lines().count(), 4);
    let first = file.lines().next().unwrap().to_owned();
    log.append(&E::Error { text: "x".into() }).unwrap();
    let file = fs::read_to_string(dir.path().join("s1/events.jsonl")).unwrap();
    assert_eq!(file.lines().count(), 5);
    assert_eq!(
        file.lines().next().unwrap(),
        first,
        "earlier lines never change"
    );

    let events: Vec<E> = log.events().unwrap().into_iter().map(|l| l.event).collect();
    assert_eq!(
        replay(&events),
        vec![
            Message::User("pause b".into()),
            Message::Assistant {
                text: String::new(),
                tool_calls: vec![ToolCall {
                    id: "t1".into(),
                    name: "pause_block".into(),
                    input: json!({"block": "b"}),
                }],
            },
            Message::Tool {
                id: "t1".into(),
                content: "paused".into(),
            },
            Message::Assistant {
                text: "done".into(),
                tool_calls: vec![],
            },
        ]
    );
}

#[test]
fn as01_unreadable_or_broken_file_is_a_clear_error() {
    let dir = tempfile::tempdir().unwrap();
    let log = SessionLog::open(dir.path().join("s1")).unwrap();
    log.append(&user("hi")).unwrap();
    let path = dir.path().join("s1/events.jsonl");
    fs::write(
        &path,
        "{\"time_ms\":1,\"kind\":\"user\",\"text\":\"hi\"}\nnot json\n",
    )
    .unwrap();
    let err = log.events().unwrap_err().to_string();
    assert!(err.contains("events.jsonl") && err.contains('2'), "{err}");
    // A directory where the file should be: an I/O error, not a panic.
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(log.events().is_err());
}

#[test]
fn as02_reopening_gives_the_same_history_and_context_is_not_resent() {
    let dir = tempfile::tempdir().unwrap();
    let before = {
        let log = SessionLog::open(dir.path().join("s1")).unwrap();
        log.append(&user("hello")).unwrap();
        log.append(&E::Context {
            workflow: "a".into(),
            selected: "b".into(),
            failing: vec!["c".into()],
        })
        .unwrap();
        log.append(&reply("hi")).unwrap();
        log.history().unwrap()
    };
    let again = SessionLog::open(dir.path().join("s1"))
        .unwrap()
        .history()
        .unwrap();
    assert_eq!(before, again);
    assert_eq!(
        before,
        vec![
            Message::User("hello".into()),
            Message::Assistant {
                text: "hi".into(),
                tool_calls: vec![]
            }
        ]
    );
}

#[test]
fn as03_list_newest_first_with_title_new_chat_and_continue() {
    let dir = tempfile::tempdir().unwrap();
    let sessions = Sessions::new(dir.path());
    assert!(sessions.list().unwrap().is_empty());

    let first = sessions.create().unwrap();
    let long = "x".repeat(100);
    first.append(&user(&long)).unwrap();
    let second = sessions.create().unwrap();
    second.append(&user("second chat")).unwrap();
    assert_ne!(first.id(), second.id());

    let list = sessions.list().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].id, second.id());
    assert_eq!(list[0].title, "second chat");
    assert_eq!(list[1].title.chars().count(), 60);
    assert!(list[0].time_ms >= list[1].time_ms && list[1].time_ms > 0);
    assert!(
        dir.path()
            .join("assistant/sessions")
            .join(second.id())
            .is_dir()
    );

    // Open the old one and carry on: the new line lands in that chat only.
    let reopened = sessions.open(first.id()).unwrap();
    reopened.append(&reply("still here")).unwrap();
    assert_eq!(first.events().unwrap().len(), 2);
    assert_eq!(second.events().unwrap().len(), 1);

    assert!(sessions.open("../evil").is_err());
    assert!(sessions.open("missing").is_err());
}
