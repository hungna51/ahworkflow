//! V37-01: one main window, checked with two real app processes. Locked tests, see docs/specs/G2-canvas/tests.md.

use std::path::Path;
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

fn start(home: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_ahw-app"))
        .env("USERPROFILE", home)
        .env("HOME", home)
        .spawn()
        .expect("start ahw-app")
}

/// Kills the first app even when an assertion fails.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn v37_01_a_second_start_brings_the_first_window_forward_and_exits_0() {
    let home = tempfile::tempdir().unwrap();
    let port_file = home.path().join("AHWorkflow").join("instance.port");
    let mut first = Running(start(home.path()));

    let deadline = Instant::now() + Duration::from_secs(60);
    let listening =
        || std::fs::read_to_string(&port_file).is_ok_and(|s| s.trim().parse::<u16>().is_ok());
    while !listening() {
        assert!(
            first.0.try_wait().unwrap().is_none(),
            "the first app exited early"
        );
        assert!(
            Instant::now() < deadline,
            "the first app never started listening"
        );
        sleep(Duration::from_millis(100));
    }

    let mut second = start(home.path());
    let deadline = Instant::now() + Duration::from_secs(20);
    let status = loop {
        if let Some(status) = second.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > deadline {
            let _ = second.kill();
            panic!("the second app kept running instead of handing over to the first");
        }
        sleep(Duration::from_millis(100));
    };
    assert_eq!(status.code(), Some(0));
    assert!(
        first.0.try_wait().unwrap().is_none(),
        "the first app is still running"
    );
}
