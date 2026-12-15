//! E-23 (docs/specs/G5-khung-plugin-tro-ly/g5a-tests.md): `ahw purge`, `ahw actions` and
//! `ahw key status` give the same answers as the library. Every process uses
//! `AHW_SECRETS=memory`, so nothing touches the Windows Credential Manager.

use std::fs;
use std::process::{Command, Output};

use ahw_core::actions::{Action, ActionLog, Actor, Filter};
use ahw_core::ai::models::{ModelDef, ModelKind, Models};
use ahw_core::command::add_model;
use ahw_core::events;
use ahw_core::retention::plan;

#[path = "support/retention.rs"]
#[allow(dead_code)]
mod rig;
use rig::Home;

const VAR: &str = "AHW_E23_KEY_VAR";
const KEY: &str = "sk-e23-secret-value";

fn ahw(h: &Home, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ahw"))
        .env("AHW_DATA_DIR", h.root())
        .env("AHW_SECRETS", "memory")
        .env_remove(VAR)
        .args(args)
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn all(o: &Output) -> String {
    format!("{}{}", out(o), String::from_utf8_lossy(&o.stderr))
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

/// Two jobs far older than 30 days (the CLI reads the real clock) and one that is not.
fn jobs(h: &Home) {
    let ev = |job: &str, time_ms: u64| events::Event {
        time_ms,
        job: job.into(),
        block: "a".into(),
        kind: events::EventKind::Finished,
    };
    for (job, body) in [("OLD1", "12345"), ("OLD2", "1234567")] {
        events::append(&h.wf(), &ev(job, 1000)).unwrap();
        let dir = h.wf().join("workspaces/a").join(job);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("out.txt"), body).unwrap();
    }
    events::append(&h.wf(), &ev("FRESH", now_ms())).unwrap();
}

#[test]
fn e23_purge_without_yes_prints_the_plan_and_removes_nothing_with_yes_removes_exactly_it() {
    let h = Home::new();
    jobs(&h);
    let expected = plan(h.root(), now_ms(), 30).unwrap();
    assert_eq!(expected.jobs.len(), 2, "the rig has two old jobs");

    let o = ahw(&h, &["purge", "30"]);
    assert!(o.status.success(), "{}", all(&o));
    let text = out(&o);
    for i in &expected.jobs {
        let line = format!(
            "{}/{}\t{} bytes\t{} files",
            i.workflow, i.job, i.bytes, i.files
        );
        assert!(text.contains(&line), "{line} not in {text}");
    }
    assert!(
        text.contains(&format!(
            "{} jobs, {} bytes older than 30 days",
            expected.jobs.len(),
            expected.total_bytes
        )),
        "{text}"
    );
    assert!(text.contains("nothing was removed"), "{text}");
    for item in &expected.jobs {
        assert!(
            item.paths.iter().all(|p| p.exists()),
            "{} untouched",
            item.job
        );
    }

    let o = ahw(&h, &["purge", "30", "--yes"]);
    assert!(o.status.success(), "{}", all(&o));
    assert!(
        out(&o).contains("moved: 2, skipped: 0, failed: 0"),
        "{}",
        out(&o)
    );
    for item in &expected.jobs {
        assert!(item.paths.iter().all(|p| !p.exists()), "{} moved", item.job);
    }
    assert!(
        events::log_path(&h.wf(), "FRESH").exists(),
        "a job inside the 30 days stays"
    );
    assert!(
        plan(h.root(), now_ms(), 30).unwrap().jobs.is_empty(),
        "nothing is left to clean"
    );
    // The same command in the action log, as the user.
    let log = ActionLog::open(h.root()).read(&Filter::default());
    assert!(
        log.iter()
            .any(|a| a.command == "purge" && a.by == Actor::User && a.ok),
        "{log:?}"
    );
}

#[test]
fn e23_actions_prints_the_same_lines_as_the_log() {
    let h = Home::new();
    let log = ActionLog::open(h.root());
    // 2026-12-13 23:30:00 UTC: `ahw actions` shows UTC.
    let at = 1_797_204_600_000;
    for (by, cmd, target, summary, ok) in [
        (Actor::User, "add_block", "workflow/a", "thêm khối", true),
        (Actor::Assistant, "set_key", "key/m1", "đặt khóa", true),
        (Actor::User, "undo", "workflow/a", "hoàn tác", false),
    ] {
        let a = Action {
            time_ms: at,
            ok,
            ..Action::now(by, cmd, target, summary)
        };
        log.record(&a).unwrap();
    }
    let line = |a: &Action| {
        let when = chrono::DateTime::from_timestamp_millis(a.time_ms as i64).unwrap();
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            when.format("%Y-%m-%d %H:%M:%S"),
            a.by.as_str(),
            a.command,
            a.target,
            if a.ok { "ok" } else { "failed" },
            a.summary
        )
    };

    let o = ahw(&h, &["actions"]);
    assert!(o.status.success(), "{}", all(&o));
    let want: Vec<String> = log.read(&Filter::default()).iter().map(line).collect();
    assert_eq!(want.len(), 3);
    assert_eq!(out(&o).lines().collect::<Vec<_>>(), want);
    assert!(out(&o).starts_with("2026-12-13 23:30:00\tuser\tundo\t"));

    for (arg, by) in [("user", Actor::User), ("assistant", Actor::Assistant)] {
        let o = ahw(&h, &["actions", arg]);
        let want: Vec<String> = log
            .read(&Filter {
                by: Some(by),
                ..Filter::default()
            })
            .iter()
            .map(line)
            .collect();
        assert_eq!(out(&o).lines().collect::<Vec<_>>(), want, "{arg}");
    }
    // Not a filter: usage, exit code 2.
    assert_eq!(ahw(&h, &["actions", "robot"]).status.code(), Some(2));
}

#[test]
fn e23_key_status_names_the_source_and_never_prints_the_value() {
    let h = Home::new();
    let def = ModelDef {
        id: "m1".into(),
        name: "M1".into(),
        kind: ModelKind::OpenAi,
        model_id: "x".into(),
        endpoint: String::new(),
        key_env: VAR.into(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 1000,
        max_parallel: 1,
    };
    add_model(&Models::open(h.root().join("models.json")), def).unwrap();

    let o = ahw(&h, &["key", "status", "m1"]);
    assert!(o.status.success(), "{}", all(&o));
    assert_eq!(out(&o).trim(), "missing");

    let o = Command::new(env!("CARGO_BIN_EXE_ahw"))
        .env("AHW_DATA_DIR", h.root())
        .env("AHW_SECRETS", "memory")
        .env(VAR, KEY)
        .args(["key", "status", "m1"])
        .output()
        .unwrap();
    assert_eq!(out(&o).trim(), format!("env {VAR}"));
    assert!(!all(&o).contains(KEY), "the value is never printed");

    // Nothing in the data folder holds the value either.
    let mut stack = vec![h.root().to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let body = fs::read_to_string(&p).unwrap_or_default();
                assert!(!body.contains(KEY), "{}", p.display());
            }
        }
    }
}
