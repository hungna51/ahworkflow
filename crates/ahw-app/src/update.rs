//! Update controller: what the app does about a new version. No Dioxus here, so
//! it is tested alone; the Settings page and the bell only read its state.
//! See `docs/specs/G6-cap-nhat-tu-dong/plan.md` section 3.
//!
//! G6 step 7: every body is `todo!()` so the locked tests below compile and fail.
#![allow(dead_code, unused_variables)] // removed when T4 and T5 wire this up

use std::path::PathBuf;
use std::time::Duration;

use ahw_core::settings::Settings;
use ahw_core::update::{InstallCommand, Manifest};
use dioxus::prelude::*;

use crate::settings::Edit;
use crate::strings::t;

/// What the Settings page needs to draw the "Cập nhật" page; the controller makes it.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct UpdateView {
    /// The status line (`Updater::status_text`).
    pub status: String,
    /// A newer version that can be installed, if any: the "Cập nhật" button shows then.
    pub available: Option<String>,
    pub downloading: bool,
}

/// The page reads its view from this context; without it the page shows "nothing new".
#[derive(Clone, Copy)]
pub struct UpdateCtx(pub Signal<UpdateView>);

/// Version line, auto-check switch, "Kiểm tra ngay", and "Cập nhật" when there is a newer version.
#[component]
pub fn UpdatePage(settings: Settings, on_change: EventHandler<Edit>) -> Element {
    rsx! {
        div { "data-role": "update-page",
            p { "data-role": "update-version", "{t(\"update.version\")}: {env!(\"CARGO_PKG_VERSION\")}" }
        }
    }
}

pub struct Config {
    /// The version this app is (`CARGO_PKG_VERSION`).
    pub current: String,
    /// Where `latest.json` is.
    pub manifest_url: String,
    /// Base64 line of the minisign public key.
    pub pubkey: String,
    /// Where downloads wait (`%TEMP%\ahw-update`).
    pub dir: PathBuf,
    pub timeout: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Idle,
    Checking,
    /// A manual check found nothing newer.
    UpToDate,
    Available(Manifest),
    Downloading(Manifest),
    /// Downloaded and verified: ready to install.
    Ready(Manifest),
    /// Vietnamese text, ready to show.
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// A newer version exists (announced once per version).
    NewVersion(String),
    /// The app now runs a newer version than last time (announced once).
    Updated(String),
}

/// What the app can ask about running work, and how it stops it.
pub trait Host {
    fn busy(&self) -> bool;
    /// `Shutdown::begin` on every host.
    fn stop_all(&self);
}

/// Starts the detached install command.
pub trait Runner {
    fn launch(&self, cmd: &InstallCommand);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Install {
    /// Nothing is downloaded and verified yet.
    NothingReady,
    /// A workflow is running and the user has not agreed to stop it yet.
    NeedsStop,
    Launched,
}

/// A download that can run on another thread; the controller knows it is under way.
pub struct DownloadJob {
    manifest: Manifest,
    dir: PathBuf,
    pubkey: String,
}

pub struct DownloadResult {
    manifest: Manifest,
    outcome: Result<ahw_core::update::Verified, String>,
}

impl DownloadJob {
    /// Blocking: download, then verify. Touches no controller state.
    pub fn run(self) -> DownloadResult {
        todo!("G6 T5")
    }
}

pub struct Updater {
    cfg: Config,
}

impl Updater {
    pub fn new(cfg: Config) -> Self {
        todo!("G6 T4")
    }

    pub fn state(&self) -> &State {
        todo!("G6 T4")
    }

    pub fn view(&self) -> UpdateView {
        todo!("G6 T4")
    }

    /// The line the Settings page shows for the current state (Vietnamese, from `strings.rs`).
    pub fn status_text(&self) -> String {
        todo!("G6 T4")
    }

    /// Notices not yet shown; empties the list.
    pub fn take_notices(&mut self) -> Vec<Notice> {
        todo!("G6 T4")
    }

    /// Run once when the app opens (never for a second launch). Cleans old downloads, says
    /// "updated to X" once, and, when `auto_check_updates` is on, looks for a newer version.
    /// Errors stay silent. Changes `settings`; the caller saves them.
    pub fn on_start(&mut self, settings: &mut Settings) {
        todo!("G6 T4")
    }

    /// "Kiểm tra ngay": checks whatever the settings say, and shows the result or the reason it failed.
    pub fn check_now(&mut self, settings: &mut Settings) {
        todo!("G6 T4")
    }

    /// Marks a download as started and returns it; `None` when one is already under way
    /// or there is nothing to download.
    pub fn start_download(&mut self) -> Option<DownloadJob> {
        todo!("G6 T5")
    }

    pub fn finish_download(&mut self, result: DownloadResult) {
        todo!("G6 T5")
    }

    /// `start_download`, `run` and `finish_download` in one go.
    pub fn download_blocking(&mut self) {
        todo!("G6 T5")
    }

    /// The user said "Hủy" at "Cài và khởi động lại?": the downloaded file stays.
    pub fn cancel_install(&mut self) {
        todo!("G6 T5")
    }

    /// The user said "Cài và khởi động lại". Stops the work first (asking first when a workflow
    /// runs, unless `stop_confirmed`), then starts the installer once.
    pub fn install(
        &mut self,
        host: &dyn Host,
        runner: &dyn Runner,
        stop_confirmed: bool,
    ) -> Install {
        todo!("G6 T5")
    }
}

/// Every string key G6 adds to `strings.rs`.
pub const STRING_KEYS: &[&str] = &[
    "settings.update",
    "update.version",
    "update.auto",
    "update.check_now",
    "update.checking",
    "update.up_to_date",
    "update.available",
    "update.install",
    "update.downloading",
    "update.check_failed",
    "update.download_failed",
    "update.invalid",
    "update.ask_title",
    "update.ask_install",
    "update.ask_cancel",
    "update.updated",
    "update.notes",
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::io::{Cursor, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};

    use crate::strings::t;
    use minisign::{KeyAlgorithm, KeyPair};
    use sha2::{Digest, Sha256};

    // ---- rig: a local server whose routes the test can change, and a signed release ----

    #[derive(Clone)]
    enum Route {
        Ok(Vec<u8>),
        Status(u16),
        /// Promises more bytes than it sends, then closes.
        Cut(Vec<u8>),
    }

    struct Srv {
        base: String,
        routes: Arc<Mutex<HashMap<String, Route>>>,
        hits: Arc<Mutex<HashMap<String, usize>>>,
    }

    impl Srv {
        fn start() -> Srv {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let base = format!("http://{}", listener.local_addr().unwrap());
            let routes: Arc<Mutex<HashMap<String, Route>>> = Arc::default();
            let hits: Arc<Mutex<HashMap<String, usize>>> = Arc::default();
            let (r2, h2) = (routes.clone(), hits.clone());
            std::thread::spawn(move || {
                for s in listener.incoming().flatten() {
                    let (r, h) = (r2.clone(), h2.clone());
                    std::thread::spawn(move || serve(s, &r, &h));
                }
            });
            Srv { base, routes, hits }
        }
        fn url(&self, path: &str) -> String {
            format!("{}{path}", self.base)
        }
        fn set(&self, path: &str, r: Route) {
            self.routes.lock().unwrap().insert(path.into(), r);
        }
        fn hits(&self, path: &str) -> usize {
            *self.hits.lock().unwrap().get(path).unwrap_or(&0)
        }
        fn total(&self) -> usize {
            self.hits.lock().unwrap().values().sum()
        }
    }

    fn serve(
        mut s: TcpStream,
        routes: &Mutex<HashMap<String, Route>>,
        hits: &Mutex<HashMap<String, usize>>,
    ) {
        let (mut buf, mut b) = (Vec::new(), [0u8; 1]);
        while !buf.ends_with(b"\r\n\r\n") {
            if s.read(&mut b).unwrap_or(0) == 0 {
                return;
            }
            buf.push(b[0]);
        }
        let head = String::from_utf8_lossy(&buf).to_string();
        let path = head
            .lines()
            .next()
            .and_then(|l| l.split(' ').nth(1))
            .unwrap_or("/")
            .to_string();
        *hits.lock().unwrap().entry(path.clone()).or_insert(0) += 1;
        let route = routes.lock().unwrap().get(&path).cloned();
        let (status, len, body) = match route {
            None => ("404 Not Found".to_string(), 0, Vec::new()),
            Some(Route::Ok(b)) => ("200 OK".into(), b.len(), b),
            Some(Route::Status(c)) => (format!("{c} X"), 0, Vec::new()),
            Some(Route::Cut(b)) => ("200 OK".into(), b.len() + 100_000, b),
        };
        let head =
            format!("HTTP/1.1 {status}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n");
        let _ = s.write_all(head.as_bytes());
        let _ = s.write_all(&body);
    }

    struct Keys(KeyPair);

    impl Keys {
        fn new() -> Keys {
            Keys(KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap())
        }
        fn public(&self) -> String {
            self.0.pk.to_base64()
        }
        fn sign(&self, data: &[u8]) -> String {
            minisign::sign(
                Some(&self.0.pk),
                &self.0.sk,
                Cursor::new(data),
                Some("t"),
                Some("t"),
            )
            .unwrap()
            .into_string()
        }
    }

    fn sha(data: &[u8]) -> String {
        Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Publishes `version` on the server: `latest.json` and `/AHWorkflow_<version>_setup.exe`.
    fn publish(srv: &Srv, keys: &Keys, version: &str, installer: &[u8]) -> String {
        let file = format!("/AHWorkflow_{version}_setup.exe");
        let json = serde_json::json!({
            "version": version,
            "notes": "- Thêm cập nhật tự động",
            "url": srv.url(&file),
            "sha256": sha(installer),
            "signature": keys.sign(installer),
        });
        srv.set("/latest.json", Route::Ok(json.to_string().into_bytes()));
        srv.set(&file, Route::Ok(installer.to_vec()));
        file
    }

    struct Rig {
        srv: Srv,
        keys: Keys,
        dir: tempfile::TempDir,
    }

    impl Rig {
        fn new() -> Rig {
            Rig {
                srv: Srv::start(),
                keys: Keys::new(),
                dir: tempfile::tempdir().unwrap(),
            }
        }
        fn updater(&self, current: &str) -> Updater {
            Updater::new(Config {
                current: current.into(),
                manifest_url: self.srv.url("/latest.json"),
                pubkey: self.keys.public(),
                dir: self.dir.path().join("ahw-update"),
                timeout: Duration::from_secs(5),
            })
        }
        fn downloads(&self) -> Vec<String> {
            std::fs::read_dir(self.dir.path().join("ahw-update"))
                .map(|d| {
                    d.flatten()
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default()
        }
    }

    fn opened() -> Settings {
        Settings::default()
    }

    // ---- fakes for the install step ----

    #[derive(Default)]
    struct World {
        busy: Cell<bool>,
        log: RefCell<Vec<&'static str>>,
        launched: RefCell<Vec<InstallCommand>>,
    }

    struct FakeHost(Rc<World>);
    struct FakeRunner(Rc<World>);

    impl Host for FakeHost {
        fn busy(&self) -> bool {
            self.0.busy.get()
        }
        fn stop_all(&self) {
            self.0.log.borrow_mut().push("stop");
        }
    }

    impl Runner for FakeRunner {
        fn launch(&self, cmd: &InstallCommand) {
            self.0.log.borrow_mut().push("launch");
            self.0.launched.borrow_mut().push(cmd.clone());
        }
    }

    fn world(busy: bool) -> (Rc<World>, FakeHost, FakeRunner) {
        let w = Rc::new(World::default());
        w.busy.set(busy);
        (w.clone(), FakeHost(w.clone()), FakeRunner(w))
    }

    // ---- U-09: when the app checks ----

    #[test]
    fn u09_auto_off_sends_nothing_but_check_now_still_works() {
        let r = Rig::new();
        publish(&r.srv, &r.keys, "0.1.1", b"new");
        let mut up = r.updater("0.1.0");
        let mut s = Settings {
            auto_check_updates: false,
            ..opened()
        };
        up.on_start(&mut s);
        assert_eq!(
            r.srv.total(),
            0,
            "a request left the app with auto-check off"
        );
        up.check_now(&mut s);
        assert_eq!(r.srv.hits("/latest.json"), 1);
        assert!(matches!(up.state(), State::Available(m) if m.version == "0.1.1"));
    }

    #[test]
    fn u09_auto_on_sends_exactly_one_request_at_start() {
        let r = Rig::new();
        publish(&r.srv, &r.keys, "0.1.1", b"new");
        let mut up = r.updater("0.1.0");
        up.on_start(&mut opened());
        assert_eq!(r.srv.hits("/latest.json"), 1);
        assert_eq!(
            r.srv.total(),
            1,
            "nothing but latest.json is fetched at start"
        );
    }

    #[test]
    fn u09_a_second_launch_does_not_check() {
        // `instance.rs` only shows the window that is already open; it must never reach the updater.
        let src = include_str!("instance.rs");
        assert!(!src.contains("update::") && !src.contains("Updater"));
    }

    // ---- U-10: one notice per version ----

    #[test]
    fn u10_announced_once_per_version_and_again_for_a_newer_one() {
        let r = Rig::new();
        publish(&r.srv, &r.keys, "0.1.1", b"v1");
        let mut s = opened();

        let mut up = r.updater("0.1.0");
        up.on_start(&mut s);
        assert_eq!(up.take_notices(), vec![Notice::NewVersion("0.1.1".into())]);
        assert_eq!(s.last_notified_version.as_deref(), Some("0.1.1"));

        // The next time the app opens, the same version is not announced again.
        let mut again = r.updater("0.1.0");
        again.on_start(&mut s);
        assert!(again.take_notices().is_empty());

        publish(&r.srv, &r.keys, "0.1.2", b"v2");
        let mut newer = r.updater("0.1.0");
        newer.on_start(&mut s);
        assert_eq!(
            newer.take_notices(),
            vec![Notice::NewVersion("0.1.2".into())]
        );
        assert_eq!(s.last_notified_version.as_deref(), Some("0.1.2"));
    }

    #[test]
    fn u10_check_now_shows_an_announced_version_again_on_the_page() {
        let r = Rig::new();
        publish(&r.srv, &r.keys, "0.1.1", b"v1");
        let mut s = Settings {
            last_notified_version: Some("0.1.1".into()),
            ..opened()
        };
        let mut up = r.updater("0.1.0");
        up.check_now(&mut s);
        assert!(matches!(up.state(), State::Available(m) if m.version == "0.1.1"));
        assert!(up.take_notices().is_empty(), "no second bell notice");
        assert_eq!(s.last_notified_version.as_deref(), Some("0.1.1"));
    }

    // ---- U-11: silent when automatic, plain words when asked ----

    #[test]
    fn u11_automatic_failures_are_silent() {
        let r = Rig::new();
        for route in [Route::Status(500), Route::Ok(b"<html>no</html>".to_vec())] {
            r.srv.set("/latest.json", route);
            let mut up = r.updater("0.1.0");
            up.on_start(&mut opened());
            assert!(up.take_notices().is_empty());
            assert_eq!(up.state(), &State::Idle, "the interface must not change");
        }
        // No server at all.
        let mut gone = Updater::new(Config {
            current: "0.1.0".into(),
            manifest_url: "http://127.0.0.1:9/latest.json".into(),
            pubkey: r.keys.public(),
            dir: r.dir.path().join("x"),
            timeout: Duration::from_secs(2),
        });
        gone.on_start(&mut opened());
        assert!(gone.take_notices().is_empty());
        assert_eq!(gone.state(), &State::Idle);
    }

    #[test]
    fn u11_check_now_says_what_happened_in_vietnamese() {
        let r = Rig::new();
        publish(&r.srv, &r.keys, "0.1.0", b"same");
        let mut up = r.updater("0.1.0");
        up.check_now(&mut opened());
        assert_eq!(up.state(), &State::UpToDate);
        assert_eq!(up.status_text(), t("update.up_to_date"));

        r.srv.set("/latest.json", Route::Status(500));
        up.check_now(&mut opened());
        assert!(matches!(up.state(), State::Failed(_)));
        assert!(
            up.status_text().starts_with(t("update.check_failed")),
            "{}",
            up.status_text()
        );
    }

    // ---- U-12: never restart under a running workflow ----

    #[test]
    fn u12_busy_workflow_asks_first_and_launches_nothing_until_confirmed() {
        let r = Rig::new();
        publish(&r.srv, &r.keys, "0.1.1", b"new");
        let mut up = r.updater("0.1.0");
        up.on_start(&mut opened());
        up.download_blocking();
        assert!(matches!(up.state(), State::Ready(_)), "{:?}", up.state());

        let (w, host, runner) = world(true);
        assert_eq!(up.install(&host, &runner, false), Install::NeedsStop);
        assert!(
            w.log.borrow().is_empty(),
            "stopped or launched before the user agreed"
        );

        assert_eq!(up.install(&host, &runner, true), Install::Launched);
        assert_eq!(*w.log.borrow(), ["stop", "launch"]);
        assert_eq!(w.launched.borrow().len(), 1);
    }

    #[test]
    fn u12_idle_stops_first_then_launches_once() {
        let r = Rig::new();
        publish(&r.srv, &r.keys, "0.1.1", b"new");
        let mut up = r.updater("0.1.0");
        up.on_start(&mut opened());
        up.download_blocking();
        let (w, host, runner) = world(false);
        assert_eq!(up.install(&host, &runner, false), Install::Launched);
        assert_eq!(*w.log.borrow(), ["stop", "launch"]);
    }

    #[test]
    fn u12_nothing_downloaded_means_nothing_to_install() {
        let r = Rig::new();
        publish(&r.srv, &r.keys, "0.1.1", b"new");
        let mut up = r.updater("0.1.0");
        up.on_start(&mut opened()); // found, not downloaded
        let (w, host, runner) = world(false);
        assert_eq!(up.install(&host, &runner, true), Install::NothingReady);
        assert!(w.log.borrow().is_empty());
    }

    // ---- U-13: cancel keeps the file; clean up when it is no use ----

    #[test]
    fn u13_cancel_keeps_the_file_and_the_next_check_reuses_it() {
        let r = Rig::new();
        let file = publish(&r.srv, &r.keys, "0.1.1", b"new");
        let mut s = opened();
        let mut up = r.updater("0.1.0");
        up.check_now(&mut s);
        up.download_blocking();
        up.cancel_install();
        assert_eq!(r.downloads().len(), 1, "the downloaded file must stay");

        up.check_now(&mut s);
        assert!(
            matches!(up.state(), State::Ready(m) if m.version == "0.1.1"),
            "{:?}",
            up.state()
        );
        assert_eq!(
            r.srv.hits(&file),
            1,
            "downloaded again although it was already here"
        );
    }

    #[test]
    fn u13_a_file_with_another_hash_is_downloaded_again() {
        let r = Rig::new();
        let file = publish(&r.srv, &r.keys, "0.1.1", b"first build");
        let mut s = opened();
        let mut up = r.updater("0.1.0");
        up.check_now(&mut s);
        up.download_blocking();
        up.cancel_install();

        publish(&r.srv, &r.keys, "0.1.1", b"second build, same version");
        up.check_now(&mut s);
        assert!(
            matches!(up.state(), State::Available(_)),
            "{:?}",
            up.state()
        );
        up.download_blocking();
        assert_eq!(r.srv.hits(&file), 2);
        assert!(matches!(up.state(), State::Ready(_)));
    }

    #[test]
    fn u13_a_newer_version_removes_the_old_download() {
        let r = Rig::new();
        publish(&r.srv, &r.keys, "0.1.1", b"v1");
        let mut s = opened();
        let mut up = r.updater("0.1.0");
        up.check_now(&mut s);
        up.download_blocking();
        up.cancel_install();
        assert_eq!(r.downloads(), ["AHWorkflow_0.1.1_setup.exe"]);

        publish(&r.srv, &r.keys, "0.1.2", b"v2");
        up.check_now(&mut s);
        assert!(
            r.downloads().is_empty(),
            "stale download left: {:?}",
            r.downloads()
        );
    }

    #[test]
    fn u13_after_an_update_the_download_directory_is_cleaned() {
        let r = Rig::new();
        std::fs::create_dir_all(r.dir.path().join("ahw-update")).unwrap();
        std::fs::write(
            r.dir.path().join("ahw-update/AHWorkflow_0.1.1_setup.exe"),
            b"old",
        )
        .unwrap();
        let mut s = Settings {
            last_run_version: Some("0.1.0".into()),
            auto_check_updates: false,
            ..opened()
        };
        let mut up = r.updater("0.1.1"); // now running the version that was downloaded
        up.on_start(&mut s);
        assert!(r.downloads().is_empty(), "{:?}", r.downloads());
    }

    // ---- U-14: failures in plain words, no retry, no install ----

    #[test]
    fn u14_broken_download_is_reported_and_not_retried() {
        let r = Rig::new();
        let file = publish(&r.srv, &r.keys, "0.1.1", b"whole installer");
        r.srv.set(&file, Route::Cut(vec![1; 40_000]));
        let mut up = r.updater("0.1.0");
        up.check_now(&mut opened());
        up.download_blocking();
        match up.state() {
            State::Failed(msg) => {
                assert!(msg.contains("0.1.1"), "{msg}");
                assert!(msg.starts_with("Không tải được bản"), "{msg}");
            }
            other => panic!("expected Failed, got {other:?}"),
        }
        assert!(r.downloads().is_empty(), "a partial file was kept");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(r.srv.hits(&file), 1, "it must not retry by itself");

        // The button works again.
        r.srv.set(&file, Route::Ok(b"whole installer".to_vec()));
        up.check_now(&mut opened());
        assert!(up.start_download().is_some());
    }

    #[test]
    fn u14_wrong_bytes_are_refused_and_never_installed() {
        let r = Rig::new();
        let file = publish(&r.srv, &r.keys, "0.1.1", b"the real installer");
        r.srv.set(&file, Route::Ok(b"a swapped installer".to_vec()));
        let mut up = r.updater("0.1.0");
        up.check_now(&mut opened());
        up.download_blocking();
        assert_eq!(up.state(), &State::Failed(t("update.invalid").to_string()));
        assert!(r.downloads().is_empty());
        let (w, host, runner) = world(false);
        assert_eq!(up.install(&host, &runner, true), Install::NothingReady);
        assert!(w.launched.borrow().is_empty());
    }

    // ---- U-15: one download at a time ----

    #[test]
    fn u15_second_start_while_downloading_is_ignored() {
        let r = Rig::new();
        let file = publish(&r.srv, &r.keys, "0.1.1", b"new");
        let mut up = r.updater("0.1.0");
        up.check_now(&mut opened());
        let job = up.start_download().expect("first start");
        assert!(matches!(up.state(), State::Downloading(_)));
        assert_eq!(up.status_text(), t("update.downloading"));
        assert!(up.start_download().is_none(), "a second download started");
        let result = job.run();
        up.finish_download(result);
        assert_eq!(r.srv.hits(&file), 1);
        assert!(matches!(up.state(), State::Ready(_)));
    }

    // ---- U-16: "updated to X" once ----

    #[test]
    fn u16_updated_notice_once_and_never_on_first_run_or_downgrade() {
        let r = Rig::new();
        publish(&r.srv, &r.keys, "0.1.1", b"same"); // nothing newer than what runs
        let off = |last: Option<&str>| Settings {
            auto_check_updates: false,
            last_run_version: last.map(str::to_owned),
            ..opened()
        };

        let mut s = off(Some("0.1.0"));
        let mut up = r.updater("0.1.1");
        up.on_start(&mut s);
        assert_eq!(up.take_notices(), vec![Notice::Updated("0.1.1".into())]);
        assert_eq!(s.last_run_version.as_deref(), Some("0.1.1"));

        let mut up = r.updater("0.1.1");
        up.on_start(&mut s);
        assert!(up.take_notices().is_empty(), "announced twice");

        let mut first = off(None);
        let mut up = r.updater("0.1.1");
        up.on_start(&mut first);
        assert!(up.take_notices().is_empty(), "first ever run");
        assert_eq!(first.last_run_version.as_deref(), Some("0.1.1"));

        let mut back = off(Some("0.2.0"));
        let mut up = r.updater("0.1.1");
        up.on_start(&mut back);
        assert!(
            up.take_notices().is_empty(),
            "running an older build is not an update"
        );
    }

    // ---- U-18: strings ----

    #[test]
    fn u18_every_g6_string_exists_is_vietnamese_and_the_code_has_none_of_its_own() {
        for key in STRING_KEYS {
            let text = t(key);
            assert_ne!(text, *key, "{key} is missing from strings.rs");
            assert!(!text.trim().is_empty(), "{key} is empty");
            assert!(text.chars().any(char::is_alphabetic), "{key}: {text}");
        }
        // No Vietnamese literal outside `strings.rs` (and outside this test module).
        let code = include_str!("update.rs");
        let code = &code[..code.find("#[cfg(test)]").unwrap()];
        for (n, line) in code.lines().enumerate() {
            let in_comment = line.trim_start().starts_with("//");
            assert!(
                in_comment || line.is_ascii(),
                "update.rs:{}: user text must live in strings.rs: {line}",
                n + 1
            );
        }
    }
}
