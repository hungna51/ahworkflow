//! AD-38 follow-up (review R1, R2 on PR #372): a key across the 60-character name cut stays
//! hidden, and one damaged `draft.json` does not stop `ahw assistant chats`.
//! The real binary runs with `AHW_SECRETS=memory` on a temporary data folder; no network.

use std::fs;
use std::process::{Command, Output};

use ahw_core::assistant::session::{SessionEvent as E, SessionLog};

const KEY: &str = "sk-ad38-secret-0123456789";

fn ahw(data: &std::path::Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ahw"))
        .env("AHW_DATA_DIR", data)
        .env("AHW_SECRETS", "memory")
        .env("AD38_KEY", KEY)
        .args(args)
        .output()
        .unwrap()
}

fn chat(data: &std::path::Path, id: &str, first: &str) -> SessionLog {
    let dir = data.join("assistant").join("sessions").join(id);
    let log = SessionLog::open(dir).unwrap();
    log.append(&E::User { text: first.into() }).unwrap();
    log
}

#[test]
fn ad38_chats_hides_a_key_across_the_name_cut_and_skips_a_damaged_draft() {
    let home = tempfile::tempdir().unwrap();
    let data = home.path();
    let o = ahw(
        data,
        &[
            "model",
            "add",
            "m1",
            "M1",
            "openai",
            "gpt-x",
            "--key-env",
            "AD38_KEY",
        ],
    );
    assert!(o.status.success(), "{o:?}");
    // 55 letters and a space put the key's first 4 characters inside the 60-character cut.
    chat(
        data,
        "0000000001000-000",
        &format!("{} {KEY}", "a".repeat(55)),
    );
    let broken = chat(data, "0000000002000-000", "Cuộc có nháp hỏng");
    fs::write(broken.dir().join("draft.json"), "{ not json").unwrap();

    let o = ahw(data, &["assistant", "chats"]);
    let out = String::from_utf8_lossy(&o.stdout);
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success(), "{err}");
    for part in [&KEY[..4], KEY] {
        assert!(
            !out.contains(part) && !err.contains(part),
            "key part {part:?} printed: {out}{err}"
        );
    }
    assert!(
        out.lines().any(|l| l.starts_with("0000000001000-000\t")),
        "the chat after the damaged one is missing: {out}"
    );
}
