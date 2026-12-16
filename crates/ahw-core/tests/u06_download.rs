//! G6 U-06: `download` leaves a whole file or nothing.

#[path = "support/update_rig.rs"]
mod rig;

use std::time::Duration;

use ahw_core::update::{UpdateError, download};
use rig::{Keys, Route, Server, manifest_for};

fn files_in(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir).map(|d| d.count()).unwrap_or(0)
}

#[test]
fn u06_whole_download_lands_in_the_directory() {
    let body: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    let s = Server::start(vec![("/setup.exe", Route::Ok(body.clone()))]);
    let m = manifest_for("0.1.1", &body, &s.url("/setup.exe"), &Keys::new());
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("a").join("b"); // does not exist yet
    let p = download(&m, &target).unwrap();
    assert_eq!(p.parent().unwrap(), target);
    assert_eq!(std::fs::read(&p).unwrap(), body);
    assert_eq!(s.hits("/setup.exe"), 1);
}

#[test]
fn u06_cut_transfer_leaves_no_file() {
    let s = Server::start(vec![("/setup.exe", Route::Cut(vec![7u8; 50_000]))]);
    let m = manifest_for("0.1.1", b"whole", &s.url("/setup.exe"), &Keys::new());
    let dir = tempfile::tempdir().unwrap();
    let r = download(&m, dir.path());
    assert!(r.is_err(), "{r:?}");
    assert_eq!(files_in(dir.path()), 0, "a partial file was left behind");
}

#[test]
fn u06_not_found_is_typed_and_leaves_no_file() {
    let s = Server::start(vec![]);
    let m = manifest_for("0.1.1", b"x", &s.url("/setup.exe"), &Keys::new());
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(download(&m, dir.path()), Err(UpdateError::Http(404)));
    assert_eq!(files_in(dir.path()), 0);
}

#[test]
fn u06_no_connection_leaves_no_file() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let m = manifest_for(
        "0.1.1",
        b"x",
        &format!("http://127.0.0.1:{port}/setup.exe"),
        &Keys::new(),
    );
    let dir = tempfile::tempdir().unwrap();
    let r = download(&m, dir.path());
    assert!(matches!(r, Err(UpdateError::Network(_))), "{r:?}");
    assert_eq!(files_in(dir.path()), 0);
    let _ = Duration::ZERO;
}
