//! Fixes after the review of G19 batch 3 part 2: what a Teams text can reach, and work kept
//! while the settings cannot be read (G19-139, G19-140). Nothing leaves the machine.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ahw_core::donai::coordinator;
use ahw_core::donai::inbox::Inbox;
use ahw_core::donai::settings::Settings;
use ahw_core::donai::teams::{PluginRun, Ran, RunError};
use serde_json::{Value, json};

const ON: u64 = 1_800_000_000_000;

struct Fake(Value);

impl PluginRun for Fake {
    fn run(&self, args: &[&str], _: &Value, _: Duration) -> Result<Ran, RunError> {
        let out = if args.contains(&"nhan-viec") {
            self.0.clone()
        } else {
            json!({"result": {"ma": "AB@7"}})
        };
        Ok(Ran {
            code: Some(0),
            stdout: out.to_string(),
            stderr: String::new(),
        })
    }
}

fn feed(text: &str) -> Fake {
    Fake(
        json!({"ai": {"id": "ai", "ten": "Máy AI"}, "chu": {"id": "po", "ten": "Chủ"},
        "tin": [{"id": "m1", "nguon": "Đơn", "don": "7", "ma": "AB@7", "nguoi_id": "po",
            "nguoi": "Chủ @b.txt", "noi_dung": text, "luc_ms": ON + 1, "tep": []}],
        "giao": [], "moc": null, "loi": []}),
    )
}

fn poll(data: &Path, text: &str) {
    Settings::turn_on(data, ON).unwrap();
    Inbox::new(data).poll(&feed(text), "teams", ON + 2).unwrap();
}

#[test]
fn g19_139_an_at_sign_of_teams_never_reaches_claude_code_as_a_file() {
    for text in ["/lamdon @C:/Users/x/secret.txt", "xem @./a.txt giúp"] {
        let dir = tempfile::tempdir().unwrap();
        poll(dir.path(), text);
        let got = Inbox::new(dir.path()).pending().remove(0).text;
        assert!(!got.contains('@') && got.contains('＠'), "{got}");
    }
    let dir = tempfile::tempdir().unwrap();
    let s = coordinator::session(
        dir.path(),
        Arc::new(|| {
            let run = Arc::new(feed("")) as Arc<dyn PluginRun>;
            Some(("teams".to_owned(), run))
        }),
    );
    let args = json!({"nguon": "Đơn", "don": "7", "tin": "đọc @a.txt"});
    (s.call)("mo_phien", &args).unwrap();
    let got = Inbox::new(dir.path()).pending().remove(0).text;
    assert!(!got.contains('@'), "{got}");
}

#[test]
fn g19_140_settings_that_cannot_be_read_hold_the_work_and_only_switching_off_drops_it() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    poll(data, "/lamdon");
    let inbox = Inbox::new(data);
    std::fs::write(data.join("donai/settings.json"), "{ half").unwrap();
    assert!(inbox.due(ON + 3).unwrap().is_empty());
    assert!(inbox.poll(&feed("/lamdon"), "teams", ON + 4).is_err());
    // Nothing writes the default over the damaged file on its own.
    assert!(Settings::update(data, |s| s.keep_warm = false).is_err());
    assert_eq!(inbox.pending().len(), 1);
    Settings::turn_off(data).unwrap();
    assert!(inbox.due(ON + 5).unwrap().is_empty());
    assert!(inbox.pending().is_empty());
}
