//! Locked tests T3 (docs/specs/G1-engine/tests.md).

use std::fs;
use std::io::{self, Write};

use ahw_core::store::{EngineLock, Queue, StoreError, write_atomic, write_atomic_with};

#[test]
fn t3_01_atomic_write_never_leaves_partial_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.json");

    write_atomic(&path, b"old").unwrap();
    let err = write_atomic_with(&path, |f| {
        f.write_all(b"new-but-")?;
        Err(io::Error::other("simulated crash mid-write"))
    })
    .unwrap_err();
    assert_eq!(err.to_string(), "simulated crash mid-write");
    assert_eq!(fs::read(&path).unwrap(), b"old");
    assert_eq!(
        fs::read_dir(dir.path()).unwrap().count(),
        1,
        "temp file left"
    );

    // A temp file left by a killed process never shadows the target.
    fs::write(dir.path().join("state.json.tmp"), b"half").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"old");

    write_atomic(&path, b"new").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"new");
}

#[test]
fn t3_02_queue_keeps_push_order_across_reopen() {
    let wf = tempfile::tempdir().unwrap();
    let q = Queue::open(wf.path(), "b1").unwrap();
    for job in ["01C", "01A", "01B"] {
        q.push(job, job.as_bytes()).unwrap();
    }
    drop(q);

    let q = Queue::open(wf.path(), "b1").unwrap();
    assert_eq!(q.jobs().unwrap(), ["01C", "01A", "01B"]);
    q.push("01D", b"01D").unwrap();
    assert_eq!(q.jobs().unwrap(), ["01C", "01A", "01B", "01D"]);
}

#[test]
fn t3_03_take_moves_to_inflight_and_return_goes_to_front() {
    let wf = tempfile::tempdir().unwrap();
    let q = Queue::open(wf.path(), "b1").unwrap();
    for job in ["j1", "j2", "j3"] {
        q.push(job, format!("data-{job}").as_bytes()).unwrap();
    }

    let (job, data) = q.take().unwrap().unwrap();
    assert_eq!((job.as_str(), data.as_slice()), ("j1", &b"data-j1"[..]));
    assert_eq!(q.jobs().unwrap(), ["j2", "j3"]);
    assert_eq!(q.inflight().unwrap(), ["j1"]);

    q.return_front("j1").unwrap();
    assert!(q.inflight().unwrap().is_empty());
    assert_eq!(q.jobs().unwrap(), ["j1", "j2", "j3"]);

    // Twice in a row still lands at the very front, and data survives.
    let (job, _) = q.take().unwrap().unwrap();
    q.take().unwrap().unwrap();
    q.return_front(&job).unwrap();
    assert_eq!(q.jobs().unwrap(), ["j1", "j3"]);
    assert_eq!(q.take().unwrap().unwrap().1, b"data-j1");

    let empty = Queue::open(wf.path(), "b2").unwrap();
    assert!(empty.take().unwrap().is_none());
}

#[test]
fn t3_04_second_engine_gets_lock_error_and_leaves_queue_alone() {
    let wf = tempfile::tempdir().unwrap();
    let q = Queue::open(wf.path(), "b1").unwrap();
    q.push("j1", b"x").unwrap();
    q.push("j2", b"y").unwrap();

    let first = EngineLock::acquire(wf.path()).unwrap();
    let second = EngineLock::acquire(wf.path());
    assert!(
        matches!(second, Err(StoreError::Locked(ref p)) if p.ends_with("state/engine.lock")),
        "{second:?}"
    );
    assert!(second.unwrap_err().to_string().contains("engine.lock"));
    assert_eq!(q.jobs().unwrap(), ["j1", "j2"]);
    assert!(q.inflight().unwrap().is_empty());

    drop(first);
    EngineLock::acquire(wf.path()).expect("lock is free once the first engine stops");
}
