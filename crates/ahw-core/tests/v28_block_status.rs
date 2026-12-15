//! V28: what the Inspector's status tab reads of one block: its state, its
//! queue and its own event log.

use std::fs;
use std::path::PathBuf;

use ahw_core::engine::{BlockState, Engine};
use ahw_core::events::{self, Event, EventKind};
use ahw_core::snapshot::{self, LOG_LINES};

fn workflow(name: &str) -> tempfile::TempDir {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    let tmp = tempfile::tempdir().unwrap();
    fs::copy(src.join("workflow.json"), tmp.path().join("workflow.json")).unwrap();
    tmp
}

#[test]
fn v28_01_block_gives_the_pause_reason_and_the_queue_head_first() {
    let tmp = workflow("5-broken");
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    let first = engine.trigger("src", Some("x"), None).unwrap();
    engine.step().unwrap();
    assert!(engine.step().is_err()); // `c` fails and pauses
    engine.pause("after").unwrap();

    let c = snapshot::block(wf, "c").unwrap();
    match &c.state {
        BlockState::PausedError { error } => assert!(error.contains("no matching overload")),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        c.queued.first(),
        Some(&first),
        "failed job is back in front"
    );
    assert!(c.inflight.is_empty());
    assert_eq!(
        snapshot::block(wf, "after").unwrap().state,
        BlockState::PausedManual
    );
    let src = snapshot::block(wf, "src").unwrap();
    assert_eq!(src.state, BlockState::Running);
    assert!(src.queued.is_empty());
}

#[test]
fn v28_03_block_log_keeps_only_this_block_newest_500_oldest_first() {
    let tmp = tempfile::tempdir().unwrap();
    let wf = tmp.path();
    for i in 0..600u64 {
        // Two jobs interleaved, plus another block's lines to leave out.
        let job = if i % 2 == 0 { "01A" } else { "01B.1" };
        events::append(wf, &ev(i, job, "c", EventKind::Queued)).unwrap();
        events::append(wf, &ev(i, job, "other", EventKind::Started)).unwrap();
    }
    fs::create_dir_all(wf.join("runs").join("01C")).unwrap(); // no log yet

    let log = snapshot::block_log(wf, "c").unwrap();
    assert_eq!(log.len(), LOG_LINES);
    assert!(log.iter().all(|e| e.block == "c"));
    let times: Vec<u64> = log.iter().map(|e| e.time_ms).collect();
    assert_eq!(times, (100..600).collect::<Vec<_>>());

    let none = tempfile::tempdir().unwrap();
    assert!(snapshot::block_log(none.path(), "c").unwrap().is_empty());
}

fn ev(time_ms: u64, job: &str, block: &str, kind: EventKind) -> Event {
    Event {
        time_ms,
        job: job.into(),
        block: block.into(),
        kind,
    }
}
