//! G19 converge: a reply on the order's thread, tagged or not, is seen with the reads the
//! plugin already has (G19-147), and a stop after three rounds is told (G19-151). Fake plugin.

use std::sync::Arc;
use std::time::Duration;

use ahw_core::donai::board::Board;
use ahw_core::donai::inbox::Inbox;
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::settings::Settings;
use ahw_core::donai::teams::{PluginRun, Ran, RunError, Teams, ai_name};
use ahw_core::donai::tools::{Desk, order_session, outbox_dir};
use serde_json::{Value, json};

/// Sent at this local time; messages are written around it.
fn at_ms(time: &str) -> u64 {
    chrono::NaiveDateTime::parse_from_str(time, "%Y-%m-%dT%H:%M:%S")
        .unwrap()
        .and_local_timezone(chrono::Local)
        .unwrap()
        .timestamp_millis() as u64
}

struct Thread(Option<Vec<(&'static str, &'static str, &'static str)>>);

impl PluginRun for Thread {
    fn run(&self, args: &[&str], _: &Value, _: Duration) -> Result<Ran, RunError> {
        let out = if args.contains(&"tai-khoan") {
            json!({"ai": {"id": "ai", "ten": "Máy AI"}})
        } else {
            match &self.0 {
                Some(tin) => json!({"result": {"tin": (tin.iter())
                    .map(|(who, at, text)| json!({"nguoi": who, "luc": at, "noi_dung": text}))
                    .collect::<Vec<_>>()}}),
                None => json!({"error": "mất mạng"}),
            }
        };
        Ok(Ran {
            code: Some(0),
            stdout: out.to_string(),
            stderr: String::new(),
        })
    }
}

fn replied(thread: Thread) -> Result<bool, String> {
    let run: Arc<dyn PluginRun> = Arc::new(thread);
    let ai = ai_name(&*run)?;
    let order = OrderRef {
        plugin: "teams".into(),
        source: "Đơn".into(),
        id: "7".into(),
    };
    Teams::new(run, order).replied_since(&ai, "Nhờ check đơn", at_ms("2026-12-23T10:00:00"))
}

#[test]
fn g19_147_any_reply_after_the_check_counts_tagged_or_not() {
    let check = ("Máy AI", "2026-12-23T10:00:05", "@Người Kiểm Nhờ check đơn");
    let before = ("Người Kiểm", "2026-12-23T09:00:00", "chưa gì");
    // Only what the AI wrote, and words from before the check.
    assert_eq!(replied(Thread(Some(vec![before, check]))), Ok(false));
    let more = ("máy ai ", "2026-12-23T11:00:00", "thêm tệp");
    assert_eq!(replied(Thread(Some(vec![check, more]))), Ok(false));
    // A reply that tags nobody.
    let reply = ("Người Kiểm", "2026-12-23T10:30:00", "sai lỗ rồi");
    assert_eq!(replied(Thread(Some(vec![before, check, reply]))), Ok(true));
    // The check is not found: the time of the send decides.
    assert_eq!(replied(Thread(Some(vec![before, reply]))), Ok(true));
    assert_eq!(replied(Thread(Some(vec![before]))), Ok(false));
    // A thread that cannot be read says so.
    assert!(replied(Thread(None)).is_err());
}

struct Sends;

impl PluginRun for Sends {
    fn run(&self, args: &[&str], _: &Value, _: Duration) -> Result<Ran, RunError> {
        let out = match args.last().copied().unwrap_or_default() {
            "ai" => json!({"tai_khoan": "AI", "mot_lan": true}),
            "doc-don" => json!({"result": {"ma": "AB-7", "do_kho": "1"}}),
            _ => json!({"result": {}}),
        };
        Ok(Ran {
            code: Some(0),
            stdout: out.to_string(),
            stderr: String::new(),
        })
    }
}

#[test]
fn g19_151_the_fourth_round_of_fixes_is_told_at_the_bell() {
    let dir = tempfile::tempdir().unwrap();
    Settings::turn_on(dir.path(), 1).unwrap();
    let order = OrderRef {
        plugin: "teams".into(),
        source: "Đơn".into(),
        id: "7".into(),
    };
    let board = Arc::new(Board::open(&outbox_dir(dir.path()).join("board.json")).unwrap());
    let inbox = Inbox::new(dir.path());
    inbox.set_code(&order, "AB-7", None).unwrap();
    let send = |n: u32| {
        // One turn for each check, as in a session.
        let teams = Arc::new(Teams::new(Arc::new(Sends), order.clone()));
        let desk = Desk::new(order.clone(), dir.path(), teams, Arc::clone(&board));
        let session = order_session(Arc::new(desk));
        (session.call)("gui_check", &json!({"noi_dung": format!("bản {n}")}))
    };
    for n in 0..4 {
        send(n).unwrap();
        assert!(inbox.notices().is_empty(), "round {n}");
    }
    assert!(send(4).is_err());
    let told = inbox.notices();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].code, "AB-7");
    assert!(told[0].who.contains("AB-7") && told[0].who.contains("3 vòng"));
}
