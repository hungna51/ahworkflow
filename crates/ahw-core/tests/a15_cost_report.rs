//! A-15 (docs/specs/G4-phong-ai-model/tests.md): the real cost is the logged tokens times the
//! unit prices logged with them (checked against built numbers, rounded to 4 places); the
//! "today / 7 days / all" ranges keep the right events; a later price change of the model
//! leaves the cost of old runs as it was.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use ahw_core::ai::cost::{Cost, cost_report};
use ahw_core::ai::models::{self, ModelEdit, Models};
use ahw_core::events::{self, Event, EventKind};

const DAY: u64 = 86_400_000;
/// Real time, since a log last written before a range start is not opened.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

fn round4(x: f64) -> f64 {
    (x * 1e4).round() / 1e4
}

#[allow(clippy::too_many_arguments)]
fn call(
    dir: &Path,
    time_ms: u64,
    job: &str,
    block: &str,
    model: &str,
    t: (u64, u64),
    p: (f64, f64),
) {
    let kind = EventKind::AiCall {
        model: model.to_owned(),
        tokens_in: t.0,
        tokens_out: t.1,
        price_in: p.0,
        price_out: p.1,
        duration_ms: 5,
    };
    let event = Event {
        time_ms,
        job: job.to_owned(),
        block: block.to_owned(),
        kind,
    };
    events::append(dir, &event).unwrap();
}

/// j1 (now): b on m1, c on m2. j2 (3 days ago): b on m1. j3 (10 days ago): b on m1.
fn history(dir: &Path) {
    call(dir, now() - 1000, "j1", "b", "m1", (1000, 500), (3.0, 15.0));
    call(dir, now() - 900, "j1", "c", "m2", (2000, 200), (0.5, 1.5));
    let other = Event {
        time_ms: now() - 800,
        job: "j1".to_owned(),
        block: "b".to_owned(),
        kind: EventKind::AiFinal { steps: 1 },
    };
    events::append(dir, &other).unwrap();
    call(
        dir,
        now() - 3 * DAY,
        "j2",
        "b",
        "m1",
        (4000, 0),
        (3.0, 15.0),
    );
    call(
        dir,
        now() - 10 * DAY,
        "j3",
        "b",
        "m1",
        (1_000_000, 0),
        (3.0, 15.0),
    );
}

fn usd(c: Option<&Cost>) -> f64 {
    round4(c.expect("a cost line").usd)
}

#[test]
fn a15_01_cost_is_tokens_times_logged_prices() {
    let dir = tempfile::tempdir().unwrap();
    history(dir.path());

    let r = cost_report(dir.path(), 0).unwrap();
    // m1: 1_005_000 in x 3 + 500 out x 15, per million = 3.015 + 0.0075.
    assert_eq!(usd(r.by_model.get("m1")), 3.0225);
    // m2: 2000 x 0.5 + 200 x 1.5, per million = 0.001 + 0.0003.
    assert_eq!(usd(r.by_model.get("m2")), 0.0013);
    assert_eq!(usd(r.by_block.get("b")), 3.0225);
    assert_eq!(usd(r.by_block.get("c")), 0.0013);
    assert_eq!(round4(r.total.usd), 3.0238);
    assert_eq!(r.total.tokens_in, 1_007_000);
    assert_eq!(r.total.tokens_out, 700);
    assert_eq!(r.by_model["m1"].tokens_in, 1_005_000);
    assert_eq!(r.by_model["m1"].tokens_out, 500);
}

#[test]
fn a15_02_ranges_keep_the_right_events() {
    let dir = tempfile::tempdir().unwrap();
    history(dir.path());

    // "today": since 2 hours ago keeps only j1.
    let today = cost_report(dir.path(), now() - 2 * 3_600_000).unwrap();
    assert_eq!(today.total.tokens_in, 3000);
    assert_eq!(round4(today.total.usd), 0.0118);

    // "7 days" keeps j1 and j2, not j3.
    let week = cost_report(dir.path(), now() - 7 * DAY).unwrap();
    assert_eq!(week.total.tokens_in, 7000);
    assert_eq!(week.by_block["b"].tokens_in, 5000);

    // "all" keeps everything.
    let all = cost_report(dir.path(), 0).unwrap();
    assert_eq!(all.total.tokens_in, 1_007_000);
}

#[test]
fn a15_03_a_later_price_change_leaves_old_costs() {
    let dir = tempfile::tempdir().unwrap();
    let wf = dir.path().join("wf");
    fs::create_dir_all(&wf).unwrap();
    history(&wf);
    let list = Models::open(dir.path().join("models.json"));
    let mut def = models::blank();
    def.id = "m1".to_owned();
    def.name = "M1".to_owned();
    def.model_id = "x".to_owned();
    def.endpoint = "http://127.0.0.1:1/v1".to_owned();
    def.price_in = 3.0;
    def.price_out = 15.0;
    list.apply(ModelEdit::Insert {
        index: 0,
        def: def.clone(),
    })
    .unwrap();
    let before = cost_report(&wf, 0).unwrap();

    def.price_in = 300.0;
    def.price_out = 1500.0;
    list.apply(ModelEdit::Replace(def)).unwrap();
    let after = cost_report(&wf, 0).unwrap();

    assert_eq!(before, after);
    assert_eq!(round4(after.total.usd), 3.0238);
}

#[test]
fn a15_04_no_runs_is_zero() {
    let dir = tempfile::tempdir().unwrap();
    let r = cost_report(dir.path(), 0).unwrap();
    assert!(r.by_model.is_empty() && r.by_block.is_empty());
    assert_eq!(r.total, Cost::default());
}
