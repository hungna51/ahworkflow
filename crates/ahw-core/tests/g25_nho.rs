//! G25 batch 2: what the user taught the assistant stays, in `CLAUDE.md` of the data folder (spec
//! articles 31 and 32).

use std::sync::atomic::AtomicBool;

use ahw_core::assistant::session::SessionEvent as E;
use ahw_core::assistant::{AssistantSettings, prompt};
use ahw_core::claude::Mode;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::g19_claude::{calls_ahw, done, events, fake, init, is_user, run_on, say};

use crate::tool_rig::{ToolRig, rig};

static NO: AtomicBool = AtomicBool::new(false);

fn panel() -> ToolRig {
    let mut r = rig();
    r.tools = std::sync::Arc::new(r.app_tools());
    r
}

fn call(r: &ToolRig, args: Value) -> Result<Value, String> {
    r.tools.call("rules", &args)
}

fn file(r: &ToolRig) -> std::path::PathBuf {
    r.dir.path().join("CLAUDE.md")
}

/// The `--append-system-prompt` of the only turn that ran.
fn system_of(r: &ToolRig, out: bool) -> String {
    let cli = fake(|v| {
        if is_user(v) {
            vec![init("s-1"), say("hi"), done("s-1", 0.01)]
        } else {
            vec![]
        }
    });
    let far = TempDir::new().unwrap();
    let run = run_on(r, &cli, Mode::Auto);
    let run = if out {
        run.in_folder(&cli, far.path())
    } else {
        run
    };
    run.agent.run_turn("hello", None, &NO).unwrap();
    let args = cli.args();
    let at = args.iter().position(|a| a == "--append-system-prompt");
    args[at.unwrap() + 1].clone()
}

#[test]
fn g25_32_a_rule_is_written_shown_and_forgotten() {
    let r = panel();
    assert_eq!(
        call(&r, json!({ "op": "list" })).unwrap()["rules"],
        json!([])
    );
    call(
        &r,
        json!({ "op": "add", "text": "Trả lời ngắn.\nMột dòng." }),
    )
    .unwrap();
    call(&r, json!({ "op": "add", "text": "Đơn thử là 1." })).unwrap();
    let text = std::fs::read_to_string(file(&r)).unwrap();
    assert!(
        text.ends_with("- Trả lời ngắn. Một dòng.\n- Đơn thử là 1.\n"),
        "{text}"
    );
    let same = call(&r, json!({ "op": "add", "text": "Đơn thử là 1." })).unwrap_err();
    assert!(same.contains("đã có"), "{same}");
    // What fits two lines, or none, takes nothing.
    for bad in ["n", "không có"] {
        assert!(
            call(&r, json!({ "op": "remove", "text": bad })).is_err(),
            "{bad}"
        );
    }
    let out = call(&r, json!({ "op": "remove", "text": "trả lời ngắn" })).unwrap();
    assert_eq!(out["removed"], "Trả lời ngắn. Một dòng.");
    assert_eq!(
        call(&r, json!({ "op": "list" })).unwrap()["rules"],
        json!(["Đơn thử là 1."])
    );
    // Taken back like any other change.
    r.tools.call("undo_change", &json!({})).unwrap();
    assert_eq!(std::fs::read_to_string(file(&r)).unwrap(), text);
}

#[test]
fn g25_32_what_a_person_wrote_in_the_file_stays() {
    let r = panel();
    std::fs::write(file(&r), "# Của tôi\r\n\r\n- một\r\n\r\nchữ thường").unwrap();
    call(&r, json!({ "op": "add", "text": "hai" })).unwrap();
    let text = std::fs::read_to_string(file(&r)).unwrap();
    assert!(
        text.starts_with("# Của tôi\r\n\r\n- một\r\n\r\nchữ thường"),
        "{text:?}"
    );
    assert_eq!(
        call(&r, json!({ "op": "list" })).unwrap()["rules"],
        json!(["một", "hai"])
    );
    call(&r, json!({ "op": "remove", "text": "hai" })).unwrap();
    assert!(
        std::fs::read_to_string(file(&r))
            .unwrap()
            .contains("chữ thường")
    );
}

#[test]
fn g25_31_every_model_reads_the_rules() {
    let r = panel();
    let settings = AssistantSettings::default();
    assert!(
        !prompt::system(r.dir.path(), &settings)
            .unwrap()
            .contains("CLAUDE.md")
    );
    std::fs::write(file(&r), "- Mã bí danh 7731.").unwrap();
    assert!(
        prompt::system(r.dir.path(), &settings)
            .unwrap()
            .contains("7731")
    );
    // Claude Code reads the file itself in the data folder; elsewhere it is told.
    assert!(!system_of(&r, false).contains("7731"));
    // Another chat: this one goes on in the folder it began in.
    let r = panel();
    std::fs::write(file(&r), "- Mã bí danh 7731.\n- Hai.").unwrap();
    let said = system_of(&r, true);
    assert!(said.contains("7731"));
    assert!(!said.contains('\n'), "a batch file takes one line: {said}");
    let r = panel();
    // A command line is short: a long file is read with a tool.
    std::fs::write(file(&r), format!("- Mã bí danh 7731. {}", "x".repeat(9000))).unwrap();
    let long = system_of(&r, true);
    assert!(
        !long.contains("7731") && long.contains("CLAUDE.md"),
        "{long}"
    );
}

#[test]
fn g25_32_auto_writes_a_rule_without_a_card() {
    let r = panel();
    let add = json!({ "op": "add", "text": "Từ giờ gọi tôi là sếp." });
    let cli = calls_ahw("rules", add);
    let run = run_on(&r, &cli, Mode::Auto);
    run.agent
        .run_turn("từ giờ gọi tôi là sếp", None, &NO)
        .unwrap();
    assert!(!(events(&run.log).iter()).any(|e| matches!(e, E::Confirm { .. })));
    assert!(std::fs::read_to_string(file(&r)).unwrap().contains("sếp"));
}
