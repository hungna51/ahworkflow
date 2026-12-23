//! G19 batch 3, part 2 in the panel: the pinned "Điều phối" chat and keeping the chats of
//! orders that wait for a reply warm (G19-136 to G19-138). No real `claude` runs.

use std::collections::{BTreeSet, VecDeque};
use std::time::Duration;

use super::claude::{self, Status, now_ms};
use super::tests::{Rig, rig, say, wait};
use super::*;
use ahw_core::assistant::session::Sessions;
use ahw_core::claude::{Cli, Engine, Mode, Pipe};
use ahw_core::donai::order::{OrderRef, ensure_chat};
use serde_json::json;

#[derive(Default)]
struct Seen {
    args: Mutex<Vec<Vec<String>>>,
}

struct FakeCli(Arc<Seen>);

struct FakePipe(VecDeque<String>);

impl Cli for FakeCli {
    fn open(&self, args: &[String], _: &Path) -> Result<Box<dyn Pipe>, String> {
        lock(&self.0.args).push(args.to_vec());
        Ok(Box::new(FakePipe(VecDeque::new())))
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
            self.0.push_back(
                json!({"type": "control_response", "response":
                    {"subtype": "success", "request_id": v["request_id"]}})
                .to_string(),
            );
        }
        if v["type"] == "user" {
            self.0.push_back(
                json!({"type": "result", "session_id": "s1", "is_error": false, "result": "Xong.",
                    "usage": {"input_tokens": 1, "output_tokens": 1, "cache_read_input_tokens": 5,
                        "cache_creation": {"ephemeral_1h_input_tokens": 1}}})
                .to_string(),
            );
        }
        Ok(())
    }

    fn recv(&mut self, _: Duration) -> Result<Option<String>, String> {
        Ok(self.0.pop_front())
    }
}

fn with_claude() -> (Rig, Arc<Seen>, claude::Open) {
    let r = rig(vec![say("từ model AHW")]);
    let seen = Arc::new(Seen::default());
    let cli = seen.clone();
    let open: claude::Open = Arc::new(move |_| Arc::new(FakeCli(cli.clone())) as Arc<dyn Cli>);
    let status = Status::Ready {
        program: "claude.exe".into(),
        version: "2.1.337".into(),
    };
    r.assistant
        .claude()
        .fake(Arc::new(move || status.clone()), open.clone());
    r.assistant.claude().check();
    (r, seen, open)
}

#[test]
fn g19_136_the_coordinator_chat_is_pinned_and_runs_with_its_own_tools_only() {
    let (r, seen, _) = with_claude();
    let a = &r.assistant;
    let id = a.coordinator().unwrap();
    assert_eq!(a.coordinator().unwrap(), id, "one chat");
    let other = a.new_chat().unwrap();
    assert!(a.post(&other, "chào", &[], "wf").unwrap());
    wait(a);
    let chats = a.chats();
    assert_eq!(chats[0].id, id);
    assert_eq!(chats[0].name, "Điều phối");
    a.rename(&id, "khác").unwrap();
    assert_eq!(a.chats()[0].name, "Điều phối");
    assert_eq!(a.needs_switch(&id), None);
    assert!(a.post(&id, "tình trạng các đơn?", &[], "wf").unwrap());
    wait(a);
    let args = lock(&seen.args).last().cloned().unwrap();
    assert!(args.iter().any(|x| x == "--strict-mcp-config"), "{args:?}");
    assert!(args.iter().any(|x| x.contains("Điều phối")), "{args:?}");
}

#[test]
fn g19_137_orders_waiting_for_a_reply_are_kept_warm_within_the_same_limit() {
    let (r, seen, open) = with_claude();
    let a = &r.assistant;
    let order = OrderRef {
        plugin: "teams".into(),
        source: "Đơn".into(),
        id: "7".into(),
    };
    let chat = ensure_chat(a.data_dir(), &order).unwrap();
    let log = Sessions::new(&order.chat_root(a.data_dir()))
        .open(&chat)
        .unwrap();
    let at = now_ms();
    log.append(&E::User { text: "x".into() }).unwrap();
    log.append(&E::ClaudeSession {
        session: "s1".into(),
        cwd: r.dir.path().to_string_lossy().into_owned(),
        model: String::new(),
        at_ms: at,
        ttl_min: 60,
        total_cost: 0.0,
    })
    .unwrap();
    let key = format!("order:{}", order.key());
    a.claude().record_engine(
        &key,
        Engine {
            cli: open("claude.exe".into()),
            model: None,
            effort: None,
            mode: Mode::Auto,
            dirs: Vec::new(),
        },
    );
    a.sync_order_warm(&BTreeSet::from([order.key()]));
    assert!(a.claude().keeping(&key));
    a.warm_tick(at + 51 * 60_000);
    let pings = lock(&seen.args)
        .iter()
        .filter(|x| x.iter().any(|y| y == "--fork-session"))
        .count();
    assert_eq!(pings, 1);
    // The reply came.
    a.sync_order_warm(&BTreeSet::new());
    assert!(!a.claude().keeping(&key));
}

#[test]
fn g19_138_order_chats_and_panel_chats_share_the_warm_limit() {
    let (r, _, _) = with_claude();
    let a = &r.assistant;
    let mut s = AssistantSettings::load(a.data_dir()).unwrap();
    s.warm_max = 1;
    s.save(a.data_dir()).unwrap();
    let mine = a.new_chat().unwrap();
    a.set_keep(&mine, true).unwrap();
    a.sync_order_warm(&BTreeSet::from(["k".to_owned()]));
    assert!(!a.claude().keeping("order:k"));
}
