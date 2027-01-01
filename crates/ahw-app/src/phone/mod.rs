//! Driving this app from the user's phone and tablet (G33).

pub mod api;
pub mod http;
pub mod kho;
pub mod page;

use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ahw_core::phone::Phones;
use ahw_core::settings::SettingsStore;

use crate::order_ai::service::Intake;
use crate::order_beat::now_ms;
use crate::quy_trinh::chay::Task;
use crate::strings::t;

pub const PORT: u16 = 47110;
/// How often the switch and the Tailscale address are looked at.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How long a press on the phone waits for the window to run a match.
const WINDOW_WAIT: Duration = Duration::from_secs(10);
/// The name of the phone's app beside the program.
const APK: &str = "ahw-dien-thoai.apk";

/// A match of a rule the phone wants run, or left out.
pub struct AskMatch {
    pub id: String,
    pub run: bool,
    pub answer: Sender<Result<(), String>>,
}

/// What the window and the phones share: the list of sessions as the window last made it, and the
/// matches only the window can run, since the bell keeps them.
#[derive(Default)]
pub struct Board {
    tasks: Mutex<Vec<Task>>,
    asks: Mutex<Vec<AskMatch>>,
}

impl Board {
    pub fn set_tasks(&self, now: &[Task]) {
        let mut tasks = self.tasks.lock().unwrap_or_else(PoisonError::into_inner);
        if *tasks != now {
            *tasks = now.to_vec();
        }
    }

    pub fn tasks(&self) -> Vec<Task> {
        (self.tasks.lock().unwrap_or_else(PoisonError::into_inner)).clone()
    }

    /// Asks the window to run a match, or to leave it out, and waits for its answer.
    pub fn ask(&self, id: &str, run: bool) -> Result<(), String> {
        let gone = || t("order.ai.stale").to_owned();
        if !self.tasks().iter().any(|w| w.fire() == Some(id)) {
            return Err(gone());
        }
        let (answer, said): (_, Receiver<_>) = channel();
        let ask = AskMatch {
            id: id.to_owned(),
            run,
            answer,
        };
        (self.asks.lock().unwrap_or_else(PoisonError::into_inner)).push(ask);
        said.recv_timeout(WINDOW_WAIT)
            .unwrap_or_else(|_| Err(t("phone.silent").to_owned()))
    }

    pub fn take_asks(&self) -> Vec<AskMatch> {
        std::mem::take(&mut self.asks.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Where the server stands, for the settings page.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Off,
    /// Tailscale is not installed, or not connected.
    NoTailnet,
    On(SocketAddr),
    Failed(String),
}

#[derive(Clone)]
pub struct Handle {
    pub board: Arc<Board>,
    /// Why there are no phones: their file cannot be read.
    pub phones: Result<Arc<Phones>, String>,
    state: Arc<Mutex<State>>,
}

impl Handle {
    pub fn state(&self) -> State {
        (self.state.lock().unwrap_or_else(PoisonError::into_inner)).clone()
    }
}

/// This computer's address in its tailnet. Nothing is sent: the system only says which of its
/// addresses it would reach Tailscale's own resolver from.
// shortcut: a modem that gives this computer itself a 100.64.0.0/10 address looks the same; ask
// `tailscale ip` once a computer is not behind a router.
pub fn tailnet() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket
        .connect((Ipv4Addr::new(100, 100, 100, 100), 53))
        .ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if http::in_tailnet(ip) => Some(ip),
        _ => None,
    }
}

/// Where the server listens, and whom it answers.
type Reach = (Ipv4Addr, fn(Ipv4Addr) -> bool);

fn reach() -> Option<Reach> {
    // For trying the app on a machine without Tailscale; never in a release.
    #[cfg(debug_assertions)]
    if std::env::var_os("AHW_PHONE_LOCAL").is_some() {
        return Some((Ipv4Addr::LOCALHOST, |ip| ip.is_loopback()));
    }
    tailnet().map(|ip| (ip, http::in_tailnet as fn(Ipv4Addr) -> bool))
}

/// Keeps the server as the switch and Tailscale say; it ends with the app.
pub fn start(data_dir: &Path, intake: Option<Intake>, settings: Arc<SettingsStore>) -> Handle {
    let handle = Handle {
        board: Arc::default(),
        phones: Phones::open(data_dir)
            .map(Arc::new)
            .map_err(|e| t("phone.bad_file").replace("{why}", &e.to_string())),
        state: Arc::default(),
    };
    let (Some(intake), Ok(phones)) = (intake, handle.phones.clone()) else {
        return handle;
    };
    let api = api::Api {
        intake,
        board: Arc::clone(&handle.board),
        data_dir: data_dir.to_owned(),
    };
    let beside = std::env::current_exe().ok();
    let beside = beside.and_then(|p| p.parent().map(|d| d.join(APK)));
    let ctx = Arc::new(http::Ctx {
        phones,
        back: Box::new(api),
        apk: beside.unwrap_or_default(),
        now: now_ms,
        fingers: Mutex::default(),
    });
    let state = Arc::clone(&handle.state);
    std::thread::spawn(move || {
        let mut running: Option<http::Running> = None;
        loop {
            let now = turn(&mut running, settings.get().phone_on, reach(), &ctx);
            *state.lock().unwrap_or_else(PoisonError::into_inner) = now;
            std::thread::sleep(LOOK_EVERY);
        }
    });
    handle
}

/// Starts, moves or stops the server, and says where it stands.
fn turn(
    running: &mut Option<http::Running>,
    on: bool,
    at: Option<Reach>,
    ctx: &Arc<http::Ctx>,
) -> State {
    if !on {
        *running = None;
        return State::Off;
    }
    let Some((ip, lets)) = at else {
        *running = None;
        return State::NoTailnet;
    };
    if let Some(r) = running
        && r.at.ip() == IpAddr::V4(ip)
        && r.runs()
    {
        return State::On(r.at);
    }
    *running = None;
    let made = TcpListener::bind((ip, PORT))
        .map_err(|e| e.to_string())
        .and_then(|l| http::run(l, Arc::clone(ctx), lets));
    match made {
        Ok(r) => {
            let at = r.at;
            *running = Some(r);
            State::On(at)
        }
        Err(e) => State::Failed(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quy_trinh::chay::{Phase, Spot, Track};

    #[test]
    fn a_match_is_run_by_the_window_and_one_that_is_gone_is_not_asked_for() {
        let board = Arc::new(Board::default());
        assert!(board.ask("a", true).is_err());
        let mut task = Task::new(
            "Check hằng ngày".into(),
            Track::default(),
            Spot::None,
            Phase::Matched(None),
        );
        task.id = "fire:a".into();
        board.set_tasks(&[task]);
        let window = Arc::clone(&board);
        let seen = std::thread::spawn(move || {
            loop {
                if let Some(ask) = window.take_asks().pop() {
                    ask.answer.send(Ok(())).unwrap();
                    return (ask.id, ask.run);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        assert_eq!(board.ask("a", true), Ok(()));
        assert_eq!(seen.join().unwrap(), ("a".to_owned(), true));
    }
}
