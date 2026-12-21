//! KH-19, KH-20 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1; items 18, 19): a broken file
//! is not an error, and a conversation does not travel with, or die by, the other data.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::fs;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use ahw_core::ai::keep;
use ahw_core::ai::models::ModelKind;
use ahw_core::retention::{self, Remover};
use keep_rig::{HOUR, Kr, T0};
use serde_json::{Value, json};

fn rig(blocks: &[&str]) -> Kr {
    let ai: Vec<_> = blocks
        .iter()
        .map(|b| (*b, json!({ "tools": null })))
        .collect();
    Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [{ "text": "xong", "tokens_in": 5, "tokens_out": 2 }] }),
        &ai,
    )
}

#[test]
fn kh19_an_unreadable_file_starts_fresh_and_is_replaced() {
    type Breaker = fn(&Kr, &Path);
    let breakers: [(&str, Breaker); 3] = [
        ("not json", |_, p| fs::write(p, "{").unwrap()),
        ("turns is text", |kr, p| {
            let mut conv = kr.conv("ai1", "D-1").unwrap();
            conv["turns"] = json!("text");
            fs::write(p, conv.to_string()).unwrap();
        }),
        ("a folder", |_, p| {
            fs::remove_file(p).unwrap();
            fs::create_dir(p).unwrap();
        }),
    ];
    for (name, break_it) in breakers {
        let kr = rig(&["ai1"]);
        kr.go("D-1");
        let path = kr.conv_path("ai1", "D-1");
        break_it(&kr, &path);
        let j2 = kr.go("D-1");
        assert_eq!(
            kr.keep_event(&j2),
            ("fresh".into(), "unreadable".into()),
            "{name}"
        );
        assert!(kr.done("ai1", &j2), "{name}");
        let conv = kr.conv("ai1", "D-1").expect(name);
        assert_eq!(
            conv["turns"].as_array().unwrap().len(),
            2,
            "{name}: only J2's turn"
        );
        assert_eq!(conv["last_job"], json!(j2));
    }
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &target);
        } else {
            fs::copy(e.path(), target).unwrap();
        }
    }
}

#[test]
fn kh20_removing_the_module_removes_its_conversations() {
    let kr = rig(&["ai1", "ai2"]);
    kr.go("D-1");
    assert!(kr.wf().join("state/conversations/ai2").is_dir());
    let path = kr.wf().join("workflow.json");
    let mut wf: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    wf["blocks"]
        .as_array_mut()
        .unwrap()
        .retain(|b| b["id"] != "ai2");
    wf["wires"]
        .as_array_mut()
        .unwrap()
        .retain(|w| w["to"] != "ai2.ma");
    fs::write(&path, wf.to_string()).unwrap();
    keep::sweep(&kr.wf(), T0);
    assert!(!kr.wf().join("state/conversations/ai2").exists());
    assert!(
        kr.conv_path("ai1", "D-1").is_file(),
        "the other module keeps its own"
    );
}

#[test]
fn kh20_importing_a_workflow_leaves_the_conversations_behind() {
    let kr = rig(&["ai1"]);
    kr.go("D-1");
    let root = tempfile::tempdir().unwrap();
    let copy = ahw_core::catalog::import(root.path(), &kr.wf()).unwrap();
    assert!(copy.join("workflow.json").is_file());
    assert!(!copy.join("state/conversations").exists());
}

struct DeleteFolder;
impl Remover for DeleteFolder {
    fn remove(&self, path: &Path) -> io::Result<()> {
        fs::remove_dir_all(path)
    }
}

#[test]
fn kh20_cleaning_old_run_data_keeps_a_conversation_still_in_date() {
    let mut kr = rig(&["ai1"]);
    kr.set_config("ai1", &json!({ "keep_hours": 72 }));
    let job = kr.go("D-1");
    let home = tempfile::tempdir().unwrap();
    copy_dir(&kr.wf(), &home.path().join("workflows/wf"));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let plan = retention::plan(home.path(), now + 8 * 24 * HOUR, 7).unwrap();
    assert!(
        plan.jobs.iter().any(|i| i.job == job),
        "the job is old enough to clean"
    );
    retention::execute(home.path(), &plan, &DeleteFolder);
    let kept = home.path().join("workflows/wf/state/conversations/ai1");
    assert!(kept.is_dir() && fs::read_dir(kept).unwrap().count() >= 1);
}
