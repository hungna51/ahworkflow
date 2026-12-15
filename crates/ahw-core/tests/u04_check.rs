//! G6 U-04: `check` against a local server: newer or not, and every way it can fail.

#[path = "support/update_rig.rs"]
mod rig;

use std::net::TcpListener;
use std::time::Duration;

use ahw_core::update::{UpdateError, check};
use rig::{Keys, Route, Server, manifest_for, manifest_json};

const T: Duration = Duration::from_secs(5);

fn latest(version: &str) -> Route {
    let m = manifest_for(
        version,
        b"x",
        "https://example.invalid/setup.exe",
        &Keys::new(),
    );
    Route::Ok(manifest_json(&m).into_bytes())
}

#[test]
fn u04_newer_version_is_returned() {
    let s = Server::start(vec![("/latest.json", latest("0.1.1"))]);
    let m = check("0.1.0", &s.url("/latest.json"), T).unwrap().unwrap();
    assert_eq!(m.version, "0.1.1");
}

#[test]
fn u04_same_or_older_version_is_none() {
    let s = Server::start(vec![
        ("/same.json", latest("0.1.0")),
        ("/old.json", latest("0.0.9")),
    ]);
    assert_eq!(check("0.1.0", &s.url("/same.json"), T), Ok(None));
    assert_eq!(check("0.1.0", &s.url("/old.json"), T), Ok(None));
}

#[test]
fn u04_http_errors_are_typed() {
    let s = Server::start(vec![("/boom.json", Route::Status(500))]);
    assert_eq!(
        check("0.1.0", &s.url("/missing.json"), T),
        Err(UpdateError::Http(404))
    );
    assert_eq!(
        check("0.1.0", &s.url("/boom.json"), T),
        Err(UpdateError::Http(500))
    );
}

#[test]
fn u04_broken_content_is_a_manifest_error() {
    let s = Server::start(vec![
        ("/junk.json", Route::Ok(b"<html>not json</html>".to_vec())),
        ("/empty.json", Route::Ok(Vec::new())),
    ]);
    for p in ["/junk.json", "/empty.json"] {
        assert!(
            matches!(
                check("0.1.0", &s.url(p), T),
                Err(UpdateError::BadManifest(_))
            ),
            "{p}"
        );
    }
}

#[test]
fn u04_no_connection_is_a_network_error() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    // The listener is gone: nothing answers on this port.
    let r = check("0.1.0", &format!("http://127.0.0.1:{port}/latest.json"), T);
    assert!(matches!(r, Err(UpdateError::Network(_))), "{r:?}");
}

#[test]
fn u04_slow_server_times_out() {
    let s = Server::start(vec![(
        "/slow.json",
        Route::Slow(Duration::from_secs(3), b"{}".to_vec()),
    )]);
    let t0 = std::time::Instant::now();
    let r = check("0.1.0", &s.url("/slow.json"), Duration::from_millis(300));
    assert!(matches!(r, Err(UpdateError::Network(_))), "{r:?}");
    assert!(
        t0.elapsed() < Duration::from_secs(2),
        "did not wait for the slow answer"
    );
}

#[test]
fn u04_redirect_is_followed() {
    let s = Server::start(vec![
        ("/latest.json", Route::Redirect("/real.json".into())),
        ("/real.json", latest("0.2.0")),
    ]);
    let m = check("0.1.0", &s.url("/latest.json"), T).unwrap().unwrap();
    assert_eq!(m.version, "0.2.0");
    assert_eq!(s.hits("/real.json"), 1);
}
