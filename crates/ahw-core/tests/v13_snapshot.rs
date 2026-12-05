//! V13: what the UI reads of a workflow: block states, queue sizes, the job
//! list, a job's log and the structured job report.

use std::fs;
use std::path::{Path, PathBuf};

use ahw_core::engine::{BlockState, Engine};
use ahw_core::events::{self, Event, EventKind};
use ahw_core::report::{self, JobReport};
use ahw_core::snapshot::{self, BlockStatus};
use ahw_core::store::{EngineLock, Queue};

/// A temp workflow folder holding `examples/<name>/workflow.json`.
fn workflow(name: &str) -> tempfile::TempDir {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    let tmp = tempfile::tempdir().unwrap();
    fs::copy(src.join("workflow.json"), tmp.path().join("workflow.json")).unwrap();
    tmp
}

fn status<'a>(all: &'a [BlockStatus], id: &str) -> &'a BlockStatus {
    all.iter().find(|b| b.id == id).unwrap()
}

#[test]
fn v13_01_block_states_match_block_state() {
    let tmp = workflow("5-broken");
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    engine.trigger("src", Some("x"), None).unwrap();
    engine.step().unwrap();
    assert!(engine.step().is_err()); // `c` fails and pauses
    engine.pause("after").unwrap();

    let all = snapshot::blocks(wf).unwrap();
    let ids: Vec<&str> = all.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(ids, ["src", "c", "after"]);
    assert_eq!(status(&all, "src").state, BlockState::Running);
    assert_eq!(status(&all, "after").state, BlockState::PausedManual);
    match &status(&all, "c").state {
        BlockState::PausedError { error } => assert!(error.contains("no matching overload")),
        other => panic!("{other:?}"),
    }
    for b in &all {
        assert_eq!(b.state, engine.block_state(&b.id).unwrap());
    }
}

#[test]
fn v13_02_counts_queued_and_inflight_jobs_apart() {
    let tmp = workflow("1-chain");
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    for t in ["1", "2", "3"] {
        engine.trigger("src", Some(t), None).unwrap();
    }
    Queue::open(wf, "src").unwrap().take().unwrap().unwrap();

    let all = snapshot::blocks(wf).unwrap();
    assert_eq!(
        (status(&all, "src").queued, status(&all, "src").inflight),
        (2, 1)
    );
    assert_eq!(
        (status(&all, "a").queued, status(&all, "a").inflight),
        (0, 0)
    );
}

#[test]
fn v13_03_job_list_pages_of_200_newest_first() {
    let tmp = workflow("1-chain");
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    let mut made: Vec<String> = (0..450)
        .map(|_| engine.trigger("src", Some("x"), None).unwrap())
        .collect();
    // A child job's log is not a job of its own in the list.
    fs::create_dir_all(wf.join("runs").join(format!("{}.1", made[0]))).unwrap();

    let mut seen = Vec::new();
    let mut before: Option<String> = None;
    let mut sizes = Vec::new();
    loop {
        let page = snapshot::jobs(wf, before.as_deref()).unwrap();
        sizes.push((page.jobs.len(), page.more));
        before = page.jobs.last().cloned();
        seen.extend(page.jobs);
        if !page.more {
            break;
        }
    }
    assert_eq!(sizes, [(200, true), (200, true), (50, false)]);
    made.sort_unstable_by(|a, b| b.cmp(a));
    assert_eq!(seen, made);
}

#[test]
fn v13_03_empty_workflow_has_no_jobs() {
    let tmp = workflow("1-chain");
    let page = snapshot::jobs(tmp.path(), None).unwrap();
    assert!(page.jobs.is_empty() && !page.more);
}

#[test]
fn v13_04_log_keeps_the_newest_500_lines_and_skips_cut_ones() {
    let tmp = workflow("1-chain");
    let wf = tmp.path();
    for i in 0..600 {
        let block = format!("b{i}");
        events::append(wf, &Event::now("J", block, EventKind::Queued)).unwrap();
    }
    // Cut a line in the middle of the file, mid-character too.
    let path = events::log_path(wf, "J");
    let text = fs::read_to_string(&path).unwrap();
    let mut lines: Vec<Vec<u8>> = text.lines().map(|l| l.as_bytes().to_vec()).collect();
    lines[550] = b"{\"time_ms\":1,\"job\":\"J\",\"blo\xC3".to_vec();
    fs::write(&path, lines.join(&b'\n')).unwrap();

    let log = snapshot::log(wf, "J").unwrap();
    assert_eq!(log.len(), 500);
    assert_eq!(log[0].block, "b99");
    assert_eq!(log.last().unwrap().block, "b599");
    assert!(!log.iter().any(|e| e.block == "b550"));
}

#[test]
fn v13_05_structured_report_carries_what_ahw_job_prints() {
    let tmp = workflow("4-split-gather");
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    let job = engine.trigger("src", Some(r#"["a","b"]"#), None).unwrap();
    engine.step().unwrap();
    engine.step().unwrap();

    let child = |n: u32| JobReport {
        job: format!("{job}.{n}"),
        passed: vec![],
        waiting: vec![("p".to_owned(), BlockState::Running)],
        children: vec![],
    };
    let want = JobReport {
        job: job.clone(),
        passed: vec!["src".to_owned(), "s".to_owned()],
        waiting: vec![],
        children: vec![child(1), child(2)],
    };
    assert_eq!(report::job(wf, &job).unwrap(), want);
    assert_eq!(
        report::render(wf, &job).unwrap(),
        format!(
            "{job}: passed src, s; no block waiting\n  {job}.1: passed nothing yet; at `p`\n  {job}.2: passed nothing yet; at `p`\n"
        )
    );

    let tmp = workflow("5-broken");
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    let job = engine.trigger("src", Some("x"), None).unwrap();
    engine.step().unwrap();
    assert!(engine.step().is_err());
    let r = report::job(wf, &job).unwrap();
    assert_eq!(r.passed, ["src"]);
    let [(block, BlockState::PausedError { error })] = r.waiting.as_slice() else {
        panic!("{r:?}");
    };
    assert_eq!(block, "c");
    assert!(
        report::render(wf, &job)
            .unwrap()
            .contains(&format!("at `c`, paused: {error}"))
    );
    assert!(report::job(wf, "nope").is_err());
}

#[test]
fn v13_06_snapshot_reads_without_a_running_engine() {
    let tmp = workflow("1-chain");
    let wf: &Path = tmp.path();
    let job = Engine::open(wf)
        .unwrap()
        .trigger("src", Some("x"), None)
        .unwrap();
    // No engine at all, then with another engine holding the lock.
    for locked in [false, true] {
        let _lock = locked.then(|| EngineLock::acquire(wf).unwrap());
        assert_eq!(status(&snapshot::blocks(wf).unwrap(), "src").queued, 1);
        assert_eq!(
            snapshot::jobs(wf, None).unwrap().jobs,
            std::slice::from_ref(&job)
        );
        assert_eq!(snapshot::log(wf, &job).unwrap().len(), 1);
        assert_eq!(report::job(wf, &job).unwrap().waiting.len(), 1);
    }
}
