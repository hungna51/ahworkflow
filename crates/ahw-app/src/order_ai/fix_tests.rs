//! Fixes after the review of G19 batch 3 part 2: a turn that fails or cannot start is told at
//! the bell, and no queued message is lost to the usage limit (G19-141 to G19-143).

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ahw_core::claude::{Cli, Pipe};
use ahw_core::context::Context;
use ahw_core::donai::inbox::{Delivery, Inbox, Job, NoticeKind, Origin};
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::teams::{PluginRun, Ran, RunError};
use serde_json::{Value, json};

use super::hub::{OrderAi, Session};
use crate::assistant::ClaudeStatus;

struct Plugin;

impl PluginRun for Plugin {
    fn run(&self, args: &[&str], _: &Value, _: Duration) -> Result<Ran, RunError> {
        let out = match args.last().copied().unwrap_or_default() {
            "doc-don" => json!({"result": {"ma": "AB-7", "do_kho": "5"}}),
            _ => json!({"result": {"tep": []}}),
        };
        Ok(Ran {
            code: Some(0),
            stdout: out.to_string(),
            stderr: String::new(),
        })
    }
}

/// Every message gets these lines back.
struct FakeCli(Vec<Value>);

struct FakePipe(Vec<Value>, VecDeque<String>);

impl Cli for FakeCli {
    fn open(&self, _: &[String], _: &Path) -> Result<Box<dyn Pipe>, String> {
        Ok(Box::new(FakePipe(self.0.clone(), VecDeque::new())))
    }

    fn open_with_env(
        &self,
        args: &[String],
        cwd: &Path,
        _: &[(String, String)],
    ) -> Result<Box<dyn Pipe>, String> {
        self.open(args, cwd)
    }
}

impl Pipe for FakePipe {
    fn send(&mut self, line: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        if v["request"]["subtype"] == "initialize" {
            self.1.push_back(
                json!({"type": "control_response", "response":
                    {"subtype": "success", "request_id": v["request_id"], "response": {}}})
                .to_string(),
            );
        }
        if v["type"] == "user" {
            self.1.extend(self.0.iter().map(Value::to_string));
        }
        Ok(())
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        let line = self.1.pop_front();
        if line.is_none() {
            std::thread::sleep(wait.min(Duration::from_millis(10)));
        }
        Ok(line)
    }
}

fn rig(claude: bool, lines: Vec<Value>) -> (tempfile::TempDir, Arc<OrderAi>, Arc<Session>) {
    let dir = tempfile::tempdir().unwrap();
    let hub = OrderAi::new(dir.path(), Context::default()).unwrap();
    hub.fake(
        Arc::new(move || {
            if claude {
                ClaudeStatus::Ready {
                    program: "claude".into(),
                    version: "2.1.337".into(),
                }
            } else {
                ClaudeStatus::Missing
            }
        }),
        Arc::new(move |_| Arc::new(FakeCli(lines.clone())) as Arc<dyn Cli>),
        true,
    );
    let s = hub.session(order(), "AB-7", Arc::new(Plugin));
    (dir, hub, s)
}

fn order() -> OrderRef {
    OrderRef {
        plugin: "teams".into(),
        source: "Đơn".into(),
        id: "7".into(),
    }
}

fn delivery() -> Delivery {
    Delivery {
        id: "m1".into(),
        job: Job::Message,
        origin: Origin::Local,
        order: Some(order()),
        code: "AB-7".into(),
        text: "làm".into(),
        files: vec![],
        sender_id: String::new(),
        at_ms: 1,
        not_before_ms: 0,
        started: false,
    }
}

fn until(hub: &OrderAi, what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "timed out: {what}");
        hub.pump();
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn told(data: &Path) -> Vec<String> {
    (Inbox::new(data).notices().into_iter())
        .filter(|n| n.kind == NoticeKind::Problem)
        .map(|n| n.who)
        .collect()
}

#[test]
fn g19_141_a_turn_that_fails_is_told_at_the_bell_with_the_order() {
    let error = json!({"type": "result", "is_error": true, "session_id": "s", "result": "hỏng"});
    let (dir, hub, s) = rig(true, vec![error]);
    let inbox = Inbox::new(dir.path());
    inbox.push(delivery()).unwrap();
    hub.deliver(&s, delivery());
    until(&hub, "failed", || inbox.pending().is_empty());
    let lines = told(dir.path());
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("AB-7"), "{lines:?}");
}

#[test]
fn g19_142_a_turn_that_cannot_start_is_told_and_its_work_stays() {
    let (dir, hub, s) = rig(false, vec![]);
    let inbox = Inbox::new(dir.path());
    inbox.push(delivery()).unwrap();
    hub.deliver(&s, delivery());
    until(&hub, "stuck", || !told(dir.path()).is_empty());
    for _ in 0..3 {
        hub.pump();
    }
    let lines = told(dir.path());
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("AB-7"), "{lines:?}");
    assert_eq!(inbox.pending().len(), 1);
}

#[test]
fn g19_143_every_message_the_usage_limit_refused_waits_for_the_reset() {
    let resets = 4_000_000_000u64;
    let refused = vec![
        json!({"type": "rate_limit_event",
            "rate_limit_info": {"status": "rejected", "resetsAt": resets}}),
        json!({"type": "result", "is_error": true, "session_id": "s", "result": "limit"}),
    ];
    let (dir, hub, s) = rig(true, refused);
    hub.post(&s, "tin một").unwrap();
    hub.post(&s, "tin hai").unwrap();
    let inbox = Inbox::new(dir.path());
    until(&hub, "both held", || inbox.pending().len() == 2);
    let texts: Vec<String> = inbox.pending().into_iter().map(|d| d.text).collect();
    assert!(
        texts[0].starts_with("tin một") && texts[1].starts_with("tin hai"),
        "{texts:?}"
    );
}
