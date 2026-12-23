//! Fix after the review of G19 batch 3 part 2: what is posted to the coordinator, Teams text
//! included, is not turned into file paths (G19-144).

use std::collections::VecDeque;
use std::time::Duration;

use super::claude::{self, Status};
use super::tests::{rig, say, wait};
use super::*;
use ahw_core::claude::{Cli, Pipe};
use serde_json::json;

struct FakeCli(Arc<Mutex<Vec<String>>>);

struct FakePipe(Arc<Mutex<Vec<String>>>, VecDeque<String>);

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
                    {"subtype": "success", "request_id": v["request_id"]}})
                .to_string(),
            );
        }
        if v["type"] == "user" {
            lock(&self.0).push(v.to_string());
            self.1.push_back(
                json!({"type": "result", "session_id": "s", "is_error": false, "result": "ok"})
                    .to_string(),
            );
        }
        Ok(())
    }

    fn recv(&mut self, _: Duration) -> Result<Option<String>, String> {
        Ok(self.1.pop_front())
    }
}

#[test]
fn g19_144_what_is_posted_to_the_coordinator_keeps_its_words() {
    let r = rig(vec![say("x")]);
    let sent: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = sent.clone();
    let open: claude::Open = Arc::new(move |_| Arc::new(FakeCli(seen.clone())) as Arc<dyn Cli>);
    let status = Status::Ready {
        program: "claude.exe".into(),
        version: "2.1.337".into(),
    };
    r.assistant
        .claude()
        .fake(Arc::new(move || status.clone()), open);
    r.assistant.claude().check();
    let a = &r.assistant;
    std::fs::write(a.data_dir().join("a.txt"), "x").unwrap();
    let id = a.coordinator().unwrap();
    assert!(a.post(&id, "xem @a.txt giúp", &[], "").unwrap());
    wait(a);
    let sent = lock(&sent).join("\n");
    assert!(sent.contains("xem @a.txt giúp"), "{sent}");
}
