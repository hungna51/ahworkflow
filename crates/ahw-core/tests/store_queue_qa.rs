//! QA edge cases for the store (issue #9), beyond the locked T3 set.

use ahw_core::store::Queue;

#[test]
fn queue_order_is_numeric_past_ten_jobs() {
    let wf = tempfile::tempdir().unwrap();
    let q = Queue::open(wf.path(), "b1").unwrap();
    let jobs: Vec<String> = (0..12).map(|i| format!("j{i:02}")).collect();
    for job in &jobs {
        q.push(job, job.as_bytes()).unwrap();
    }
    // seq 10 and 11 must not sort before seq 2 (numeric, not lexical order).
    assert_eq!(q.jobs().unwrap(), jobs);

    // Returned jobs go back in their original order; reopen keeps it.
    let (a, _) = q.take().unwrap().unwrap();
    let (b, _) = q.take().unwrap().unwrap();
    q.return_front(&b).unwrap();
    q.return_front(&a).unwrap();
    q.push("tail", b"t").unwrap();
    drop(q);

    let q = Queue::open(wf.path(), "b1").unwrap();
    let mut want = jobs.clone();
    want.push("tail".into());
    assert_eq!(q.jobs().unwrap(), want);
}

#[test]
fn return_below_seq_zero_stays_in_front_across_reopen() {
    let wf = tempfile::tempdir().unwrap();
    let q = Queue::open(wf.path(), "b1").unwrap();
    q.push("x", b"x").unwrap();
    q.take().unwrap().unwrap();
    q.push("y", b"y").unwrap(); // queue empty, so y gets seq 0
    q.return_front("x").unwrap(); // x gets seq -1
    q.push("z", b"z").unwrap();
    drop(q);

    let q = Queue::open(wf.path(), "b1").unwrap();
    assert_eq!(q.jobs().unwrap(), ["x", "y", "z"]);
}

#[test]
fn job_id_with_underscore_round_trips() {
    let wf = tempfile::tempdir().unwrap();
    let q = Queue::open(wf.path(), "b1").unwrap();
    q.push("a_b", b"x").unwrap();
    let (job, data) = q.take().unwrap().unwrap();
    assert_eq!((job.as_str(), data.as_slice()), ("a_b", &b"x"[..]));
    q.return_front("a_b").unwrap();
    assert_eq!(q.jobs().unwrap(), ["a_b"]);
}
