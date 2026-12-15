//! A-16 (docs/specs/G4-phong-ai-model/tests.md): a history of 3 jobs (100, 200, 300 input
//! tokens) averages 200; with no history the typed-in numbers are used; at most the 50 latest
//! jobs count; a failed job (no `AiFinal`) is not in the average.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use ahw_core::ai::cost::estimate;
use ahw_core::ai::models::{self, ModelEdit, Models};
use ahw_core::events::{self, Event, EventKind};
use serde_json::json;

const NOW: u64 = 1_800_000_000_000;

fn log(dir: &Path, time_ms: u64, job: &str, block: &str, kind: EventKind) {
    let event = Event {
        time_ms,
        job: job.to_owned(),
        block: block.to_owned(),
        kind,
    };
    events::append(dir, &event).unwrap();
}

fn call(tokens_in: u64, tokens_out: u64) -> EventKind {
    EventKind::AiCall {
        model: "m1".to_owned(),
        tokens_in,
        tokens_out,
        price_in: 1.0,
        price_out: 1.0,
        duration_ms: 5,
    }
}

/// A job of block `b` that ended with `AiFinal` (`done`) or failed.
fn job(dir: &Path, n: u64, tokens_in: u64, tokens_out: u64, done: bool) {
    let id = format!("j{n:03}");
    log(dir, NOW + n * 10, &id, "b", call(tokens_in, tokens_out));
    if done {
        log(
            dir,
            NOW + n * 10 + 1,
            &id,
            "b",
            EventKind::AiFinal { steps: 1 },
        );
    }
}

/// A workflow with `ai` blocks `b` and `c` on model m1 (price now 2 in, 10 out per million),
/// and a `manual_input` block that is not an `ai` block.
fn setup() -> (tempfile::TempDir, PathBuf, Models) {
    let dir = tempfile::tempdir().unwrap();
    let wf = dir.path().join("wf");
    fs::create_dir_all(&wf).unwrap();
    let doc = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
        { "id": "b", "kind": "ai", "config": { "model": "m1", "prompt": "x" } },
        { "id": "c", "kind": "ai", "config": { "model": "m1", "prompt": "y" } }
    ], "wires": [] });
    fs::write(wf.join("workflow.json"), doc.to_string()).unwrap();
    let list = Models::open(dir.path().join("models.json"));
    let mut def = models::blank();
    def.id = "m1".to_owned();
    def.name = "M1".to_owned();
    def.model_id = "x".to_owned();
    def.endpoint = "http://127.0.0.1:1/v1".to_owned();
    def.price_in = 2.0;
    def.price_out = 10.0;
    list.apply(ModelEdit::Insert { index: 0, def }).unwrap();
    (dir, wf, list)
}

#[test]
fn a16_01_three_jobs_average_200() {
    let (_dir, wf, list) = setup();
    job(&wf, 1, 100, 10, true);
    job(&wf, 2, 200, 20, true);
    job(&wf, 3, 300, 30, true);

    let e = estimate(&wf, &list, 1000, &BTreeMap::new()).unwrap();
    let b = e.blocks.iter().find(|x| x.block == "b").unwrap();
    assert_eq!(b.tokens_in, 200.0);
    assert_eq!(b.tokens_out, 20.0);
    assert_eq!(b.jobs, 3);
    assert_eq!(b.model, "m1");
    // 1000 jobs x (200 x 2 + 20 x 10) / 1e6, at today's price of m1.
    assert_eq!((b.usd_month * 1e4).round() / 1e4, 0.6);
    // Only `ai` blocks are listed.
    let ids: Vec<&str> = e.blocks.iter().map(|x| x.block.as_str()).collect();
    assert_eq!(ids, ["b", "c"]);
}

#[test]
fn a16_02_no_history_uses_the_typed_numbers() {
    let (_dir, wf, list) = setup();
    job(&wf, 1, 100, 10, true);
    let overrides = BTreeMap::from([("c".to_owned(), (500, 50))]);

    let e = estimate(&wf, &list, 100, &overrides).unwrap();
    let c = e.blocks.iter().find(|x| x.block == "c").unwrap();
    assert_eq!((c.tokens_in, c.tokens_out, c.jobs), (500.0, 50.0, 0));
    // 100 x (500 x 2 + 50 x 10) / 1e6 = 0.15; b: 100 x (100 x 2 + 10 x 10) / 1e6 = 0.03.
    assert_eq!((c.usd_month * 1e4).round() / 1e4, 0.15);
    assert_eq!((e.total * 1e4).round() / 1e4, 0.18);

    // A typed number never replaces history.
    let b_over = BTreeMap::from([("b".to_owned(), (9999, 9999))]);
    let e = estimate(&wf, &list, 100, &b_over).unwrap();
    let b = e.blocks.iter().find(|x| x.block == "b").unwrap();
    assert_eq!((b.tokens_in, b.jobs), (100.0, 1));

    // No history and nothing typed: zero.
    let e = estimate(&wf, &list, 100, &BTreeMap::new()).unwrap();
    let c = e.blocks.iter().find(|x| x.block == "c").unwrap();
    assert_eq!((c.tokens_in, c.usd_month), (0.0, 0.0));
}

#[test]
fn a16_03_only_the_50_latest_jobs() {
    let (_dir, wf, list) = setup();
    for n in 0..60 {
        job(&wf, n, n, 0, true);
    }
    let e = estimate(&wf, &list, 1, &BTreeMap::new()).unwrap();
    let b = e.blocks.iter().find(|x| x.block == "b").unwrap();
    assert_eq!(b.jobs, 50);
    // Jobs 10 to 59: (10 + 59) / 2.
    assert_eq!(b.tokens_in, 34.5);
}

#[test]
fn a16_04_failed_jobs_are_left_out() {
    let (_dir, wf, list) = setup();
    job(&wf, 1, 100, 0, true);
    job(&wf, 2, 9000, 0, false);
    job(&wf, 3, 300, 0, true);
    // A job that retried: both attempts' tokens count, it ended with `AiFinal`.
    log(&wf, NOW + 100, "j090", "b", call(150, 0));
    job(&wf, 90, 50, 0, true);

    let e = estimate(&wf, &list, 1, &BTreeMap::new()).unwrap();
    let b = e.blocks.iter().find(|x| x.block == "b").unwrap();
    assert_eq!(b.jobs, 3);
    // (100 + 300 + 200) / 3.
    assert_eq!(b.tokens_in, 200.0);
}
