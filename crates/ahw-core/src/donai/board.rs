//! Which order sessions run and which wait in line (spec 51 and 52). One app has one board.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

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

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    state: State,
    rounds: u32,
    /// The place in line.
    seq: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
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

pub struct Board {
    path: PathBuf,
    data: Mutex<Data>,
}

impl Board {
    /// What was running when the app closed goes back in line.
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut data: Data = match std::fs::read(path) {
            Ok(b) => serde_json::from_slice(&b)
                .map_err(|e| format!("{} bị hỏng: {e}", path.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Data::default(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        for e in data.orders.values_mut() {
            if e.state == State::Running {
                e.state = State::Queued;
            }
        }
        let board = Self {
            path: path.to_owned(),
            data: Mutex::default(),
        };
        board.save(&mut board.data(), data)?;
        Ok(board)
    }

    fn data(&self) -> MutexGuard<'_, Data> {
        self.data.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn save(&self, held: &mut Data, next: Data) -> Result<(), String> {
        let bytes = serde_json::to_vec(&next).map_err(|e| e.to_string())?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        write_atomic(&self.path, &bytes).map_err(|e| format!("{}: {e}", self.path.display()))?;
        *held = next;
        Ok(())
    }

    /// Asks for a place for `order`: it runs now or waits its turn.
    pub fn start(&self, order: &str) -> Result<Slot, String> {
        let mut held = self.data();
        let mut data = held.clone();
        match data.orders.get(order).map(|e| e.state) {
            Some(State::Running) => return Ok(Slot::Run),
            Some(State::Queued) => {}
            _ => data.join(order, State::Queued),
        }
        let free = MAX_RUNNING.saturating_sub(data.running());
        let slot = if data.queue().iter().take(free).any(|o| *o == order) {
            data.entry(order).state = State::Running;
            Slot::Run
        } else {
            Slot::Queued
        };
        self.save(&mut held, data)?;
        Ok(slot)
    }

    /// The order to [`Board::start`] now, if a place is free.
    pub fn next(&self) -> Option<String> {
        let data = self.data();
        if data.running() >= MAX_RUNNING {
            return None;
        }
        data.queue().first().map(|o| (*o).to_owned())
    }

    /// Sets the state; `Running` is refused when every place is taken.
    pub fn set(&self, order: &str, state: State) -> Result<(), String> {
        let mut held = self.data();
        let mut data = held.clone();
        let now = data.orders.get(order).map(|e| e.state);
        if state == State::Running && now != Some(State::Running) && data.running() >= MAX_RUNNING {
            return Err(format!("đã đủ {MAX_RUNNING} phiên đang chạy"));
        }
        if state == State::Queued && now != Some(State::Queued) {
            data.join(order, state);
        } else {
            data.entry(order).state = state;
        }
        self.save(&mut held, data)
    }

    pub fn state(&self, order: &str) -> Option<State> {
        self.data().orders.get(order).map(|e| e.state)
    }

    /// One more round of fixing on its own. `false`: there were already
    /// [`MAX_FIX_ROUNDS`]; the order stops and the PO is told.
    pub fn fix_round(&self, order: &str) -> Result<bool, String> {
        let mut held = self.data();
        let mut data = held.clone();
        let entry = data.entry(order);
        let more = entry.rounds < MAX_FIX_ROUNDS;
        if more {
            entry.rounds += 1;
        } else {
            entry.state = State::Stopped;
        }
        self.save(&mut held, data)?;
        Ok(more)
    }

    /// The PO lets a stopped order fix on its own again.
    pub fn reset_rounds(&self, order: &str) -> Result<(), String> {
        let mut held = self.data();
        let mut data = held.clone();
        data.entry(order).rounds = 0;
        self.save(&mut held, data)
    }
}
