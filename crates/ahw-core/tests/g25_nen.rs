//! G25 batch 3: work goes on behind an answer that is given (spec articles 24, 25, 29).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ahw_core::assistant::inbox::{Inbox, Late};
use ahw_core::assistant::pool::mid_turn;
use ahw_core::assistant::rest::{Job, Rest};
use ahw_core::assistant::session::SessionEvent as E;
use ahw_core::claude::Mode;
use serde_json::{Value, json};

use crate::g19_claude::{FakeCli, Run, done, events, fake, init, is_user, run_on, say};
use crate::tool_rig::{ToolRig, rig};

static NO: AtomicBool = AtomicBool::new(false);

fn tasks(list: &[(&str, &str)]) -> Value {
    let list: Vec<_> = (list.iter())
        .map(|(id, what)| json!({"task_id": id, "task_type": "local_bash", "description": what}))
        .collect();
    json!({"type": "system", "subtype": "background_tasks_changed", "tasks": list})
}

fn over(id: &str, status: &str) -> Value {
    json!({"type": "system", "subtype": "task_notification", "task_id": id, "status": status})
}

fn failed(session: &str, why: &str) -> Value {
    let mut v = done(session, 0.03);
    v["is_error"] = json!(true);
    v["result"] = json!(why);
    v
}

fn send(c: &Chat, text: &str) {
    assert!(c.inbox.put(Late {
        key: 1,
        text: text.into(),
        images: vec![],
        workflow: String::new(),
    }));
}

/// The build ends and Claude Code goes on by itself.
fn build_ends(c: &Chat) {
    for v in [
        over("b1", "completed"),
        tasks(&[]),
        init("s-1"),
        say("build is green"),
        done("s-1", 0.05),
    ] {
        c.cli.push(&v);
    }
}

fn text_of(v: &Value) -> &str {
    v["message"]["content"][0]["text"].as_str().unwrap_or("")
}

fn until(what: &str, ok: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(8);
    while !ok() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

struct Chat {
    cli: Arc<FakeCli>,
    run: Run,
    inbox: Arc<Inbox>,
    rest: Arc<Rest>,
    cancel: Arc<AtomicBool>,
    worker: std::thread::JoinHandle<bool>,
    _rig: ToolRig,
}

/// A chat that answered "started" and left the build running.
fn resting() -> Chat {
    let r = rig();
    let cli = fake(|v| {
        if v["request"]["subtype"] == "stop_task" {
            return vec![
                over(v["request"]["task_id"].as_str().unwrap(), "stopped"),
                tasks(&[]),
            ];
        }
        if v["request"]["subtype"] == "interrupt" {
            return vec![failed("s-1", "stopped by the user")];
        }
        match (is_user(v), text_of(v)) {
            (true, "too much") => vec![
                json!({"type": "command_lifecycle", "command_uuid": v["uuid"], "state": "started"}),
                init("s-1"),
                failed("s-1", "overloaded"),
            ],
            (true, "a long story") => vec![
                json!({"type": "command_lifecycle", "command_uuid": v["uuid"], "state": "started"}),
                init("s-1"),
                say("once upon a time"),
            ],
            (true, "build") => vec![
                init("s-1"),
                tasks(&[("b1", "Build the app")]),
                say("started"),
                done("s-1", 0.01),
            ],
            (true, _) => vec![
                json!({"type": "command_lifecycle", "command_uuid": v["uuid"], "state": "started"}),
                init("s-1"),
                say("still building"),
                done("s-1", 0.03),
            ],
            _ => vec![],
        }
    });
    let (inbox, rest) = (Arc::new(Inbox::default()), Arc::new(Rest::default()));
    let run = (run_on(&r, &cli, Mode::Auto).with_inbox(&inbox)).with_rest(&rest);
    let (agent, cancel) = (Arc::clone(&run.agent), Arc::new(AtomicBool::new(false)));
    let stop = Arc::clone(&cancel);
    let worker = std::thread::spawn(move || agent.run_turn("build", None, &stop).is_ok());
    until("it rests", || rest.resting());
    Chat {
        cli,
        run,
        inbox,
        rest,
        cancel,
        worker,
        _rig: r,
    }
}

fn answers(run: &Run) -> Vec<(String, u64, f64)> {
    (events(&run.log).into_iter())
        .filter_map(|e| match e {
            E::Assistant {
                text,
                tokens_out,
                cost,
                ..
            } => Some((text, tokens_out, (cost * 1000.0).round() / 1000.0)),
            _ => None,
        })
        .collect()
}

fn notes(run: &Run) -> String {
    (events(&run.log).into_iter())
        .filter_map(|e| match e {
            E::SystemNote { text } => Some(text),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("|")
}

#[test]
fn g25_24_the_answer_is_given_while_the_work_goes_on() {
    let c = resting();
    let job = Job {
        id: "b1".into(),
        what: "Build the app".into(),
    };
    assert_eq!(c.rest.jobs(), [job]);
    // The chat has its answer and its cost, as after any turn.
    assert_eq!(answers(&c.run), [("started".into(), 20, 0.01)]);
    // The work ends: Claude Code goes on by itself, and the turn is over with it.
    for v in [
        over("b1", "completed"),
        tasks(&[]),
        init("s-1"),
        say("build is green"),
        done("s-1", 0.02),
    ] {
        c.cli.push(&v);
    }
    assert!(c.worker.join().unwrap());
    assert_eq!(
        answers(&c.run),
        [
            ("started".into(), 20, 0.01),
            ("build is green".into(), 20, 0.01)
        ]
    );
    assert!(
        notes(&c.run).contains("Việc nền đã xong: Build the app"),
        "{}",
        notes(&c.run)
    );
    assert!(!c.rest.resting() && c.rest.jobs().is_empty());
}

#[test]
fn g25_24_a_message_is_answered_while_the_work_goes_on() {
    let c = resting();
    assert!(c.inbox.put(Late {
        key: 1,
        text: "how far?".into(),
        images: vec![],
        workflow: String::new(),
    }));
    until("the second answer", || answers(&c.run).len() == 2);
    assert_eq!(answers(&c.run)[1], ("still building".into(), 20, 0.02));
    until("it rests again", || c.rest.resting());
    let log = events(&c.run.log);
    assert!((log.iter()).any(|e| matches!(e, E::User { text } if text == "how far?")));
    assert_eq!(c.cli.seen.lock().unwrap().opened(), 1, "one Claude Code");
    c.cancel.store(true, Ordering::SeqCst);
    c.worker.join().unwrap();
}

#[test]
fn g25_25_one_piece_of_work_is_stopped_by_its_button() {
    let c = resting();
    assert!(!c.rest.stop("other"));
    assert!(c.rest.stop("b1"));
    // Nothing is left: Claude Code closes, and no second answer is made up.
    assert!(c.worker.join().unwrap());
    assert_eq!(answers(&c.run).len(), 1);
    assert!(notes(&c.run).contains("Đã dừng việc nền: Build the app"));
    // The chat was over: the next start of the app does not call it cut off.
    let log = c.run.log.events().unwrap();
    assert!(!mid_turn(&log));
    let sessions = (log.iter()).filter(|l| matches!(l.event, E::ClaudeSession { .. }));
    assert_eq!(sessions.count(), 1, "the time of the last answer stands");
}

#[test]
fn g25_24_an_answer_that_fails_leaves_the_work_alone() {
    let c = resting();
    send(&c, "too much");
    let said = || {
        (events(&c.run.log).iter())
            .any(|e| matches!(e, E::Error { text } if text.contains("overloaded")))
    };
    until("the error", said);
    until("it rests again", || c.rest.resting());
    assert_eq!(c.rest.jobs().len(), 1);
    build_ends(&c);
    assert!(c.worker.join().unwrap());
    assert_eq!(answers(&c.run).last().unwrap().0, "build is green");
}

#[test]
fn g25_25_stopping_an_answer_leaves_the_work_alone() {
    let c = resting();
    send(&c, "a long story");
    let begun = || {
        (events(&c.run.log).iter()).any(|e| matches!(e, E::User { text } if text == "a long story"))
    };
    until("it is read", begun);
    c.cancel.store(true, Ordering::SeqCst);
    until("it rests again", || c.rest.resting());
    assert!((events(&c.run.log).iter()).any(|e| matches!(e, E::Cancelled)));
    assert_eq!(c.rest.jobs().len(), 1);
    build_ends(&c);
    assert!(c.worker.join().unwrap());
    assert_eq!(answers(&c.run).last().unwrap().0, "build is green");
    assert_eq!(c.cli.seen.lock().unwrap().opened(), 1);
}

/// The user looks at another workflow by now.
#[test]
fn g25_24_a_message_says_what_is_on_screen_when_that_changed() {
    let c = resting();
    assert!(c.inbox.put(Late {
        key: 1,
        text: "add a block here".into(),
        images: vec![],
        workflow: "wf-b".into(),
    }));
    until("the second answer", || answers(&c.run).len() == 2);
    let on = |e: &E| matches!(e, E::Context { workflow, .. } if workflow == "wf-b");
    assert_eq!(events(&c.run.log).iter().filter(|e| on(e)).count(), 1);
    let sent = c.cli.seen.lock().unwrap().lines.clone();
    let last = sent.iter().rfind(|v| is_user(v)).unwrap();
    assert!(text_of(last).contains("Workflow đang mở: wf-b"), "{last}");
    c.cancel.store(true, Ordering::SeqCst);
    c.worker.join().unwrap();
}

/// Measured with Claude Code 2.1.358: a chat opened again after its work was stopped is first
/// told so, with a `result` of no steps; the answer to the message comes after it.
#[test]
fn g25_24_a_chat_opened_again_after_a_stop_still_answers() {
    let r = rig();
    let cli = fake(|v| {
        if !is_user(v) {
            return vec![];
        }
        let mut told = done("s-1", 0.0);
        told["num_turns"] = json!(0);
        told["result"] = json!("");
        told["origin"] = json!({"kind": "task-notification"});
        vec![
            over("b1", "stopped"),
            init("s-1"),
            told,
            init("s-1"),
            say("blue"),
            done("s-1", 0.01),
        ]
    });
    let (inbox, rest) = (Arc::new(Inbox::default()), Arc::new(Rest::default()));
    let run = (run_on(&r, &cli, Mode::Auto).with_inbox(&inbox)).with_rest(&rest);
    run.agent.run_turn("which color?", None, &NO).unwrap();
    let said: Vec<_> = answers(&run).into_iter().map(|a| a.0).collect();
    assert_eq!(said, ["blue"]);
}

#[test]
fn g25_25_stopping_the_chat_says_what_stopped() {
    let c = resting();
    c.cancel.store(true, Ordering::SeqCst);
    assert!(c.worker.join().unwrap(), "its turn was over");
    assert!(notes(&c.run).contains("Đã dừng việc nền: Build the app"));
    let cut = |e: &E| matches!(e, E::Cancelled | E::Error { .. });
    assert!(!events(&c.run.log).iter().any(cut));
}

/// An order session and the coordinator hold their turn as before.
#[test]
fn g25_24_without_the_offer_the_turn_waits() {
    let r = rig();
    let cli = fake(|v| match is_user(v) {
        true => vec![
            init("s-1"),
            tasks(&[("b1", "x")]),
            say("started"),
            done("s-1", 0.01),
            tasks(&[]),
        ],
        false => vec![],
    });
    let run = run_on(&r, &cli, Mode::Auto);
    run.agent.run_turn("build", None, &NO).unwrap();
    assert!(notes(&run).contains("Còn 1 việc chạy nền"));
}
