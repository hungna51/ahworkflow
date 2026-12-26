//! Work a chat left running behind its answer (G25 articles 24 and 25). The turn's thread stays
//! with Claude Code, which would take that work down with it, but the chat counts as idle: it
//! rests.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// One piece of work running behind a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// Claude Code's id of it.
    pub id: String,
    pub what: String,
}

#[derive(Default)]
struct State {
    resting: bool,
    jobs: Vec<Job>,
    stop: Vec<String>,
}

#[derive(Default)]
pub struct Rest(Mutex<State>);

impl Rest {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The answer is given; only the work behind it goes on.
    pub fn resting(&self) -> bool {
        self.lock().resting
    }

    pub fn jobs(&self) -> Vec<Job> {
        self.lock().jobs.clone()
    }

    /// Asks for the end of one piece of work; `false` when it does not run.
    pub fn stop(&self, id: &str) -> bool {
        let mut s = self.lock();
        let runs = s.jobs.iter().any(|j| j.id == id);
        if runs {
            s.stop.push(id.to_owned());
        }
        runs
    }

    pub(super) fn set_jobs(&self, jobs: Vec<Job>) {
        self.lock().jobs = jobs;
    }

    pub(super) fn rest(&self, on: bool) {
        self.lock().resting = on;
    }

    pub(super) fn stops(&self) -> Vec<String> {
        std::mem::take(&mut self.lock().stop)
    }

    pub(super) fn clear(&self) {
        *self.lock() = State::default();
    }
}
