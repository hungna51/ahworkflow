//! Which order sessions run and which wait in line (spec 51 and 52). One app has one board.

use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use super::{lock_file, locked};
use crate::store::write_atomic;

/// Order sessions running at once.
pub const MAX_RUNNING: usize = 5;
/// Rounds of fixing on its own for one order.
pub const MAX_FIX_ROUNDS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Queued,
    Running,
    /// Waits for an answer; takes no place.
    Waiting,
    Stopped,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Run,
    Queued,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    state: State,
    rounds: u32,
    /// The place in line.
    seq: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Data {
    next_seq: u64,
    orders: BTreeMap<String, Entry>,
}

impl Data {
    fn running(&self) -> usize {
        let running = |e: &&Entry| e.state == State::Running;
        self.orders.values().filter(running).count()
    }

    /// The orders in line, first first.
    fn queue(&self) -> Vec<&str> {
        let mut queued: Vec<(u64, &str)> = self
            .orders
            .iter()
            .filter(|(_, e)| e.state == State::Queued)
            .map(|(o, e)| (e.seq, o.as_str()))
            .collect();
        queued.sort_unstable();
        queued.into_iter().map(|(_, o)| o).collect()
    }

    fn entry(&mut self, order: &str) -> &mut Entry {
        self.orders.entry(order.to_owned()).or_insert(Entry {
            state: State::Done,
            rounds: 0,
            seq: 0,
        })
    }

    fn join(&mut self, order: &str, state: State) {
        self.next_seq += 1;
        let seq = self.next_seq;
        let entry = self.entry(order);
        entry.state = state;
        entry.seq = seq;
    }
}

/// The state of every order of the board at `path`, read without taking the board over.
pub fn states(path: &Path) -> Result<BTreeMap<String, State>, String> {
    let _lock = locked(&path.with_extension("lock"))?;
    let data = read(path)?.unwrap_or_default();
    Ok(data.orders.into_iter().map(|(o, e)| (o, e.state)).collect())
}

pub struct Board {
    path: PathBuf,
    /// What was last read, for the answers that cannot fail.
    last: Mutex<Data>,
}

/// The boards this process holds: each keeps a shared lock on its `.live` file, which says
/// to another process that its sessions still run.
static LIVE: Mutex<Vec<(PathBuf, File)>> = Mutex::new(Vec::new());

/// Whether no other process holds the board at `path`; from now on this one does.
fn alone(path: &Path) -> Result<bool, String> {
    let live = path.with_extension("live");
    let mut held = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
    if held.iter().any(|(p, _)| *p == live) {
        return Ok(true);
    }
    let failed = |e: &dyn std::fmt::Display| format!("{}: {e}", live.display());
    let file = lock_file(&live)?;
    let alone = match file.try_lock() {
        Ok(()) => {
            file.unlock().map_err(|e| failed(&e))?;
            true
        }
        Err(TryLockError::WouldBlock) => false,
        Err(TryLockError::Error(e)) => return Err(failed(&e)),
    };
    file.lock_shared().map_err(|e| failed(&e))?;
    held.push((live, file));
    Ok(alone)
}

fn read(path: &Path) -> Result<Option<Data>, String> {
    match std::fs::read(path) {
        Ok(b) => serde_json::from_slice(&b)
            .map(Some)
            .map_err(|e| format!("{} bị hỏng: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn write(path: &Path, data: &Data) -> Result<(), String> {
    let bytes = serde_json::to_vec(data).map_err(|e| e.to_string())?;
    write_atomic(path, &bytes).map_err(|e| format!("{}: {e}", path.display()))
}

impl Board {
    /// What was running when the app closed goes back in line; not while another process
    /// holds the board.
    pub fn open(path: &Path) -> Result<Self, String> {
        let _lock = locked(&path.with_extension("lock"))?;
        let mut data = read(path)?.unwrap_or_default();
        if alone(path)? {
            for e in data.orders.values_mut() {
                if e.state == State::Running {
                    e.state = State::Queued;
                }
            }
        }
        write(path, &data)?;
        Ok(Self {
            path: path.to_owned(),
            last: Mutex::new(data),
        })
    }

    /// Reads the file under its lock, applies `change` and writes it back.
    fn update<T>(&self, change: impl FnOnce(&mut Data) -> Result<T, String>) -> Result<T, String> {
        let _lock = locked(&self.path.with_extension("lock"))?;
        let mut data =
            read(&self.path)?.ok_or_else(|| format!("{} đã mất", self.path.display()))?;
        let before = data.clone();
        let out = change(&mut data)?;
        // It is looked at every few seconds.
        if data != before {
            write(&self.path, &data)?;
        }
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = data;
        Ok(out)
    }

    /// The board as it is on disk, or as last read when it cannot be.
    fn now(&self) -> Data {
        // The next change reports a board that cannot be read.
        let _ = self.update(|_| Ok(()));
        self.last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Asks for a place for `order`: it runs now or waits its turn.
    pub fn start(&self, order: &str) -> Result<Slot, String> {
        self.update(|data| {
            match data.orders.get(order).map(|e| e.state) {
                Some(State::Running) => return Ok(Slot::Run),
                Some(State::Queued) => {}
                _ => data.join(order, State::Queued),
            }
            let free = MAX_RUNNING.saturating_sub(data.running());
            if data.queue().iter().take(free).any(|o| *o == order) {
                data.entry(order).state = State::Running;
                Ok(Slot::Run)
            } else {
                Ok(Slot::Queued)
            }
        })
    }

    /// The order to [`Board::start`] now, if a place is free.
    pub fn next(&self) -> Option<String> {
        let data = self.now();
        if data.running() >= MAX_RUNNING {
            return None;
        }
        data.queue().first().map(|o| (*o).to_owned())
    }

    /// The orders in line, first first.
    pub fn line(&self) -> Vec<String> {
        (self.now().queue().into_iter())
            .map(str::to_owned)
            .collect()
    }

    /// Stops an order whose session is at rest; `false` when it runs or is in line again.
    pub fn stop_at_rest(&self, order: &str) -> Result<bool, String> {
        self.update(|data| {
            let now = data.orders.get(order).map(|e| e.state);
            let rests = matches!(now, Some(State::Waiting | State::Done));
            if rests {
                data.entry(order).state = State::Stopped;
            }
            Ok(rests)
        })
    }

    /// Sets the state; `Running` is refused when every place is taken.
    pub fn set(&self, order: &str, state: State) -> Result<(), String> {
        self.update(|data| {
            let now = data.orders.get(order).map(|e| e.state);
            if state == State::Running
                && now != Some(State::Running)
                && data.running() >= MAX_RUNNING
            {
                return Err(format!("đã đủ {MAX_RUNNING} phiên đang chạy"));
            }
            if state == State::Queued && now != Some(State::Queued) {
                data.join(order, state);
            } else {
                data.entry(order).state = state;
            }
            Ok(())
        })
    }

    pub fn state(&self, order: &str) -> Option<State> {
        self.now().orders.get(order).map(|e| e.state)
    }

    /// One more round of fixing on its own. `false`: there were already
    /// [`MAX_FIX_ROUNDS`]; the order stops and the PO is told.
    pub fn fix_round(&self, order: &str) -> Result<bool, String> {
        self.update(|data| {
            let entry = data.entry(order);
            let more = entry.rounds < MAX_FIX_ROUNDS;
            if more {
                entry.rounds += 1;
            } else {
                entry.state = State::Stopped;
            }
            Ok(more)
        })
    }

    /// The PO lets a stopped order fix on its own again.
    pub fn reset_rounds(&self, order: &str) -> Result<(), String> {
        self.update(|data| {
            data.entry(order).rounds = 0;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_boards_on_one_file_share_the_five_places() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("board.json");
        let (a, b) = (Board::open(&path).unwrap(), Board::open(&path).unwrap());
        for n in 1..=5 {
            let board = if n % 2 == 0 { &a } else { &b };
            assert_eq!(board.start(&n.to_string()), Ok(Slot::Run));
        }
        assert_eq!(a.start("6"), Ok(Slot::Queued));
        assert_eq!(b.start("7"), Ok(Slot::Queued));
        assert!(b.set("6", State::Running).is_err());
        assert_eq!(a.state("7"), Some(State::Queued));
    }

    #[test]
    fn looking_at_the_board_does_not_write_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("board.json");
        let board = Board::open(&path).unwrap();
        board.start("1").unwrap();
        // The same data in other bytes: a write would put the bytes of this app back.
        let text = std::fs::read_to_string(&path).unwrap() + "\n";
        std::fs::write(&path, &text).unwrap();
        assert_eq!(
            (board.line().len(), board.state("1")),
            (0, Some(State::Running))
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }

    #[test]
    fn a_board_another_process_holds_keeps_its_sessions_running() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("board.json");
        // The lock another process would hold.
        let other = lock_file(&path.with_extension("live")).unwrap();
        other.lock_shared().unwrap();
        let data = r#"{"next_seq":1,"orders":{"1":{"state":"running","rounds":0,"seq":1}}}"#;
        std::fs::write(&path, data).unwrap();
        let board = Board::open(&path).unwrap();
        assert_eq!(board.state("1"), Some(State::Running));
    }
}
