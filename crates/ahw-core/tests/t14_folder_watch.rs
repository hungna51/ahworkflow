//! T14: `folder_watch` turns each new file into a job once it settles.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ahw_core::engine::Engine;
use serde_json::json;

struct Setup {
    wf: tempfile::TempDir,
    src: tempfile::TempDir,
    dest: tempfile::TempDir,
}

fn setup() -> Setup {
    let (wf, src, dest) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let blocks = json!([
        { "id": "w", "kind": "folder_watch", "config": { "path": src.path() },
          "outputs": [{ "name": "file", "type": "file" }] },
        { "id": "out", "kind": "write_files", "config": { "dir": dest.path() },
          "inputs": [{ "name": "in", "type": "file" }] },
    ]);
    let doc = json!({ "schema_version": 1, "blocks": blocks,
        "wires": [{ "from": "w.file", "to": "out.in" }] });
    fs::write(wf.path().join("workflow.json"), doc.to_string()).unwrap();
    Setup { wf, src, dest }
}

/// Runs the engine on its own thread; it stops when the guard drops.
struct Running(Arc<AtomicBool>, Option<JoinHandle<()>>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
        if let Some(h) = self.1.take() {
            h.join().unwrap();
        }
    }
}

fn start(wf: &Path) -> Running {
    let engine = Engine::open(wf).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let s = Arc::clone(&stop);
    let handle = thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(Arc::new(engine).run(s)).unwrap();
    });
    let end = Instant::now() + Duration::from_secs(10);
    while !wf.join("state/engine.lock").exists() {
        assert!(Instant::now() < end, "engine did not start");
        thread::sleep(Duration::from_millis(20));
    }
    // The watcher starts just after the lock; give it time to look.
    thread::sleep(Duration::from_millis(500));
    Running(stop, Some(handle))
}

fn jobs(wf: &Path) -> Vec<PathBuf> {
    fs::read_dir(wf.join("workspaces/w"))
        .map(|d| d.map(|e| e.unwrap().path()).collect())
        .unwrap_or_default()
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn t14_01_files_there_at_start_make_no_job() {
    let s = setup();
    fs::write(s.src.path().join("old.txt"), "old").unwrap();
    let _run = start(s.wf.path());

    thread::sleep(Duration::from_secs(3));
    assert!(jobs(s.wf.path()).is_empty());

    // The watcher is live: a new file does make a job, the old one still not.
    fs::write(s.src.path().join("new.txt"), "new").unwrap();
    wait_until("the new file's job", || jobs(s.wf.path()).len() == 1);
    wait_until("the new file at the sink", || {
        s.dest.path().join("new.txt").exists()
    });
    assert!(!s.dest.path().join("old.txt").exists());
}

#[test]
fn t14_01_a_file_there_at_start_stays_ignored_when_written_to() {
    let s = setup();
    let old = s.src.path().join("old.txt");
    fs::write(&old, "old").unwrap();
    let _run = start(s.wf.path());

    // Written to after start: still the same old file, not a new one.
    fs::OpenOptions::new()
        .append(true)
        .open(&old)
        .unwrap()
        .write_all(b" more")
        .unwrap();
    thread::sleep(Duration::from_secs(4));
    assert!(jobs(s.wf.path()).is_empty());
}

#[test]
fn t14_02_a_new_file_makes_one_job_after_two_quiet_seconds() {
    let s = setup();
    let _run = start(s.wf.path());

    let mut f = fs::File::create(s.src.path().join("big.bin")).unwrap();
    let mut last_write = Instant::now();
    for _ in 0..6 {
        last_write = Instant::now();
        f.write_all(&[7; 1024]).unwrap();
        f.flush().unwrap();
        thread::sleep(Duration::from_millis(500));
        assert!(jobs(s.wf.path()).is_empty(), "job made while still written");
    }
    drop(f);
    wait_until("the job", || !jobs(s.wf.path()).is_empty());
    assert!(
        last_write.elapsed() >= Duration::from_secs(2),
        "did not wait to settle"
    );

    thread::sleep(Duration::from_secs(3));
    assert_eq!(jobs(s.wf.path()).len(), 1);
}

#[test]
fn t14_03_the_file_is_copied_into_the_job_and_the_original_stays() {
    let s = setup();
    let _run = start(s.wf.path());

    let original = s.src.path().join("f.txt");
    fs::write(&original, "payload").unwrap();
    // The name shows up while the copy still holds the file: wait for the text.
    wait_until("the whole file at the sink", || {
        fs::read_to_string(s.dest.path().join("f.txt")).is_ok_and(|t| t == "payload")
    });

    let jobs = jobs(s.wf.path());
    assert_eq!(jobs.len(), 1);
    let copied = jobs[0].join("in/file/f.txt");
    assert_eq!(fs::read_to_string(copied).unwrap(), "payload");
    assert_eq!(fs::read_to_string(&original).unwrap(), "payload");
}
