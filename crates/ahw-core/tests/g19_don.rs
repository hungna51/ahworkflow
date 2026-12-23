//! G19 batch 3, the core of the order sessions (G19-71 to G19-84): the one send gate, the
//! outbox, intake, the session board and the guard. Teams is faked; nothing is sent.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use ahw_core::claude::guard::{Guard, check_order};
use ahw_core::donai::board::{Board, Slot, State};
use ahw_core::donai::intake::{Incoming, IntakeConfig, QuickCommand, Route, Seen, route};
use ahw_core::donai::outbox::{Draft, Outbox, Outcome, SendError, Sender, Status};
use ahw_core::donai::{Ask, Permit, Rules, SendKind, Verdict, difficulty, gate, question_policy};
use serde_json::json;

#[derive(Default)]
struct FakeTeams {
    level: Mutex<String>,
    level_fails: Mutex<bool>,
    /// What the next sends answer; empty means success.
    answers: Mutex<Vec<SendError>>,
    sent: Mutex<Vec<Draft>>,
    /// What a read of the thread finds after an unknown result.
    found: Mutex<bool>,
}

impl Sender for FakeTeams {
    fn difficulty(&self, _order: &str) -> Result<String, String> {
        if *self.level_fails.lock().unwrap() {
            return Err("offline".into());
        }
        Ok(self.level.lock().unwrap().clone())
    }

    fn send(&self, _permit: &Permit, draft: &Draft) -> Result<(), SendError> {
        self.sent.lock().unwrap().push(draft.clone());
        match self.answers.lock().unwrap().pop() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    fn was_sent(&self, _draft: &Draft, _since_ms: u64) -> Result<bool, String> {
        Ok(*self.found.lock().unwrap())
    }
}

impl FakeTeams {
    fn at(level: &str) -> Self {
        let t = FakeTeams::default();
        *t.level.lock().unwrap() = level.into();
        t
    }
    fn count(&self) -> usize {
        self.sent.lock().unwrap().len()
    }
}

fn draft(kind: SendKind, text: &str) -> Draft {
    Draft {
        order: "7".into(),
        kind,
        text: text.into(),
        tags: vec!["Người kiểm".into()],
        files: vec![],
        columns: BTreeMap::new(),
    }
}

#[test]
fn g19_71_the_difficulty_is_read_strictly() {
    for (text, level) in [("1", 1), (" 2 ", 2), ("3", 3), ("4", 4), ("5", 5)] {
        assert_eq!(difficulty(text), level, "{text}");
    }
    // Empty or anything else is treated as the strictest.
    for text in ["", "0", "6", "1.5", "dễ", "11", "-1"] {
        assert_eq!(difficulty(text), 5, "{text:?}");
    }
}

#[test]
fn g19_72_the_gate_follows_the_table_and_the_switch() {
    use SendKind::{Check, Submit};
    use Verdict::{Approve, Send};
    let r = Rules::default();
    for (level, check, submit) in [
        (1, Send, Send),
        (2, Send, Approve),
        (3, Send, Approve),
        (4, Approve, Approve),
        (5, Approve, Approve),
    ] {
        assert_eq!(gate(Check, level, true, &r), check, "check {level}");
        assert_eq!(gate(Submit, level, true, &r), submit, "submit {level}");
        assert_eq!(gate(Check, level, false, &r), Approve);
        assert_eq!(gate(Submit, level, false, &r), Approve);
    }
    // A number outside 1..=5 is the strictest level.
    assert_eq!(gate(Check, 0, true, &r), Approve);
    assert_eq!(gate(Check, 9, true, &r), Approve);
    assert_eq!(question_policy(1, &r), Ask::Decide);
    for level in [2, 3, 4, 5, 0] {
        assert_eq!(question_policy(level, &r), Ask::Po, "{level}");
    }
}

#[test]
fn g19_73_one_send_and_never_a_second_of_the_same() {
    let dir = tempfile::tempdir().unwrap();
    let teams = FakeTeams::at("1");
    let out = Outbox::open(dir.path()).unwrap();
    let d = draft(SendKind::Check, "gửi check");
    assert_eq!(
        out.submit(&d, &teams, true, &Rules::default(), 100)
            .unwrap(),
        Outcome::Sent
    );
    assert_eq!(
        out.submit(&d, &teams, true, &Rules::default(), 200)
            .unwrap(),
        Outcome::AlreadySent
    );
    // Also after the app was closed and opened.
    let again = Outbox::open(dir.path()).unwrap();
    assert_eq!(
        again
            .submit(&d, &teams, true, &Rules::default(), 300)
            .unwrap(),
        Outcome::AlreadySent
    );
    assert_eq!(teams.count(), 1);
    let records = again.records();
    assert_eq!(records.len(), 1);
    assert_eq!(
        (records[0].status.clone(), records[0].auto),
        (Status::Sent, true)
    );
    // Another text is another send.
    again
        .submit(
            &draft(SendKind::Check, "bản sửa"),
            &teams,
            true,
            &Rules::default(),
            400,
        )
        .unwrap();
    assert_eq!(teams.count(), 2);
}

#[test]
fn g19_74_what_needs_approval_waits_and_is_sent_once() {
    let dir = tempfile::tempdir().unwrap();
    let teams = FakeTeams::at("2");
    let out = Outbox::open(dir.path()).unwrap();
    let rules = Rules::default();
    let d = draft(SendKind::Submit, "nộp");
    let Outcome::Waiting(id) = out.submit(&d, &teams, true, &rules, 100).unwrap() else {
        panic!("should wait");
    };
    assert_eq!(teams.count(), 0);
    // Asked again, it is the same waiting card.
    assert_eq!(
        out.submit(&d, &teams, true, &rules, 101).unwrap(),
        Outcome::Waiting(id.clone())
    );
    // The card does not expire, not even across a restart.
    let again = Outbox::open(dir.path()).unwrap();
    assert_eq!(again.records()[0].status, Status::Waiting);
    assert_eq!(
        again.approve(&id, &teams, 999_999_999).unwrap(),
        Outcome::Sent
    );
    assert_eq!(
        again.approve(&id, &teams, 1_000_000_000).unwrap(),
        Outcome::AlreadySent
    );
    assert_eq!(teams.count(), 1);
    assert!(!again.records()[0].auto);
}

#[test]
fn g19_75_with_the_switch_off_nothing_goes_without_a_person() {
    let dir = tempfile::tempdir().unwrap();
    let teams = FakeTeams::at("1");
    let out = Outbox::open(dir.path()).unwrap();
    let Outcome::Waiting(id) = out
        .submit(
            &draft(SendKind::Check, "a"),
            &teams,
            false,
            &Rules::default(),
            1,
        )
        .unwrap()
    else {
        panic!("should wait");
    };
    out.reject(&id).unwrap();
    assert_eq!(out.records()[0].status, Status::Rejected);
    assert!(out.approve(&id, &teams, 2).is_err());
    assert_eq!(teams.count(), 0);
}

#[test]
fn g19_76_an_unreadable_difficulty_waits_for_approval() {
    let dir = tempfile::tempdir().unwrap();
    let teams = FakeTeams::at("1");
    *teams.level_fails.lock().unwrap() = true;
    let out = Outbox::open(dir.path()).unwrap();
    let got = out
        .submit(
            &draft(SendKind::Check, "a"),
            &teams,
            true,
            &Rules::default(),
            1,
        )
        .unwrap();
    assert!(matches!(got, Outcome::Waiting(_)), "{got:?}");
    assert_eq!(teams.count(), 0);
}

#[test]
fn g19_77_an_unknown_result_is_checked_and_never_resent_on_its_own() {
    let rules = Rules::default();
    let d = draft(SendKind::Check, "a");
    for found in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let teams = FakeTeams::at("1");
        teams
            .answers
            .lock()
            .unwrap()
            .push(SendError::Unknown("timeout".into()));
        *teams.found.lock().unwrap() = found;
        let out = Outbox::open(dir.path()).unwrap();
        let first = out.submit(&d, &teams, true, &rules, 1).unwrap();
        if found {
            // The thread has it: it was sent.
            assert_eq!(first, Outcome::Sent);
        } else {
            let Outcome::Unknown(id) = first else {
                panic!("unknown: {first:?}");
            };
            // Asking again does not send: a person decides.
            assert_eq!(
                out.submit(&d, &teams, true, &rules, 2).unwrap(),
                Outcome::Unknown(id.clone())
            );
            assert_eq!(teams.count(), 1);
            assert_eq!(out.approve(&id, &teams, 3).unwrap(), Outcome::Sent);
            assert_eq!(teams.count(), 2);
        }
    }
    // A refusal is final for that try and may be tried again.
    let dir = tempfile::tempdir().unwrap();
    let teams = FakeTeams::at("1");
    teams
        .answers
        .lock()
        .unwrap()
        .push(SendError::Refused("403".into()));
    let out = Outbox::open(dir.path()).unwrap();
    assert!(matches!(
        out.submit(&d, &teams, true, &rules, 1).unwrap(),
        Outcome::Failed(_)
    ));
    assert_eq!(
        out.submit(&d, &teams, true, &rules, 2).unwrap(),
        Outcome::Sent
    );
}

#[test]
fn g19_78_a_send_cut_off_by_closing_the_app_is_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let teams = FakeTeams::at("1");
    let d = draft(SendKind::Check, "a");
    {
        let out = Outbox::open(dir.path()).unwrap();
        out.submit(&d, &teams, true, &Rules::default(), 1).unwrap();
    }
    // As if the app closed while the send was going on.
    let file = dir.path().join("outbox.json");
    let text = std::fs::read_to_string(&file)
        .unwrap()
        .replace("\"sent\"", "\"sending\"");
    std::fs::write(&file, text).unwrap();
    let out = Outbox::open(dir.path()).unwrap();
    assert_eq!(out.records()[0].status, Status::Unknown);
    assert!(matches!(
        out.submit(&d, &teams, true, &Rules::default(), 2).unwrap(),
        Outcome::Unknown(_)
    ));
    assert_eq!(teams.count(), 1);
}

fn config() -> IntakeConfig {
    IntakeConfig {
        on_since_ms: Some(1000),
        ai_name: "AI OFT".into(),
        allowed_ids: vec!["po".into()],
        commands: QuickCommand::defaults(),
    }
}

fn msg(sender: &str, mentions: &[&str], text: &str) -> Incoming {
    Incoming {
        id: format!("{sender}-{text}"),
        order: Some("7".into()),
        sender_id: sender.into(),
        sender: sender.into(),
        mentions: mentions.iter().map(|s| (*s).to_owned()).collect(),
        text: text.into(),
        at_ms: 2000,
    }
}

#[test]
fn g19_79_only_a_tag_from_an_allowed_person_after_switching_on_wakes_the_ai() {
    let c = config();
    let tag = &["AI OFT"];
    assert_eq!(route(&msg("po", &[], "/lamdon"), &c, false), Route::Ignore);
    assert_eq!(
        route(&msg("po", &["Ai khác"], "làm đi"), &c, false),
        Route::Ignore
    );
    assert_eq!(
        route(&msg("la", tag, "/lamdon"), &c, false),
        Route::Stranger {
            sender: "la".into(),
            order: Some("7".into())
        }
    );
    let mut old = msg("po", tag, "/lamdon");
    old.at_ms = 999;
    assert_eq!(route(&old, &c, false), Route::Ignore);
    let off = IntakeConfig {
        on_since_ms: None,
        ..config()
    };
    assert_eq!(
        route(&msg("po", tag, "/lamdon"), &off, false),
        Route::Ignore
    );
    // The AI's own messages never wake it.
    let mut own = msg("po", tag, "/lamdon");
    own.sender = "AI OFT".into();
    assert_eq!(route(&own, &c, false), Route::Ignore);
}

#[test]
fn g19_80_quick_commands_and_plain_tags_go_to_the_right_place() {
    let c = config();
    let tag = &["AI OFT"];
    let start = route(&msg("po", tag, "@AI OFT /lamdon"), &c, false);
    assert!(
        matches!(&start, Route::Start { order, .. } if order == "7"),
        "{start:?}"
    );
    let fix = route(&msg("po", tag, "/sua đổi lỗ thành 12"), &c, true);
    match &fix {
        Route::ToSession { order, prompt } => {
            assert_eq!(order, "7");
            assert!(prompt.contains("đổi lỗ thành 12"));
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        route(&msg("po", tag, "/nop"), &c, true),
        Route::ToSession { .. }
    ));
    assert_eq!(
        route(&msg("po", tag, "/dung"), &c, true),
        Route::Stop { order: "7".into() }
    );
    // No command, or one that is not in the table or is off.
    assert!(matches!(
        route(&msg("po", tag, "xem giúp"), &c, true),
        Route::ToSession { .. }
    ));
    assert!(matches!(
        route(&msg("po", tag, "xem giúp"), &c, false),
        Route::Coordinator { .. }
    ));
    assert!(matches!(
        route(&msg("po", tag, "/la"), &c, false),
        Route::Coordinator { .. }
    ));
    let mut off = config();
    off.commands.iter_mut().for_each(|c| c.on = false);
    assert!(matches!(
        route(&msg("po", tag, "/lamdon"), &off, false),
        Route::Coordinator { .. }
    ));
    // A message without an order goes to the coordinator.
    let mut loose = msg("po", tag, "/lamdon");
    loose.order = None;
    assert!(matches!(
        route(&loose, &c, false),
        Route::Coordinator { .. }
    ));
}

#[test]
fn g19_81_each_message_is_handled_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("seen.json");
    let seen = Seen::open(&path).unwrap();
    assert!(seen.first("m1").unwrap());
    assert!(!seen.first("m1").unwrap());
    assert!(!Seen::open(&path).unwrap().first("m1").unwrap());
}

#[test]
fn g19_82_five_sessions_run_and_the_rest_wait_in_line() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("board.json");
    let board = Board::open(&path).unwrap();
    for n in 1..=5 {
        assert_eq!(board.start(&n.to_string()).unwrap(), Slot::Run);
    }
    assert_eq!(board.start("6").unwrap(), Slot::Queued);
    assert_eq!(board.next(), None);
    // A session that waits for an answer frees its place.
    board.set("1", State::Waiting).unwrap();
    assert_eq!(board.next(), Some("6".into()));
    // Closing the app puts the running ones back in line.
    let again = Board::open(&path).unwrap();
    assert_eq!(again.state("2"), Some(State::Queued));
    assert_eq!(again.state("1"), Some(State::Waiting));
}

#[test]
fn g19_83_a_fourth_round_of_fixes_stops_and_reports() {
    let dir = tempfile::tempdir().unwrap();
    let board = Board::open(&dir.path().join("board.json")).unwrap();
    board.start("1").unwrap();
    for _ in 0..3 {
        assert!(board.fix_round("1").unwrap());
    }
    assert!(!board.fix_round("1").unwrap());
    assert_eq!(board.state("1"), Some(State::Stopped));
}

#[test]
fn g19_84_an_order_session_cannot_send_around_the_gate() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("AHWorkflow");
    let work = dir.path().join("don");
    let dirs = vec![work.clone()];
    let g = |tool: &str, input: serde_json::Value| check_order(tool, &input, &work, &dirs, &data);
    for command in [
        "teams-plugin.exe tool gui-tin",
        "echo {} | C:\\x\\teams-plugin tool sua-don",
        "curl https://graph.microsoft.com/v1.0/me",
        "curl -X POST https://example.invalid -d x",
        "Invoke-RestMethod -Method Post -Uri https://example.invalid",
        "Send-MailMessage -To a@example.invalid",
        "python -c \"import requests; requests.post('https://example.invalid')\"",
    ] {
        for tool in ["Bash", "PowerShell"] {
            assert!(
                matches!(g(tool, json!({"command": command})), Guard::Deny(_)),
                "{command}"
            );
        }
    }
    assert!(matches!(
        g("mcp__teams__send_message", json!({})),
        Guard::Deny(_)
    ));
    assert!(matches!(g("mcp__mail__reply", json!({})), Guard::Deny(_)));
    // The ordinary work of an order stays as it was.
    assert_eq!(g("Bash", json!({"command": "python ve.py"})), Guard::Pass);
    assert_eq!(
        g("Read", json!({"file_path": work.join("ban-ve.pdf")})),
        Guard::Pass
    );
    assert_eq!(g("mcp__cad__draw_line", json!({})), Guard::Pass);
    assert!(matches!(
        g(
            "Read",
            json!({"file_path": Path::new(&dir.path().join("khac.txt"))})
        ),
        Guard::Ask(_)
    ));
}
