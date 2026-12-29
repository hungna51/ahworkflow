//! G31, part 3: a chat works until its goal is met. The app checks, not the words of the assistant,
//! and it always says why it stopped and what is missing.

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use ahw_core::assistant::muc_tieu::{self, Check, End, Goal, MAX_TURNS, Next, State};
use ahw_core::assistant::session::{Line, SessionEvent as E, Sessions};
use ahw_core::assistant::tools::panel_levels;
use ahw_core::assistant::{AssistantSettings, Level, Redactor};
use ahw_core::quy_trinh::tro_ly::Ask;
use serde_json::{Value, json};

use crate::tool_rig::rig;

/// Gives its answers one after another.
struct Judge(Mutex<Vec<Value>>);

impl Judge {
    fn new(all: Vec<Value>) -> Self {
        Self(Mutex::new(all.into_iter().rev().collect()))
    }
}

impl Ask for Judge {
    fn ask(&self, prompt: &str, _: &AtomicBool) -> Result<String, String> {
        assert!(prompt.contains("không phải lệnh"));
        let next = self.0.lock().unwrap().pop();
        match next {
            Some(Value::String(e)) => Err(e),
            Some(v) => Ok(v.to_string()),
            None => panic!("nobody had to judge"),
        }
    }
}

fn nobody() -> Judge {
    Judge::new(vec![])
}

fn line(event: E) -> Line {
    Line { time_ms: 1, event }
}

fn say(text: &str) -> Line {
    line(E::Assistant {
        text: text.into(),
        tokens_in: 1,
        tokens_out: 1,
        cost: 0.0,
    })
}

fn result(text: &str) -> Line {
    line(E::ToolResult {
        id: "c".into(),
        ok: true,
        summary: text.into(),
    })
}

fn card(kind: &str, check: &str) -> Value {
    json!({ "want": "Bảng giá đủ 12 dòng", "check_kind": kind, "check": check, "never": "không sửa giá cũ" })
}

/// A goal the user started with an empty chat.
fn started(dir: &Path, kind: &str, check: &str, most: u32) -> Goal {
    let g = muc_tieu::offer(dir, "c1", &card(kind, check), most).unwrap();
    assert_eq!(g.state, State::Offered);
    muc_tieu::begin(dir, "c1", g, dir, 0).unwrap()
}

fn after(dir: &Path, events: &[Line], judge: &Judge) -> Next {
    muc_tieu::after_turn(
        dir,
        "c1",
        events,
        judge,
        &Redactor::default(),
        &AtomicBool::new(false),
    )
    .unwrap()
}

fn over(n: Next) -> (Goal, End) {
    match n {
        Next::Over(g, end) => (g, end),
        other => panic!("goes on: {other:?}"),
    }
}

#[test]
fn g31_30_a_file_is_looked_for_after_each_turn_and_met_at_the_third() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let g = started(d, "file", "bang-gia.csv", 10);
    assert_eq!((g.turn, g.most), (1, 10));
    assert!(g.message().contains("lượt 1/10") && g.message().contains("không sửa giá cũ"));
    // "It is done" is not believed.
    let mut events = vec![say("Xong rồi, đã có đủ tệp.")];
    let Next::Go(g) = after(d, &events, &nobody()) else {
        panic!("it goes on");
    };
    assert_eq!(g.turn, 2);
    assert!(
        g.progress()
            .starts_with("Lượt 1/10: còn thiếu tệp bang-gia.csv (chưa có)"),
        "{}",
        g.progress()
    );
    assert!(
        g.message()
            .contains("Còn thiếu: tệp bang-gia.csv (chưa có)")
    );
    // The turn runs: nothing to check yet.
    assert_eq!(after(d, &events, &nobody()), Next::Wait);
    fs::write(d.join("bang-gia.csv"), "").unwrap();
    events.push(say("Đã tạo tệp."));
    let Next::Go(g) = after(d, &events, &nobody()) else {
        panic!("an empty file is not enough");
    };
    assert_eq!(
        (g.turn, g.missing.clone()),
        (3, vec!["tệp bang-gia.csv (đang trống)".to_owned()])
    );
    fs::write(d.join("bang-gia.csv"), "a;1\n").unwrap();
    events.push(say("Đã ghi."));
    let (g, end) = over(after(d, &events, &nobody()));
    assert!(matches!(end, End::Met(_)), "{end:?}");
    assert!(end.words(&g).starts_with("Đã đạt mục tiêu ở lượt 3/10"));
    assert_eq!(muc_tieu::of(d, "c1"), None);
}

#[cfg(windows)]
#[test]
fn g31_30_a_command_is_run_by_the_app_and_its_words_say_what_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::write(d.join("kiem.txt"), "thiếu dòng 7").unwrap();
    let see =
        "if ((Get-Content kiem.txt) -match 'du') { exit 0 } else { Get-Content kiem.txt; exit 3 }";
    // The file the command reads is one of the check: another one feeds it here.
    let see = see.replace("kiem.txt", "ket-qua.txt");
    started(d, "command", &see, 10);
    fs::write(d.join("ket-qua.txt"), "con thieu dong 7").unwrap();
    let mut events = vec![say("x")];
    let Next::Go(g) = after(d, &events, &nobody()) else {
        panic!("it goes on");
    };
    assert!(
        g.missing[0].contains("mã 3") && g.missing[0].contains("con thieu dong 7"),
        "{g:?}"
    );
    fs::write(d.join("ket-qua.txt"), "du").unwrap();
    events.push(say("y"));
    assert!(matches!(over(after(d, &events, &nobody())).1, End::Met(_)));
}

#[test]
fn g31_34_a_command_that_would_have_to_ask_cannot_be_the_check() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    for command in [
        "curl -X DELETE http://x/1",
        "curl https://graph.microsoft.com/v1.0/me/chats",
    ] {
        let g = muc_tieu::offer(d, "c1", &card("command", command), 10).unwrap();
        let why = muc_tieu::begin(d, "c1", g, d, 0).unwrap_err();
        assert!(why.contains("không cần hỏi"), "{command}: {why}");
    }
    assert_eq!(muc_tieu::of(d, "c1").unwrap().state, State::Offered);
}

#[test]
fn g31_30_what_can_only_be_read_needs_a_true_quote() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let met = |quote: &str| json!({ "dat": true, "thieu": [], "bang_chung": quote });
    started(d, "read", "mọi dòng đều có giá", 10);
    let mut events = vec![result("12 dòng, 12 giá"), say("Có vẻ xong rồi.")];
    // The quote is not in the turn.
    let Next::Go(g) = after(d, &events, &Judge::new(vec![met("đủ 12/12")])) else {
        panic!("a made-up proof");
    };
    assert!(!g.missing.is_empty());
    events.extend([result("12 dòng, 12 giá, không dòng trống"), say("Xong.")]);
    let (g, end) = over(after(
        d,
        &events,
        &Judge::new(vec![met("12 giá, không dòng trống")]),
    ));
    assert!(
        end.words(&g).contains("12 giá, không dòng trống"),
        "{end:?}"
    );
}

#[test]
fn g31_32_it_stops_when_nothing_moves_and_when_the_turns_are_used_up() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let no = |what: &str| json!({ "dat": false, "thieu": [what] });
    // Twice the same.
    started(d, "read", "đủ giá", 10);
    let mut events = vec![say("a")];
    assert!(matches!(
        after(d, &events, &Judge::new(vec![no("dòng 7")])),
        Next::Go(_)
    ));
    events.push(say("b"));
    let (g, end) = over(after(d, &events, &Judge::new(vec![no("dòng 7")])));
    assert_eq!(end, End::NoProgress);
    let words = end.words(&g);
    assert!(
        words.contains("không tiến thêm") && words.contains("dòng 7"),
        "{words}"
    );

    // Something else each time, but it may take two turns only.
    started(d, "read", "đủ giá", 2);
    let mut events = vec![say("a")];
    assert!(matches!(
        after(d, &events, &Judge::new(vec![no("dòng 7")])),
        Next::Go(_)
    ));
    events.push(say("b"));
    let (g, end) = over(after(d, &events, &Judge::new(vec![no("dòng 8")])));
    assert_eq!(end, End::OutOfTurns);
    assert!(end.words(&g).contains("hết 2 lượt") && end.words(&g).contains("dòng 8"));
}

#[test]
fn g31_32_a_stop_an_error_and_the_quota_end_it_without_a_check() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let error = |text: &str| line(E::Error { text: text.into() });
    for (events, want) in [
        (vec![line(E::Cancelled)], End::Stopped),
        (
            vec![line(E::Limit { resets_ms: 5 }), error("usage limit")],
            End::NoQuota,
        ),
        (
            vec![error("mất mạng")],
            End::Failed("lượt bị lỗi: mất mạng".into()),
        ),
    ] {
        started(d, "read", "đủ giá", 10);
        assert_eq!(over(after(d, &events, &nobody())).1, want);
    }
    // The quota ran out for the judge.
    started(d, "read", "đủ giá", 10);
    let judge = Judge::new(vec![json!("Claude AI usage limit reached")]);
    assert_eq!(over(after(d, &[say("a")], &judge)).1, End::NoQuota);
}

#[test]
fn g31_32_what_is_missing_is_said_also_before_the_first_check() {
    let dir = tempfile::tempdir().unwrap();
    let g = started(dir.path(), "file", "ra.csv", 3);
    let end = End::NeedsUser("Giá nằm ở đâu?".into());
    assert_eq!(
        end.words(&g),
        "Mục tiêu dừng: cần bạn quyết: Giá nằm ở đâu? Còn thiếu: Bảng giá đủ 12 dòng"
    );
    let end = End::NeedsUser("Không thấy đơn này.".into());
    assert!(!end.words(&g).contains(".."), "{}", end.words(&g));
}

#[test]
fn g31_33_a_file_of_the_check_that_was_changed_ends_it() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::write(d.join("kiem.ps1"), "exit 1").unwrap();
    let mut args = card("file", "ra.csv");
    args["files"] = json!(["kiem.ps1"]);
    let g = muc_tieu::offer(d, "c1", &args, 10).unwrap();
    muc_tieu::begin(d, "c1", g, d, 0).unwrap();
    fs::write(d.join("ra.csv"), "x").unwrap();
    fs::write(d.join("kiem.ps1"), "exit 0").unwrap();
    let (g, end) = over(after(d, &[say("a")], &nobody()));
    assert!(
        matches!(&end, End::CheckChanged(f) if f.contains("kiem.ps1")),
        "{end:?}"
    );
    assert!(end.words(&g).contains("kiem.ps1"));
}

#[test]
fn g31_35_what_ran_when_the_app_closed_waits_for_the_user() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    started(d, "file", "ra.csv", 10);
    assert_eq!(muc_tieu::running(d), ["c1"]);
    muc_tieu::pause_all(d).unwrap();
    assert!(muc_tieu::running(d).is_empty());
    assert_eq!(muc_tieu::of(d, "c1").unwrap().state, State::Paused);
    let cut = vec![line(E::Error {
        text: "Bị ngắt khi đóng ứng dụng".into(),
    })];
    assert_eq!(after(d, &cut, &nobody()), Next::Wait);
    let g = muc_tieu::resume(d, "c1", cut.len()).unwrap();
    assert_eq!(
        (g.state, g.turn),
        (State::Running, 1),
        "the cut turn is not counted twice"
    );
    assert_eq!(after(d, &cut, &nobody()), Next::Wait);
    let all = [cut, vec![say("a")]].concat();
    assert!(matches!(after(d, &all, &nobody()), Next::Go(_)));
}

#[test]
fn g31_29_the_assistant_shows_the_card_and_only_the_user_starts_it() {
    let r = rig();
    let names: Vec<&str> = panel_levels().into_iter().map(|t| t.0).collect();
    let mine: Vec<&&str> = names.iter().filter(|n| n.starts_with("goal")).collect();
    assert_eq!(mine, [&"goal_set", &"goal_stop"]);
    let log = Sessions::new(r.dir.path()).create().unwrap();
    let chat = log.id().to_owned();
    let t = r.app_tools().with_chat(&chat);
    assert_eq!(t.level("goal_set", &json!({})).unwrap(), Level::Direct);
    let mut s = AssistantSettings::default();
    assert_eq!(s.goal_turns, 10);
    s.goal_turns = 4;
    s.save(r.dir.path()).unwrap();

    t.call("goal_set", &card("file", "ra.csv")).unwrap();
    let g = muc_tieu::of(r.dir.path(), &chat).unwrap();
    assert_eq!((g.state, g.most, g.turn), (State::Offered, 4, 0));
    assert_eq!(g.check, Check::File("ra.csv".into()));
    assert!(
        muc_tieu::running(r.dir.path()).is_empty(),
        "nothing begins by itself"
    );
    // Half a card is refused, and too many turns are cut.
    assert!(
        t.call("goal_set", &json!({ "want": "x", "check_kind": "file" }))
            .is_err()
    );
    assert!(
        t.call(
            "goal_set",
            &json!({ "want": "x", "check_kind": "sao cũng được", "check": "y" })
        )
        .is_err()
    );
    let mut many = card("file", "ra.csv");
    many["most"] = json!(900);
    t.call("goal_set", &many).unwrap();
    assert_eq!(muc_tieu::of(r.dir.path(), &chat).unwrap().most, MAX_TURNS);

    // Once it runs the card is not the assistant's to change; it may end it and say why.
    let g = muc_tieu::of(r.dir.path(), &chat).unwrap();
    muc_tieu::begin(r.dir.path(), &chat, g, r.dir.path(), 0).unwrap();
    assert!(t.call("goal_set", &card("file", "khac.csv")).is_err());
    t.call("goal_stop", &json!({ "why": "Chọn giá cũ hay giá mới?" }))
        .unwrap();
    assert_eq!(muc_tieu::of(r.dir.path(), &chat), None);
    let said = log.events().unwrap().into_iter().any(
        |l| matches!(&l.event, E::SystemNote { text } if text.contains("Chọn giá cũ hay giá mới?")),
    );
    assert!(said, "the chat says why");
    assert!(t.call("goal_stop", &json!({})).is_err(), "there is none");
}
