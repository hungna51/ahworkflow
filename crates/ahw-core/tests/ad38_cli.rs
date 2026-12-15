//! G5d2 M9: `ahw assistant chats` and `ahw assistant draft` (AD-38, AD-39).
//! See `docs/specs/G5-khung-plugin-tro-ly/g5d2-tests.md`. The real binary runs with
//! `AHW_SECRETS=memory` on a temporary data folder; no network.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;

use ahw_core::assistant::hub::{ChatFlow, FlowAccess, FlowHub};
use ahw_core::assistant::session::{SessionEvent as E, SessionLog};
use ahw_core::command::Command as C;
use ahw_core::context::Context;
use ahw_core::model::{Position, Workflow};
use ahw_core::store::Queue;
use ahw_core::types::PortTypes;
use serde_json::json;

const KEY: &str = "sk-ad38-secret-0123456789";

struct Fx {
    home: tempfile::TempDir,
}

fn blk(id: &str) -> serde_json::Value {
    json!({"id": id, "kind": "process",
        "inputs": [{"name": "in", "type": "text"}],
        "outputs": [{"name": "out", "type": "text"}], "config": {}})
}

impl Fx {
    fn new() -> Self {
        Self {
            home: tempfile::tempdir().unwrap(),
        }
    }

    fn data(&self) -> &Path {
        self.home.path()
    }

    fn ahw(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ahw"))
            .env("AHW_DATA_DIR", self.data())
            .env("AHW_SECRETS", "memory")
            .env("AD38_KEY", KEY)
            .args(args)
            .output()
            .unwrap()
    }

    /// `workflows/<name>` with blocks x and y.
    fn wf(&self, name: &str) -> PathBuf {
        let dir = self.data().join("workflows").join(name);
        fs::create_dir_all(&dir).unwrap();
        let wf = json!({"schema_version": 1, "name": name, "blocks": [blk("x"), blk("y")]});
        fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
        dir
    }

    /// A chat with a fixed id (ids sort by time) and these events.
    fn chat(&self, id: &str, events: &[E]) -> SessionLog {
        let dir = self.data().join("assistant").join("sessions").join(id);
        let log = SessionLog::open(dir).unwrap();
        for e in events {
            log.append(e).unwrap();
        }
        log
    }

    /// Chat `id` moves block x of `dir` and renames block y, in a draft not merged yet.
    fn draft(&self, log: &SessionLog, dir: &Path) {
        let ctx = Context::new();
        let hub = FlowHub::new(ctx, PortTypes::default());
        let flow = ChatFlow::open(hub, log.dir(), log.id(), "Cuộc nháp").unwrap();
        flow.apply(
            dir,
            C::MoveBlock {
                id: "x".into(),
                position: Position { x: 40.0, y: 40.0 },
            },
        )
        .unwrap();
        flow.apply(
            dir,
            C::RenameBlock {
                id: "y".into(),
                title: "Đổi tên".into(),
            },
        )
        .unwrap();
        assert!(log.dir().join("draft.json").exists());
    }

    fn live(&self, dir: &Path) -> Workflow {
        Workflow::load(&dir.join("workflow.json")).unwrap()
    }

    fn actions(&self) -> String {
        fs::read_to_string(self.data().join("actions.jsonl")).unwrap_or_default()
    }
}

fn user(text: &str) -> E {
    E::User { text: text.into() }
}

fn answer(text: &str) -> E {
    E::Assistant {
        text: text.into(),
        tokens_in: 1,
        tokens_out: 1,
        cost: 0.0,
    }
}

fn text(o: &Output) -> (String, String) {
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// A model whose key is in `AD38_KEY`, so the command knows the key to mask.
fn with_model(fx: &Fx) {
    let o = fx.ahw(&[
        "model",
        "add",
        "m1",
        "M1",
        "openai",
        "gpt-x",
        "--key-env",
        "AD38_KEY",
    ]);
    assert!(o.status.success(), "{:?}", text(&o));
}

#[test]
fn ad38_chats_lists_newest_first_with_state_changes_and_time() {
    let fx = Fx::new();
    with_model(&fx);
    let dir = fx.wf("wf");
    fx.chat(
        "0000000001000-000",
        &[user("Cuộc cũ đã xong"), answer("xong")],
    );
    let drafted = fx.chat(
        "0000000002000-000",
        &[user("Cuộc có nháp"), answer("đã sửa")],
    );
    fx.draft(&drafted, &dir);
    fx.chat(
        "0000000003000-000",
        &[user(&format!("Cuộc dở với khóa {KEY}"))],
    );
    fs::write(
        fx.data().join("assistant").join("chat-names.json"),
        json!({"0000000001000-000": "Tên tự đặt"}).to_string(),
    )
    .unwrap();

    let o = fx.ahw(&["assistant", "chats"]);
    let (out, err) = text(&o);
    assert!(o.status.success(), "{err}");
    assert!(
        !out.contains(KEY) && !err.contains(KEY),
        "the key is printed"
    );
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    let ids: Vec<&str> = lines
        .iter()
        .map(|l| l.split('\t').next().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "0000000003000-000",
            "0000000002000-000",
            "0000000001000-000"
        ],
        "newest first"
    );
    let cols = |i: usize| lines[i].split('\t').collect::<Vec<_>>();
    assert_eq!(cols(0).len(), 5, "id, name, state, changes, time: {out}");
    assert!(cols(0)[1].starts_with("Cuộc dở với khóa"), "{out}");
    assert_eq!(cols(0)[2], "dở lượt");
    assert_eq!(cols(1)[2], "có nháp");
    assert_eq!(cols(1)[3], "2 thay đổi");
    assert_eq!(cols(2)[1], "Tên tự đặt");
    assert_eq!(cols(2)[2], "nghỉ");
    assert_eq!(cols(2)[3], "0 thay đổi");
    assert!(
        cols(2)[4].starts_with("1970-01-01"),
        "time of the id: {out}"
    );
    // Listing changes nothing: the cut turn gets no line, the draft stays.
    assert!(drafted.dir().join("draft.json").exists());
}

#[test]
fn ad38_no_chat_says_so_and_more_than_fifty_needs_a_flag() {
    let fx = Fx::new();
    let o = fx.ahw(&["assistant", "chats"]);
    let (out, err) = text(&o);
    assert!(o.status.success(), "{err}");
    assert_eq!(out.trim(), "chưa có cuộc chat nào");

    for n in 0..55 {
        fx.chat(&format!("{:013}-000", 1000 + n), &[user(&format!("c{n}"))]);
    }
    let (out, _) = text(&fx.ahw(&["assistant", "chats"]));
    let rows = out.lines().filter(|l| l.contains('\t')).count();
    assert_eq!(rows, 50, "{out}");
    assert!(out.contains("--all"), "says how to see the rest: {out}");
    let (out, _) = text(&fx.ahw(&["assistant", "chats", "--all"]));
    assert_eq!(out.lines().filter(|l| l.contains('\t')).count(), 55);
}

#[test]
fn ad39_draft_merge_commits_one_step_logs_it_and_removes_the_draft() {
    let fx = Fx::new();
    let dir = fx.wf("wf");
    let log = fx.chat("0000000001000-000", &[user("sửa")]);
    fx.draft(&log, &dir);
    let rev = fx.live(&dir).revision;

    let o = fx.ahw(&["assistant", "draft", "0000000001000-000", "--merge"]);
    let (out, err) = text(&o);
    assert!(o.status.success(), "{err}");
    assert!(out.contains("2 thay đổi"), "{out}");
    let live = fx.live(&dir);
    assert_eq!(live.revision, rev + 1);
    let y = live.blocks.iter().find(|b| b.id == "y").unwrap();
    assert_eq!(y.title, "Đổi tên");
    assert!(!log.dir().join("draft.json").exists());
    let merge = fx
        .actions()
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .find(|l| l["command"] == "merge");
    assert!(merge.is_some(), "no merge line: {}", fx.actions());
}

#[test]
fn ad39_draft_discard_leaves_the_live_workflow_as_it_was() {
    let fx = Fx::new();
    let dir = fx.wf("wf");
    let log = fx.chat("0000000001000-000", &[user("sửa")]);
    fx.draft(&log, &dir);
    let before = fs::read(dir.join("workflow.json")).unwrap();

    let o = fx.ahw(&["assistant", "draft", "0000000001000-000", "--discard"]);
    assert!(o.status.success(), "{:?}", text(&o));
    assert_eq!(fs::read(dir.join("workflow.json")).unwrap(), before);
    assert!(!log.dir().join("draft.json").exists());
}

#[test]
fn ad39_unknown_chat_no_draft_and_bad_usage_fail_and_change_nothing() {
    let fx = Fx::new();
    let dir = fx.wf("wf");
    fx.chat("0000000001000-000", &[user("không sửa gì")]);
    let before = fs::read(dir.join("workflow.json")).unwrap();

    for args in [
        ["assistant", "draft", "0000000009999-000", "--merge"],
        ["assistant", "draft", "0000000001000-000", "--merge"],
        ["assistant", "draft", "0000000001000-000", "--discard"],
    ] {
        let o = fx.ahw(&args);
        let (_, err) = text(&o);
        assert!(!o.status.success(), "{args:?}");
        assert!(err.contains("0000000"), "names the chat: {err}");
    }
    for args in [
        &["assistant", "draft", "0000000001000-000"][..],
        &[
            "assistant",
            "draft",
            "0000000001000-000",
            "--merge",
            "--discard",
        ][..],
    ] {
        let o = fx.ahw(args);
        assert_eq!(o.status.code(), Some(2), "usage error: {args:?}");
    }
    assert_eq!(fs::read(dir.join("workflow.json")).unwrap(), before);
    assert!(!fx.actions().contains("\"merge\""));
}

#[test]
fn ad39_a_blocked_merge_says_why_fails_and_keeps_the_draft() {
    let fx = Fx::new();
    let dir = fx.wf("wf");
    let log = fx.chat("0000000001000-000", &[user("xóa y")]);
    let hub = FlowHub::new(Context::new(), PortTypes::default());
    let flow = ChatFlow::open(Arc::clone(&hub), log.dir(), log.id(), "c").unwrap();
    flow.apply(&dir, C::RemoveBlock { id: "y".into() }).unwrap();
    Queue::open(&dir, "y").unwrap().push("j1", b"{}").unwrap();
    let before = fs::read(dir.join("workflow.json")).unwrap();

    let o = fx.ahw(&["assistant", "draft", "0000000001000-000", "--merge"]);
    let (out, err) = text(&o);
    assert!(!o.status.success());
    assert!(format!("{out}{err}").contains("`y`"), "{out}{err}");
    assert_eq!(fs::read(dir.join("workflow.json")).unwrap(), before);
    assert!(log.dir().join("draft.json").exists());
}
